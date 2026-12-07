use std::sync::Arc;

use egui::{
    Event, FullOutput, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, RawInput, Rect,
    TouchPhase, epaint::Primitive,
};
use parking_lot::RwLock;
use tracing::Level;

use gobs_core::{GobsConfig, ImageExtent2D, Input, Key, MouseButton, Transform, logger};
use gobs_graphics::BoundingBox;
use gobs_render::{
    GfxContext, Model, RenderBatch, RenderFlags, RenderMeshBuilder, RenderModelBuilder, Renderable,
};
use gobs_resource::{ResourceError, ResourceManager, SharedResourceManager};

use crate::texture::TextureManager;

const PIXEL_PER_POINT: f32 = 1.;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct UIVertex {
    position: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
}

pub struct UIRenderer {
    ectx: egui::Context,
    width: f32,
    height: f32,
    textures: TextureManager,
    input: Vec<Input>,
    mouse_position: (f32, f32),
    output: RwLock<Option<FullOutput>>,
}

impl UIRenderer {
    pub fn new(
        extent: ImageExtent2D,
        config: GobsConfig,
        resource_manager: &mut ResourceManager,
    ) -> Self {
        let ectx = egui::Context::default();

        let (width, height): (f32, f32) = extent.into();

        ectx.set_pixels_per_point(PIXEL_PER_POINT);

        let textures = TextureManager::new(config, resource_manager);

        UIRenderer {
            ectx,
            width,
            height,
            textures,
            input: Vec::new(),
            mouse_position: (0., 0.),
            output: RwLock::new(None),
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn draw_ui<F>(&mut self, delta: f32, callback: F)
    where
        F: FnMut(&mut egui::Ui),
    {
        let input = self.prepare_inputs(delta);
        let output = self.ectx.run_ui(input, callback);

        self.output.write().replace(output);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update(&mut self, ctx: &mut GfxContext, resource_manager: &mut ResourceManager) {
        if let Some(output) = self.output.write().as_mut() {
            self.textures.update(ctx, output, resource_manager);
        }
    }

    fn get_key(key: Key) -> egui::Key {
        match key {
            Key::N0 => egui::Key::Num0,
            Key::N1 => egui::Key::Num1,
            Key::N2 => egui::Key::Num2,
            Key::N3 => egui::Key::Num3,
            Key::N4 => egui::Key::Num4,
            Key::N5 => egui::Key::Num5,
            Key::N6 => egui::Key::Num6,
            Key::N7 => egui::Key::Num7,
            Key::N8 => egui::Key::Num8,
            Key::N9 => egui::Key::Num9,
            Key::Minus => egui::Key::Minus,
            Key::Plus => egui::Key::Plus,
            Key::Equals => egui::Key::Equals,
            Key::A => egui::Key::A,
            Key::B => egui::Key::B,
            Key::C => egui::Key::C,
            Key::D => egui::Key::D,
            Key::E => egui::Key::E,
            Key::F => egui::Key::F,
            Key::G => egui::Key::G,
            Key::H => egui::Key::H,
            Key::I => egui::Key::I,
            Key::J => egui::Key::J,
            Key::K => egui::Key::K,
            Key::L => egui::Key::L,
            Key::M => egui::Key::M,
            Key::N => egui::Key::N,
            Key::O => egui::Key::O,
            Key::P => egui::Key::P,
            Key::Q => egui::Key::Q,
            Key::R => egui::Key::R,
            Key::S => egui::Key::S,
            Key::T => egui::Key::T,
            Key::U => egui::Key::U,
            Key::V => egui::Key::V,
            Key::W => egui::Key::W,
            Key::X => egui::Key::X,
            Key::Y => egui::Key::Y,
            Key::Z => egui::Key::Z,
            Key::Backspace => egui::Key::Backspace,
            Key::Return => egui::Key::Enter,
            Key::Space => egui::Key::Space,
            Key::Tab => egui::Key::Tab,
            Key::Left => egui::Key::ArrowLeft,
            Key::Right => egui::Key::ArrowRight,
            Key::Up => egui::Key::ArrowUp,
            Key::Down => egui::Key::ArrowDown,
            Key::PageUp => egui::Key::PageUp,
            Key::PageDown => egui::Key::PageDown,
            Key::LShift => egui::Key::ShiftLeft,
            _ => egui::Key::Escape,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn prepare_inputs(&mut self, delta: f32) -> RawInput {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Default::default(),
                [self.width, self.height].into(),
            )),
            predicted_dt: delta,
            ..Default::default()
        };

        self.input.drain(..).for_each(|e| match e {
            Input::KeyPressed(key) => {
                input.events.push(Event::Key {
                    key: Self::get_key(key),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                });
            }
            Input::KeyReleased(key) => {
                input.events.push(Event::Key {
                    key: Self::get_key(key),
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                });
            }
            Input::Char(c) => {
                input.events.push(Event::Text(c.to_string()));
            }
            Input::MousePressed(button) => match button {
                MouseButton::Left => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Right => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Middle => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Middle,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                _ => {}
            },
            Input::MouseReleased(button) => match button {
                MouseButton::Left => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Right => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Secondary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Middle => {
                    input.events.push(Event::PointerButton {
                        pos: self.mouse_position.into(),
                        button: PointerButton::Middle,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                _ => {}
            },
            Input::MouseWheel(delta) => input.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: (0., delta).into(),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: MouseWheelSource::Unknown,
            }),
            Input::CursorMoved(x, y) => {
                self.mouse_position = (x as f32, y as f32);
                input
                    .events
                    .push(Event::PointerMoved(self.mouse_position.into()));
            }
            _ => (),
        });

        input
    }

    pub fn input(&mut self, input: Input) {
        self.input.push(input);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn load_model(
        &self,
        resource_manager: SharedResourceManager,
        output: FullOutput,
    ) -> Option<Arc<Model>> {
        tracing::debug!(target: logger::UI, "Loading model");

        let span = tracing::span!(target: logger::PROFILE, Level::TRACE, "Tesselate").entered();

        let primitives = self.ectx.tessellate(output.shapes, PIXEL_PER_POINT);

        span.exit();

        tracing::debug!(target: logger::UI, "Load {} primitives", primitives.len());

        if primitives.is_empty() {
            return None;
        }

        let mut layer = 1;

        let mut meshes = Vec::new();

        for primitive in &primitives {
            let span =
                tracing::span!(target: logger::PROFILE, Level::TRACE, "Primitive", "{}", layer)
                    .entered();

            if let Primitive::Mesh(m) = &primitive.primitive {
                tracing::trace!(target: logger::UI,
                    "Primitive: {} vertices, {} indices, texture id: {:?}",
                    m.vertices.len(),
                    m.indices.len(),
                    m.texture_id
                );

                if !self.textures.has_font_id(&m.texture_id) {
                    tracing::debug!(target: logger::UI, "Missing texture: {:?}", m.texture_id);
                    continue;
                }

                let mut vertices = Vec::with_capacity(m.vertices.len());

                for vertex in &m.vertices {
                    vertices.push(UIVertex {
                        position: [
                            vertex.pos.x.min(self.width),
                            (self.height - vertex.pos.y).min(self.height),
                            0.,
                        ],
                        color: [
                            vertex.color.r() as f32 / 255.,
                            vertex.color.g() as f32 / 255.,
                            vertex.color.b() as f32 / 255.,
                            vertex.color.a() as f32 / 255.,
                        ],
                        uv: [vertex.uv.x, vertex.uv.y],
                    });
                }

                let vertices = bytemuck::cast_slice(&vertices).to_vec();

                let material = self.textures.font_by_id(&m.texture_id).unwrap();
                let mesh = RenderMeshBuilder::new(resource_manager.clone(), "ui")
                    .with_bytes(vertices, m.indices.clone())
                    .for_material(material)
                    .with_layer(layer)
                    .transient(true)
                    .build();

                meshes.push((mesh, material));

                layer += 1;
            } else {
                tracing::error!(target: logger::UI, "Primitive unknown");
            }

            span.exit();
        }

        let mut model = RenderModelBuilder::new(resource_manager.clone(), "ui");

        for (mesh, material) in meshes {
            model = model.with_mesh(mesh).with_material(material);
        }
        Some(model.build())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width as f32;
        self.height = height as f32;
    }
}

impl Renderable for UIRenderer {
    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw(
        &self,
        ctx: &mut GfxContext,
        resource_manager: SharedResourceManager,
        batch: &mut RenderBatch,
        transform: Option<Transform>,
        bounding_box: Option<BoundingBox>,
        render_flags: RenderFlags,
    ) -> Result<(), ResourceError> {
        if let Some(output) = self.output.write().take() {
            let transform = match transform {
                Some(transform) => transform,
                None => Transform::IDENTITY,
            };

            if let Some(model) = self.load_model(resource_manager.clone(), output) {
                batch.add_model(
                    ctx,
                    &mut resource_manager.lock(),
                    model,
                    transform,
                    bounding_box,
                    render_flags,
                )?;
            }

            batch.add_extent_data(ImageExtent2D::new(self.width as u32, self.height as u32));
        }

        Ok(())
    }
}
