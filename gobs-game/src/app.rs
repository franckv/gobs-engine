use pollster::FutureExt;
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{DeviceEvent, ElementState, KeyEvent, MouseScrollDelta, WindowEvent},
    event_loop::EventLoop,
    keyboard::{self, NamedKey},
    window::Window,
};

use gobs_assets::config::GltfConfig;
use gobs_core::{ConfigReader, ConfigWriter as _, GobsConfig, Input, logger, utils::timer::Timer};
use gobs_egui::UIRenderer;
use gobs_render::{
    GfxContext, Material, MaterialInstance, MaterialInstanceLoader, MaterialLoader, Mesh,
    MeshLoader, Pipeline, PipelineLoader, RenderBuilder, RenderConfig, RenderError,
    RenderHalConfig, RenderType, Renderable, Renderer, Texture, TextureLoader,
};
use gobs_render_hal::create_hal;
use gobs_resource::SharedResourceManager;

use crate::{AppError, context::GobsContext};

pub struct Application<R>
where
    R: GobsGame + 'static,
{
    pub runnable: Option<R>,
    pub context: Option<R::Context>,
    pub timer: Timer,
    resource_manager: Option<SharedResourceManager>,
    renderer: Option<Renderer>,
    ui: Option<UIRenderer>,
    config: GobsConfig,

    close_requested: bool,
    is_minimized: bool,
    title: String,
    width: u32,
    height: u32,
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

        let window = event_loop.create_window(window_attributes).unwrap();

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

            WindowEvent::Resized(physical_size) => {
                self.process_resize(physical_size);
            }
            WindowEvent::RedrawRequested => {
                let delta = self.timer.delta();

                if self.close_requested {
                    return;
                }

                self.process_simulation(delta);
                self.process_render().unwrap();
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
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(ui) = &mut self.ui
        {
            tracing::trace!(target: logger::EVENTS, "evt={:?}", event);

            if let DeviceEvent::MouseMotion { delta } = event {
                Self::process_input(context, ui, runnable, Input::MouseMotion(delta.0, delta.1))
            }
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
            resource_manager: None,
            renderer: None,
            ui: None,
            config: Self::default_config(),

            close_requested: false,
            is_minimized: false,
            title: title.to_string(),
            width,
            height,
        }
    }

    pub async fn build(&mut self, window: Option<Window>) {
        #[cfg(debug_assertions)]
        let validation_enabled = true;
        #[cfg(not(debug_assertions))]
        let validation_enabled = false;

        tracing::info!(target: logger::INIT, "Running with validation layers: {}", validation_enabled);

        let mut gfx = create_hal(&self.title, window, self.config.clone(), validation_enabled);

        let resource_manager = Self::build_resource_manager(gfx.as_mut());

        let mut context =
            R::Context::new(&self.title, self.config.clone(), resource_manager.clone());
        context.set_extent(gfx.get_extent());

        let ui = UIRenderer::new(
            gfx.as_ref(),
            self.config.clone(),
            &mut resource_manager.lock(),
        );
        let mut renderer = Renderer::new(gfx, self.config.clone(), &mut resource_manager.lock());

        let mut runnable = R::create_with_gfx(&mut context, renderer.gfx.as_mut())
            .await
            .unwrap();
        runnable.start(&mut context).await;

        self.context = Some(context);
        self.runnable = Some(runnable);
        self.resource_manager = Some(resource_manager);
        self.ui = Some(ui);
        self.renderer = Some(renderer);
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

            let texture_loader = TextureLoader::new(gfx);
            resource_manager.register_resource::<Texture, GfxContext>(texture_loader);

            let mesh_loader = MeshLoader::new(gfx);
            resource_manager.register_resource::<Mesh, GfxContext>(mesh_loader);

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
        let mut config = GobsConfig::default();
        config.register::<RenderConfig>();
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
    fn pre_update(renderer: &mut Renderer, resource_manager: SharedResourceManager, delta: f32) {
        renderer.update(delta);

        let mut resource_manager = resource_manager.lock();

        resource_manager.update::<Texture, GfxContext>(renderer.gfx.as_mut());
        resource_manager.update::<Mesh, GfxContext>(renderer.gfx.as_mut());
        resource_manager.update::<Pipeline, GfxContext>(renderer.gfx.as_mut());
        resource_manager.update::<Material, GfxContext>(renderer.gfx.as_mut());
        resource_manager.update::<MaterialInstance, GfxContext>(renderer.gfx.as_mut());
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn post_update(
        renderer: &mut Renderer,
        ui: &mut UIRenderer,
        resource_manager: SharedResourceManager,
    ) {
        ui.update(renderer.gfx.as_mut(), &mut resource_manager.lock());
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn run(&mut self) {
        let event_loop = EventLoop::new().unwrap();
        event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);

        event_loop.run_app(self).unwrap();
    }

    fn process_resize(&mut self, physical_size: PhysicalSize<u32>) {
        tracing::trace!(target: logger::EVENTS,
            "Resize to : {}/{}",
            physical_size.width,
            physical_size.height
        );

        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(renderer) = &mut self.renderer
            && let Some(ui) = &mut self.ui
        {
            renderer.resize();
            let extent = renderer.extent();
            let (width, height) = extent.into();
            ui.resize(width, height);
            context.set_extent(extent);
            runnable.resize(context);
        }
    }

    fn process_inputs(&mut self, event: winit::event::WindowEvent) {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(ui) = &mut self.ui
        {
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
                                Self::process_input(context, ui, runnable, Input::KeyPressed(key));
                                if let Some(text) = text {
                                    for c in text.chars().filter(|c| !c.is_control()) {
                                        Self::process_input(context, ui, runnable, Input::Char(c));
                                    }
                                }
                            }
                            ElementState::Released => {
                                Self::process_input(context, ui, runnable, Input::KeyReleased(key));
                            }
                        }
                    }
                },
                WindowEvent::CursorMoved { position, .. } => {
                    Self::process_input(
                        context,
                        ui,
                        runnable,
                        Input::CursorMoved(position.x, position.y),
                    );
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let delta = match delta {
                        MouseScrollDelta::LineDelta(_, scroll) => scroll * 100.,
                        MouseScrollDelta::PixelDelta(PhysicalPosition { y: scroll, .. }) => {
                            scroll as f32
                        }
                    };
                    Self::process_input(context, ui, runnable, Input::MouseWheel(delta));
                }
                WindowEvent::MouseInput { button, state, .. } => match state {
                    ElementState::Pressed => Self::process_input(
                        context,
                        ui,
                        runnable,
                        Input::MousePressed(button.into()),
                    ),
                    ElementState::Released => Self::process_input(
                        context,
                        ui,
                        runnable,
                        Input::MouseReleased(button.into()),
                    ),
                },
                _ => (),
            }
        }
    }

    fn process_input(
        context: &mut R::Context,
        ui: &mut UIRenderer,
        runnable: &mut R,
        input: Input,
    ) {
        ui.input(input);
        runnable.input(context, input);
    }

    fn process_simulation(&mut self, delta: f32) {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(renderer) = &mut self.renderer
            && let Some(resource_manager) = &mut self.resource_manager
            && let Some(ui) = &mut self.ui
            && runnable.should_update(context)
        {
            Self::pre_update(renderer, resource_manager.clone(), delta);
            // tick starts at 1
            context.set_tick(context.tick() + 1);
            runnable.update(context, delta);
            Self::post_update(renderer, ui, resource_manager.clone());
        }
    }

    fn process_render(&mut self) -> Result<(), RenderError> {
        if let Some(runnable) = &mut self.runnable
            && let Some(context) = &mut self.context
            && let Some(renderer) = &mut self.renderer
            && let Some(resource_manager) = &mut self.resource_manager
            && let Some(ui) = &mut self.ui
        {
            tracing::trace!(target: logger::EVENTS, "[Redraw] FPS: {}", renderer.fps());

            context.set_frame_number(renderer.frame_number());

            if !renderer.gfx.is_minimized() {
                // Resize on un-minimize
                if self.is_minimized {
                    self.is_minimized = false;
                    renderer.resize();
                    let extent = renderer.extent();
                    let (width, height) = extent.into();
                    ui.resize(width, height);
                    context.set_extent(extent);
                }

                match runnable.render(context, renderer.gfx.as_mut()) {
                    Ok(RenderMode::Bypass) => (),
                    Ok(RenderMode::Engine) => {
                        let config = context.config();

                        let mut builder = RenderBuilder::new(renderer, resource_manager.clone())
                            .draw_bounds(config.get_bool(RenderConfig::DrawBounds))
                            .draw_wire(config.get_bool(RenderConfig::DrawWire));

                        builder.add_renderable(ui, RenderType::Ui)?;

                        runnable.extract(context, &mut |r| {
                            // TODO: handle panic
                            builder.add_renderable(r, RenderType::Scene).unwrap();
                        });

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

        Ok(())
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

#[allow(async_fn_in_trait)]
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
    fn should_update(&mut self, _ctx: &mut Self::Context) -> bool {
        true
    }
    fn extract(&mut self, _ctx: &mut Self::Context, _draw: &mut dyn FnMut(&dyn Renderable)) {}
    fn render(
        &mut self,
        _ctx: &mut Self::Context,
        _gfx: &mut GfxContext,
    ) -> Result<RenderMode, RenderError> {
        Ok(RenderMode::Engine)
    }
    fn input(&mut self, ctx: &mut Self::Context, input: Input);
    fn resize(&mut self, ctx: &mut Self::Context);
    fn close(&mut self, ctx: &mut Self::Context);
}
