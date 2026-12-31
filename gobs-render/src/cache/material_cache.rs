use gobs_render_hal::GfxContext;
use gobs_resource::{ResourceError, loader::ResourceLoader};

use crate::{
    cache::pipeline_cache::PipelineLoader,
    resources::{
        Material, MaterialBackendData, MaterialDescriptor, MaterialProperties, MaterialSourceData,
    },
};

#[derive(Default)]
pub(crate) struct MaterialLoader {}

impl ResourceLoader for MaterialLoader {
    type Backend = GfxContext;
    type Resource = Material;
    type ResourceProperties = MaterialProperties;
    type ResourceSourceData = MaterialSourceData;
    type ResourceBackendData = MaterialBackendData;
    type ResourceDependencies = ();

    fn fetch(&self, descriptor: &MaterialDescriptor) -> Result<MaterialSourceData, ResourceError> {
        Ok(MaterialSourceData {
            pipeline: descriptor.pipeline.clone(),
            blending_enabled: descriptor.blending_enabled,
            texture_data_layout: descriptor.texture_data_layout.clone(),
            material_data_layout: descriptor.material_data_layout.clone(),
        })
    }

    fn upload(
        &mut self,
        backend: &mut GfxContext,
        source: MaterialSourceData,
        _dependencies: (),
    ) -> Result<(MaterialBackendData, MaterialProperties), ResourceError> {
        let pipeline = PipelineLoader::load_graphics(backend, &source.pipeline)?;

        Ok((
            MaterialBackendData { pipeline },
            MaterialProperties {
                blending_enabled: source.blending_enabled,
                texture_data_layout: source.texture_data_layout,
                material_data_layout: source.material_data_layout,
                binding_groups: source.pipeline.binding_groups,
                scene_data_layout: source.pipeline.scene_data_layout,
            },
        ))
    }

    fn unload(&mut self, backend: &mut GfxContext, data: MaterialBackendData) {
        backend.destroy_pipeline(data.pipeline);
    }

    fn flush(&mut self, _backend: &mut GfxContext) {}
}
