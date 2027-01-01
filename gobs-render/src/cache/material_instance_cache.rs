use gobs_core::logger;
use gobs_render_hal::GfxContext;
use gobs_resource::{ResourceError, loader::ResourceLoader};

use crate::{
    material_system::MaterialSystem,
    resources::{
        MaterialInstance, MaterialInstanceBackendData, MaterialInstanceDependencies,
        MaterialInstanceDescriptor, MaterialInstanceProperties, MaterialInstanceSourceData,
    },
};

#[derive(Default)]
pub(crate) struct MaterialInstanceLoader {}

impl ResourceLoader for MaterialInstanceLoader {
    type Backend = GfxContext;
    type Resource = MaterialInstance;
    type ResourceProperties = MaterialInstanceProperties;
    type ResourceSourceData = MaterialInstanceSourceData;
    type ResourceBackendData = MaterialInstanceBackendData;
    type ResourceDependencies = MaterialInstanceDependencies;

    fn fetch(
        &self,
        descriptor: &MaterialInstanceDescriptor,
    ) -> Result<MaterialInstanceSourceData, ResourceError> {
        Ok(MaterialInstanceSourceData {
            name: descriptor.name.clone(),
            material_data: descriptor.material_data.clone(),
        })
    }

    fn upload(
        &mut self,
        backend: &mut GfxContext,
        source: MaterialInstanceSourceData,
        dependencies: MaterialInstanceDependencies,
    ) -> Result<(MaterialInstanceBackendData, MaterialInstanceProperties), ResourceError> {
        tracing::debug!(
            target: logger::RESOURCES, "Load material instance with layout {:?}",
            dependencies.material.material_data_layout);

        let material_binding = MaterialSystem::create_binding(
            backend,
            &source.name,
            source.material_data,
            &dependencies.textures,
            &dependencies.material,
        );

        Ok((
            MaterialInstanceBackendData { material_binding },
            MaterialInstanceProperties {},
        ))
    }

    fn unload(&mut self, backend: &mut GfxContext, data: MaterialInstanceBackendData) {
        MaterialSystem::destroy_binding(backend, data.material_binding);
    }

    fn flush(&mut self, _backend: &mut GfxContext) {}
}
