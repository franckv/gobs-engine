use pollster::FutureExt;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{DeviceEvent, ElementState, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::EventLoop,
    keyboard::{self, NamedKey},
    window::Window,
};

use gobs_assets::config::GltfConfig;
use gobs_core::{
    ConfigReader, ConfigWriter as _, GobsConfig, Input, config, config_service, logger,
    utils::timer::Timer,
};
use gobs_egui::{UIContext, UIRenderer};
use gobs_render::{
    GfxContext, Material, MaterialInstance, MaterialInstanceLoader, MaterialLoader, Pipeline,
    PipelineLoader, RenderBuilder, RenderConfig, RenderError, RenderHalConfig, RenderType,
    Renderer, Snapshot, SnapshotDelta,
};
use gobs_resource::{SharedResourceManager, resource_manager, resource_manager_service};
use gobs_vulkan::hal::VulkanHAL;

use crate::{AppError, config::GameConfig, context::GobsContext};

pub struct Application<R>
where
    R: GobsGame + 'static,
{
    pub runnable: Option<R>,
    pub context: Option<R::Context>,
    pub timer: Timer,
    renderer: Option<Renderer>,
    ui: Option<UIRenderer>,
    inputs: Vec<Input>,
    config: GobsConfig,
    snapshot: Snapshot,
    snapshot_prev: Snapshot,
    close_requested: bool,
    is_minimized: bool,
    title: String,
    width: u32,
    height: u32,
    accumulator: f32,
    dt: f32,
    max_ticks: u32,
}

impl<R> ApplicationHandler for Application<R>
where
    R: GobsGame + 'static,
{
    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn resumed(&mut self, event_loop: &winit::event_loop::ActiveEventLoop) {
        let window_attributes = Window::default_attributes()
            .with_inner_size(LogicalSize::new(self.width, self.height))
            .with_title(&self.title)
            .with_resizable(true);

        let window = event_loop
            .create_window(window_attributes)
            .expect("Create main window");

        tracing::info!(target: logger::EVENTS, "Start main loop");

        self.build(Some(window)).block_on();

        self.timer.reset();
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn window_event(
        &mut self,
        event_loop: &winit::event_loop::ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: winit::event::WindowEvent,
    ) {
        tracing::trace!(target: logger::EVENTS, "evt={:?}", event);

        match event {
            WindowEvent::CloseRequested => {
                tracing::info!(target: logger::EVENTS, "Stopping");
                self.close_requested = true;
            }

            WindowEvent::Resized(_) => {
                self.process_resize();
            }
            WindowEvent::RedrawRequested => {
                let delta = self.timer.delta();

                if self.close_requested {
                    return;
                }

                self.accumulator += delta.min(0.25);

                while !self.close_requested && self.accumulator >= self.dt {
                    self.accumulator -= self.dt;
                    self.process_simulation(self.dt);
                }

                self.process_render(delta);
            }
            _ => self.process_inputs(event),
        }

        if self.close_requested {
            self.close();
            event_loop.exit();
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn device_event(
        &mut self,
        _event_loop: &winit::event_loop::ActiveEventLoop,
        _device_id: winit::event::DeviceId,
        event: winit::event::DeviceEvent,
    ) {
        tracing::trace!(target: logger::EVENTS, "evt={:?}", event);

        if let DeviceEvent::MouseMotion { delta } = event {
            self.inputs.push(Input::MouseMotion(delta.0, delta.1))
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn about_to_wait(&mut self, _event_loop: &winit::event_loop::ActiveEventLoop) {
        if let Some(renderer) = &mut self.renderer {
            renderer.gfx.request_redraw();
        }
    }
}

impl<R> Application<R>
where
    R: GobsGame + 'static,
{
    pub fn new(title: &str, width: u32, height: u32) -> Application<R> {
        Application {
            context: None,
            runnable: None,
            timer: Timer::new(),
            renderer: None,
            ui: None,
            inputs: Vec::new(),
            config: Self::default_config(),
            snapshot: Snapshot::default(),
            snapshot_prev: Snapshot::default(),
            close_requested: false,
            is_minimized: false,
            title: title.to_string(),
            width,
            height,
            accumulator: 0.,
            dt: 1.,
            max_ticks: 0,
        }
    }

    pub async fn build(&mut self, window: Option<Window>) {
        #[cfg(debug_assertions)]
        let validation_enabled = true;
        #[cfg(not(debug_assertions))]
        let validation_enabled = false;

        tracing::info!(target: logger::INIT, "Running with validation layers: {}", validation_enabled);

        config_service().init(self.config.clone());

        if let Ok(config_override) = std::env::var("GOBS_CONFIG") {
            config()
                .write()
                .parse_string(&config_override)
                .expect("Override config from environment");
        }

        // TODO: hide HAL implementation behind feature
        let mut gfx = VulkanHAL::create_hal(&self.title, window, validation_enabled);

        let resource_manager = Self::build_resource_manager(gfx.as_mut());
        resource_manager_service().init(resource_manager);

        let ui = UIRenderer::new(gfx.get_extent()).expect("Build ui renderer");

        let ui_context = UIContext::new(gfx.get_extent());

        let mut context = R::Context::new(&self.title, ui_context);
        context.set_extent(gfx.get_extent());

        let mut renderer = Renderer::new(gfx);

        let mut runnable = R::create_with_gfx(&mut context, renderer.gfx.as_mut())
            .await
            .expect("Create runnable");
        runnable.start(&mut context).await;
        runnable.extract(&context, &mut self.snapshot);
        self.snapshot_prev = self.snapshot.clone();

        self.context = Some(context);
        self.runnable = Some(runnable);
        self.renderer = Some(renderer);
        self.ui = Some(ui);

        let config = config().read();

        let tick_rate = config.get_float(GameConfig::TickRate);
        assert!(tick_rate > 0.);
        self.dt = 1. / tick_rate;

        self.max_ticks = config.get_int(GameConfig::MaxTicks);
    }

    pub fn with_config<F>(mut self, mut f: F) -> Self
    where
        F: FnMut(&mut GobsConfig),
    {
        f(&mut self.config);

        self
    }

    fn build_resource_manager(gfx: &mut GfxContext) -> SharedResourceManager {
        let resource_manager = SharedResourceManager::new(gfx.frames_in_flight());

        {
            let mut resource_manager = resource_manager.lock();

            let pipeline_loader = PipelineLoader::new();
            resource_manager.register_resource::<Pipeline, GfxContext>(pipeline_loader);

            let material_loader = MaterialLoader::new();
            resource_manager.register_resource::<Material, GfxContext>(material_loader);

            let material_instance_loader = MaterialInstanceLoader::new();
            resource_manager
                .register_resource::<MaterialInstance, GfxContext>(material_instance_loader);
        }

        resource_manager
    }

    pub fn default_config() -> GobsConfig {
        let config = GobsConfig::default();
        config.register::<RenderConfig>();
        config.register::<GameConfig>();
        config.register::<RenderHalConfig>();
        config.register::<GltfConfig>();

        config
    }

    pub fn run_once<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut R, &mut R::Context),
    {
        if let (Some(runnable), Some(context)) = (&mut self.runnable, &mut self.context) {
            f(runnable, context);
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn update_frame(renderer: &mut Renderer, delta: f32) {
        {
            let mut resource_manager = resource_manager().lock();

            resource_manager.update::<Pipeline, GfxContext>(renderer.gfx.as_mut());
            resource_manager.update::<Material, GfxContext>(renderer.gfx.as_mut());
            resource_manager.update::<MaterialInstance, GfxContext>(renderer.gfx.as_mut());

            resource_manager.stores_mut().update();
        }

        renderer.update(delta);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn run(&mut self) {
        let event_loop = EventLoop::new().expect("Create main loop");
        event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);

        event_loop.run_app(self).expect("Run main loop");
    }

    fn process_resize(&mut self) {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(renderer) = &mut self.renderer
            && let Some(ui) = &mut self.ui
        {
            renderer.resize();
            let extent = renderer.extent();
            let (width, height) = extent.into();

            tracing::trace!(target: logger::EVENTS,
                "Resize to : {}/{}", width, height);

            ui.resize(width, height);
            context.ui_mut().resize(width, height);
            context.set_extent(extent);
            runnable.resize(context);
        }
    }

    fn process_inputs(&mut self, event: winit::event::WindowEvent) {
        match event {
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: key_code,
                        state,
                        text,
                        ..
                    },
                ..
            } => match key_code {
                keyboard::Key::Named(NamedKey::Escape) => {
                    tracing::info!(target: logger::EVENTS, "Stopping");
                    self.close_requested = true;
                }
                _ => {
                    let key = key_code.into();
                    match state {
                        ElementState::Pressed => {
                            self.inputs.push(Input::KeyPressed(key));
                            if let Some(text) = text {
                                for c in text.chars().filter(|c| !c.is_control()) {
                                    self.inputs.push(Input::Char(c));
                                }
                            }
                        }
                        ElementState::Released => {
                            self.inputs.push(Input::KeyReleased(key));
                        }
                    }
                }
            },
            WindowEvent::CursorMoved { position, .. } => {
                self.inputs.push(Input::CursorMoved(position.x, position.y));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(_, scroll) => scroll * 100.,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y: scroll, .. }) => {
                        scroll as f32
                    }
                };
                self.inputs.push(Input::MouseWheel(delta));
            }
            WindowEvent::MouseInput { button, state, .. } => match state {
                ElementState::Pressed => self.inputs.push(Input::MousePressed(button.into())),
                ElementState::Released => self.inputs.push(Input::MouseReleased(button.into())),
            },
            _ => (),
        }
    }

    fn process_simulation(&mut self, delta: f32) {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
        {
            // tick starts at 1
            context.set_tick(context.tick() + 1);

            if self.max_ticks > 0 && context.tick() >= self.max_ticks as u64 {
                tracing::info!(target: logger::EVENTS, "Max ticks exceeded, stopping");
                self.close_requested = true;
            }

            for input in self.inputs.drain(..) {
                context.ui_mut().input(input);
                runnable.input(context, input);
            }

            runnable.update(context, delta);

            std::mem::swap(&mut self.snapshot, &mut self.snapshot_prev);
            self.snapshot.reset();
            runnable.extract(context, &mut self.snapshot);
        }
    }

    fn process_render(&mut self, delta: f32) {
        // Resize on un-minimize
        if let Some(renderer) = &self.renderer
            && !renderer.gfx.is_minimized()
            && self.is_minimized
        {
            self.is_minimized = false;
            self.process_resize();
        }

        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(renderer) = &mut self.renderer
            && let Some(ui) = &mut self.ui
        {
            tracing::trace!(target: logger::EVENTS, "[Redraw] FPS: {}", renderer.fps());

            context.set_frame_number(renderer.frame_number());

            if !renderer.gfx.is_minimized() {
                Self::update_frame(renderer, delta);

                if let Some(ui_frame) = context.ui_mut().take_frame() {
                    ui.update(ui_frame).expect("Update ui");
                }

                match runnable.render(context, renderer.gfx.as_mut()) {
                    Ok(RenderMode::Bypass) => (),
                    Ok(RenderMode::Engine) => {
                        let extent = renderer.extent();

                        let (draw_bounds, draw_wire) = {
                            let config = config().read();
                            (
                                config.get_bool(RenderConfig::DrawBounds),
                                config.get_bool(RenderConfig::DrawWire),
                            )
                        };
                        let mut builder = RenderBuilder::new(renderer)
                            .draw_bounds(draw_bounds)
                            .draw_wire(draw_wire);

                        if let Err(msg) = builder.add_renderable(ui, RenderType::Ui) {
                            tracing::error!(target: logger::RENDER, "Cannot add ui to render: {}", msg)
                        }

                        let alpha = self.accumulator / self.dt;

                        let snapshot =
                            SnapshotDelta::new(&self.snapshot_prev, &self.snapshot, alpha, extent);

                        if let Err(msg) = builder.add_renderable(&snapshot, RenderType::Scene) {
                            tracing::error!(target: logger::RENDER, "Cannot add scene to render: {}", msg)
                        }

                        match builder.build() {
                            Ok(_) => {}
                            Err(RenderError::Lost | RenderError::Outdated) => {}
                            Err(e) => tracing::error!(target: logger::EVENTS, "{:?}", e),
                        }
                    }
                    Err(RenderError::Lost | RenderError::Outdated) => {}
                    Err(e) => {
                        tracing::error!(target: logger::RENDER, "Error while rendering: {:?}", e)
                    }
                }

                tracing_tracy::client::frame_mark();

                renderer.next_frame();
            } else {
                self.is_minimized = true;
            }
        }
    }

    pub fn close(&mut self) {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
        {
            runnable.close(context);
            if let Some(r) = &mut self.renderer {
                r.wait()
            };
        }
    }
}

pub enum RenderMode {
    Engine,
    Bypass,
}

#[expect(async_fn_in_trait)]
pub trait GobsGame: Sized {
    type Context: GobsContext;

    async fn create(_ctx: &mut Self::Context) -> Result<Self, AppError> {
        unimplemented!("Implement create or create_with_gfx");
    }
    async fn create_with_gfx(
        ctx: &mut Self::Context,
        _gfx: &mut GfxContext,
    ) -> Result<Self, AppError> {
        Self::create(ctx).await
    }
    async fn start(&mut self, ctx: &mut Self::Context);
    fn update(&mut self, ctx: &mut Self::Context, delta: f32);
    fn extract(&self, _ctx: &Self::Context, _snapshot: &mut Snapshot) {}
    fn render(
        &mut self,
        _ctx: &Self::Context,
        _gfx: &mut GfxContext,
    ) -> Result<RenderMode, RenderError> {
        Ok(RenderMode::Engine)
    }
    fn input(&mut self, ctx: &mut Self::Context, input: Input);
    fn resize(&mut self, ctx: &mut Self::Context);
    fn close(&mut self, ctx: &mut Self::Context);
}
