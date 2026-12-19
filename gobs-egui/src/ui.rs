use std::sync::Arc;

use egui::{ClippedPrimitive, epaint::Primitive};
use tracing::Level;

use gobs_core::{GobsConfig, ImageExtent2D, Input, Transform, logger};
use gobs_graphics::BoundingBox;
use gobs_render::{
    GfxContext, Model, RenderBatch, RenderFlags, RenderMeshBuilder, RenderModelBuilder, Renderable,
};
use gobs_resource::{ResourceError, SharedResourceManager};

use crate::{UIContext, texture::TextureManager};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct UIVertex {
    position: [f32; 3],
    color: [f32; 4],
    uv: [f32; 2],
}

pub struct UIRenderer {
    context: UIContext,
    resource_manager: SharedResourceManager,
    textures: TextureManager,
    model: Option<Arc<Model>>,
}

impl UIRenderer {
    pub fn new(
        extent: ImageExtent2D,
        config: GobsConfig,
        resource_manager: SharedResourceManager,
    ) -> Self {
        let context = UIContext::new(extent);

        let textures = TextureManager::new(config, &mut resource_manager.lock());

        UIRenderer {
            context,
            resource_manager,
            textures,
            model: None,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn draw_ui<F>(&mut self, delta: f32, callback: F)
    where
        F: FnMut(&mut egui::Ui),
    {
        self.context.update(callback, delta);

        if let Some(ui_frame) = self.context.frame() {
            self.textures
                .update(ui_frame.textures_delta, &mut self.resource_manager.lock());
            self.load_model(&ui_frame.primitives);
        }
    }

    pub fn input(&mut self, input: Input) {
        self.context.input(input);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn drop_model(&mut self) {
        let resource_manager = &mut self.resource_manager.lock();

        if let Some(model) = self.model.take() {
            for (mesh, _) in &model.meshes {
                resource_manager.schedule_removal(mesh);
            }
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn load_model(&mut self, primitives: &[ClippedPrimitive]) {
        tracing::debug!(target: logger::UI, "Loading model");

        self.drop_model();

        tracing::debug!(target: logger::UI, "Load {} primitives", primitives.len());

        if primitives.is_empty() {
            return;
        }

        let mut layer = 1;

        let mut meshes = Vec::new();

        for primitive in primitives {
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
                            vertex.pos.x.min(self.context.width),
                            (self.context.height - vertex.pos.y).min(self.context.height),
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
                let mesh = RenderMeshBuilder::new(self.resource_manager.clone(), "ui")
                    .with_bytes(vertices, m.indices.clone())
                    .for_material(material)
                    .with_layer(layer)
                    .build();

                meshes.push((mesh, material));

                layer += 1;
            } else {
                tracing::error!(target: logger::UI, "Primitive unknown");
            }

            span.exit();
        }

        let mut model = RenderModelBuilder::new(self.resource_manager.clone(), "ui");

        for (mesh, material) in meshes {
            model = model.with_mesh(mesh).with_material(material);
        }

        self.model = Some(model.build());
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.context.width = width as f32;
        self.context.height = height as f32;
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
        if let Some(model) = self.model.clone() {
            let transform = match transform {
                Some(transform) => transform,
                None => Transform::IDENTITY,
            };

            batch.add_model(
                ctx,
                &mut resource_manager.lock(),
                model,
                transform,
                bounding_box,
                render_flags,
            )?;

            batch.add_extent_data(ImageExtent2D::new(
                self.context.width as u32,
                self.context.height as u32,
            ));
        }

        Ok(())
    }
}
