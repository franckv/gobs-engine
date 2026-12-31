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
        let material_properties = dependencies.material;

        tracing::debug!(
            target: logger::RESOURCES, "Load material instance with layout {:?}",
            material_properties.material_data_layout);

        let mut material_data = source.material_data;

        let material_binding = MaterialSystem::get_material_binding(
            backend,
            &source.name,
            &mut material_data,
            &material_properties,
        );

        Ok((
            MaterialInstanceBackendData {
                material_binding,
                material_data,
            },
            MaterialInstanceProperties {},
        ))
    }

    fn unload(&mut self, backend: &mut GfxContext, data: MaterialInstanceBackendData) {
        MaterialSystem::destroy_material_binding(
            backend,
            data.material_binding,
            data.material_data,
        );
    }

    fn flush(&mut self, _backend: &mut GfxContext) {}
}
