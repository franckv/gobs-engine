mod pipeline;

use gobs_render_hal::GfxContext;
use gobs_resource::{cache::ResourceCache, resource_manager};

pub(crate) use pipeline::{ComputePipelineDescriptor, GraphicsPipelineDescriptor, PipelineCache};

use crate::resources::{Mesh, MeshLoader, Texture, TextureLoader};

pub(crate) struct RenderCache {
    pub(crate) mesh: ResourceCache<MeshLoader>,
    pub(crate) texture: ResourceCache<TextureLoader>,
    pub(crate) pipeline: PipelineCache,
}

impl RenderCache {
    pub(crate) fn new(gfx: &mut GfxContext) -> Self {
        Self {
            mesh: ResourceCache::new(MeshLoader::new(gfx), gfx.frames_in_flight()),
            texture: ResourceCache::new(TextureLoader::new(gfx), gfx.frames_in_flight()),
            pipeline: PipelineCache::new(),
        }
    }

    pub(crate) fn update(&mut self, gfx: &mut GfxContext) {
        self.mesh.update(gfx);
        self.texture.update(gfx);

        let mut resource_manager = resource_manager().lock();
        let stores = resource_manager.stores_mut();

        for handle in stores.drain_removed::<Mesh>() {
            self.mesh.remove(handle);
        }
        for handle in stores.drain_removed::<Texture>() {
            self.texture.remove(handle);
        }
    }

    pub(crate) fn flush(&mut self, gfx: &mut GfxContext) {
        self.mesh.flush(gfx);
        self.texture.flush(gfx);
    }

    pub(crate) fn clear(&mut self, gfx: &mut GfxContext) {
        self.mesh.clear(gfx, true);
        self.texture.clear(gfx, true);
        self.pipeline.clear(gfx);
    }
}
