use std::{hash::Hash, sync::Arc};

use indexmap::IndexMap;

use gobs_core::{ImageExtent2D, Transform};
use gobs_graphics::{BoundingBox, Camera, Light};
use gobs_render_hal::GfxContext;
use gobs_render_material::RenderFlags;
use gobs_resource::{ResourceError, SharedResourceManager};

use crate::{Model, RenderBatch, Renderable};

#[derive(Clone)]
pub struct SnapshotItem {
    model: Arc<Model>,
    transform: Transform,
    bounding_box: Option<BoundingBox>,
    render_flags: RenderFlags,
}

#[derive(Clone, Default)]
pub struct Snapshot {
    items: IndexMap<u64, SnapshotItem>,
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
        id: u64,
        model: Arc<Model>,
        transform: Transform,
        bounding_box: Option<BoundingBox>,
        render_flags: RenderFlags,
    ) {
        debug_assert!(!self.items.contains_key(&id));

        self.items.insert(
            id,
            SnapshotItem {
                model,
                transform,
                bounding_box,
                render_flags,
            },
        );
    }

    pub fn add_light(&mut self, light: Light, transform: Transform) {
        self.lights.push((light, transform));
    }

    pub fn set_camera(&mut self, camera: Camera, transform: Transform) {
        self.camera = (camera, transform);
    }

    pub fn get_id(key: impl Hash) -> u64 {
        ahash::RandomState::with_seeds(0, 0, 0, 0).hash_one(key)
    }
}

impl Renderable for Snapshot {
    fn draw(
        &self,
        ctx: &mut GfxContext,
        resource_manager: SharedResourceManager,
        batch: &mut RenderBatch,
        render_flags: RenderFlags,
    ) -> Result<(), ResourceError> {
        let mut resource_manager = resource_manager.lock();

        for (_, item) in &self.items {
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

pub struct SnapshotDelta<'a> {
    previous: &'a Snapshot,
    current: &'a Snapshot,
    t: f32,
    extent: ImageExtent2D,
}

impl<'a> SnapshotDelta<'a> {
    pub fn new(
        previous: &'a Snapshot,
        current: &'a Snapshot,
        t: f32,
        extent: ImageExtent2D,
    ) -> Self {
        Self {
            previous,
            current,
            t,
            extent,
        }
    }
}

impl<'a> Renderable for SnapshotDelta<'a> {
    fn draw(
        &self,
        ctx: &mut GfxContext,
        resource_manager: SharedResourceManager,
        batch: &mut RenderBatch,
        render_flags: RenderFlags,
    ) -> Result<(), ResourceError> {
        let mut resource_manager = resource_manager.lock();

        for (id, item) in &self.current.items {
            let old_item = if let Some(old_item) = self.previous.items.get(id) {
                old_item
            } else {
                item
            };

            batch.add_model(
                ctx,
                &mut resource_manager,
                item.model.clone(),
                old_item.transform.lerp(&item.transform, self.t),
                item.bounding_box,
                item.render_flags | render_flags,
            )?;
        }

        if let Some((light, light_transform)) = self.current.lights.first() {
            let mut camera = self.current.camera.0.clone();
            camera.resize(self.extent.width, self.extent.height);

            batch.add_camera_data(
                &camera,
                self.previous.camera.1.lerp(&self.current.camera.1, self.t),
                light,
                *light_transform,
            );
        }

        Ok(())
    }
}
