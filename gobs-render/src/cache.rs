mod material_cache;
mod material_config;
mod material_instance_cache;
mod mesh_cache;
mod pipeline_cache;
mod pipeline_config;
mod texture_cache;
pub(crate) mod upload;

use gobs_render_hal::GfxContext;
use gobs_resource::{
    ResourceHandle,
    cache::{ResourceCache, ResourceState},
    resource_manager,
    store::ResourceStores,
};

use crate::resources::{
    Material, MaterialBackendData, MaterialInstance, MaterialInstanceBackendData,
    MaterialInstanceDependencies, MaterialInstanceProperties, MaterialProperties, Mesh,
    MeshBackendData, MeshProperties, Texture, TextureBackendData, TextureProperties,
};
use material_cache::MaterialLoader;
pub use material_config::MaterialsConfig;
use material_instance_cache::MaterialInstanceLoader;
use mesh_cache::MeshLoader;
pub(crate) use pipeline_cache::{
    ComputePipelineDescriptor, GraphicsPipelineDescriptor, PipelineCache,
};
pub(crate) use pipeline_config::PipelinesConfig;
pub use texture_cache::TextureLoader;
pub(crate) use upload::ResourceUploader;

pub(crate) struct RenderCache {
    mesh: ResourceCache<MeshLoader>,
    texture: ResourceCache<TextureLoader>,
    material: ResourceCache<MaterialLoader>,
    material_instance: ResourceCache<MaterialInstanceLoader>,
    pub(crate) pipeline: PipelineCache,
}

impl RenderCache {
    pub(crate) fn new(gfx: &mut GfxContext) -> Self {
        Self {
            mesh: ResourceCache::new(MeshLoader::new(gfx), gfx.frames_in_flight()),
            texture: ResourceCache::new(TextureLoader::new(gfx), gfx.frames_in_flight()),
            material: ResourceCache::new(MaterialLoader::default(), gfx.frames_in_flight()),
            material_instance: ResourceCache::new(
                MaterialInstanceLoader::default(),
                gfx.frames_in_flight(),
            ),
            pipeline: PipelineCache::new(),
        }
    }

    pub(crate) fn get_mesh(
        &mut self,
        gfx: &mut GfxContext,
        stores: &ResourceStores,
        handle: ResourceHandle<Mesh>,
    ) -> ResourceState<MeshBackendData, MeshProperties> {
        self.mesh.get(gfx, stores, handle)
    }

    pub(crate) fn get_texture(
        &mut self,
        gfx: &mut GfxContext,
        stores: &ResourceStores,
        handle: ResourceHandle<Texture>,
    ) -> ResourceState<TextureBackendData, TextureProperties> {
        self.texture.get(gfx, stores, handle)
    }

    pub(crate) fn get_material(
        &mut self,
        gfx: &mut GfxContext,
        stores: &ResourceStores,
        handle: ResourceHandle<Material>,
    ) -> ResourceState<MaterialBackendData, MaterialProperties> {
        self.material.get(gfx, stores, handle)
    }

    pub(crate) fn get_material_instance(
        &mut self,
        gfx: &mut GfxContext,
        stores: &ResourceStores,
        handle: ResourceHandle<MaterialInstance>,
    ) -> ResourceState<MaterialInstanceBackendData, MaterialInstanceProperties> {
        self.material_instance
            .get_with(gfx, stores, handle, |gfx, descriptor| {
                let material = descriptor.material;

                let (_, props) = self.material.get(gfx, stores, material).loaded()?;

                let textures = descriptor
                    .textures
                    .iter()
                    .map(|&texture| {
                        self.texture
                            .get(gfx, stores, texture)
                            .loaded()
                            .map(|(data, _)| data)
                    })
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(MaterialInstanceDependencies {
                    material: props,
                    textures,
                })
            })
    }

    pub(crate) fn update(&mut self, gfx: &mut GfxContext) {
        self.mesh.update(gfx);
        self.texture.update(gfx);
        self.material.update(gfx);
        self.material_instance.update(gfx);

        let mut resource_manager = resource_manager().lock();
        let stores = resource_manager.stores_mut();

        for handle in stores.drain_removed::<Mesh>() {
            self.mesh.remove(handle);
        }
        for handle in stores.drain_removed::<Texture>() {
            self.texture.remove(handle);
        }
        for handle in stores.drain_removed::<Material>() {
            self.material.remove(handle);
        }
        for handle in stores.drain_removed::<MaterialInstance>() {
            self.material_instance.remove(handle);
        }
    }

    pub(crate) fn flush(&mut self, gfx: &mut GfxContext) {
        self.mesh.flush(gfx);
        self.texture.flush(gfx);
        self.material.flush(gfx);
        self.material_instance.flush(gfx);
    }

    pub(crate) fn clear(&mut self, gfx: &mut GfxContext) {
        self.mesh.clear(gfx, true);
        self.material_instance.clear(gfx, true);
        self.material.clear(gfx, true);
        self.texture.clear(gfx, true);
        self.pipeline.clear(gfx);
    }
}
