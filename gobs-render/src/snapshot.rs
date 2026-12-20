use std::sync::Arc;

use gobs_core::Transform;
use gobs_graphics::{BoundingBox, Camera, Light};
use gobs_render_material::RenderFlags;

use crate::{Model, Renderable};

pub struct SnapshotItem {
    model: Arc<Model>,
    transform: Transform,
    bounding_box: Option<BoundingBox>,
    render_flags: RenderFlags,
}

#[derive(Default)]
pub struct Snapshot {
    items: Vec<SnapshotItem>,
    lights: Vec<(Light, Transform)>,
    camera: (Camera, Transform),
}

impl Snapshot {
    pub fn reset(&mut self) {
        self.items.clear();
        self.lights.clear();
    }

    pub fn add_model(
        &mut self,
        model: Arc<Model>,
        transform: Transform,
        bounding_box: Option<BoundingBox>,
        render_flags: RenderFlags,
    ) {
        self.items.push(SnapshotItem {
            model,
            transform,
            bounding_box,
            render_flags,
        });
    }

    pub fn add_light(&mut self, light: Light, transform: Transform) {
        self.lights.push((light, transform));
    }

    pub fn set_camera(&mut self, camera: Camera, transform: Transform) {
        self.camera = (camera, transform);
    }
}

impl Renderable for Snapshot {
    fn draw(
        &self,
        ctx: &mut gobs_render_hal::GfxContext,
        resource_manager: gobs_resource::SharedResourceManager,
        batch: &mut crate::RenderBatch,
        render_flags: RenderFlags,
    ) -> Result<(), gobs_resource::ResourceError> {
        let mut resource_manager = resource_manager.lock();

        for item in &self.items {
            batch.add_model(
                ctx,
                &mut resource_manager,
                item.model.clone(),
                item.transform,
                item.bounding_box,
                item.render_flags | render_flags,
            )?;
        }

        if let Some((light, light_transform)) = self.lights.first() {
            batch.add_camera_data(&self.camera.0, self.camera.1, light, *light_transform);
        }

        Ok(())
    }
}
