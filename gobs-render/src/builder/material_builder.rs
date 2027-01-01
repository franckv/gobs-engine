use gobs_graphics::MaterialDataPropData;
use gobs_resource::{ResourceError, ResourceHandle, ResourceLifetime, resource_manager};

use crate::resources::{Material, MaterialInstance, MaterialInstanceDescriptor, Texture};

pub struct RenderMaterialBuilder<'a> {
    name: &'a str,
    material: Option<ResourceHandle<Material>>,
    textures: Vec<ResourceHandle<Texture>>,
    material_data: Vec<MaterialDataPropData>,
    lifetime: ResourceLifetime,
}

impl<'a> RenderMaterialBuilder<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            material: None,
            textures: Vec::new(),
            material_data: Vec::new(),
            lifetime: ResourceLifetime::Static,
        }
    }

    pub fn from_base(mut self, name: &str) -> Self {
        self.material = resource_manager().lock().get_by_name(name);

        if self.material.is_none() {
            tracing::warn!("Material not found: {}", name);
        }

        self
    }

    pub fn with_prop(mut self, prop: MaterialDataPropData) -> Self {
        self.material_data.push(prop);

        self
    }

    pub fn with_textures(mut self, textures: &[ResourceHandle<Texture>]) -> Self {
        self.textures.extend_from_slice(textures);

        self
    }

    pub fn transient(mut self, transient: bool) -> Self {
        if transient {
            self.lifetime = ResourceLifetime::Transient;
        } else {
            self.lifetime = ResourceLifetime::Static;
        }

        self
    }

    pub fn build(self) -> Result<ResourceHandle<MaterialInstance>, ResourceError> {
        let material = self.material.ok_or(ResourceError::InvalidData)?;

        let mut resource_manager = resource_manager().lock();

        let material_descriptor = resource_manager
            .get(material)
            .ok_or(ResourceError::ResourceNotFound)?;

        if self.textures.len() != material_descriptor.texture_data_layout.layout().len() {
            return Err(ResourceError::InvalidData);
        }

        let mut material_instance_properties = MaterialInstanceDescriptor::new(self.name, material);

        if !self.textures.is_empty() {
            material_instance_properties = material_instance_properties.textures(&self.textures);
        }

        if !self.material_data.is_empty() {
            for prop in self.material_data {
                material_instance_properties = material_instance_properties.prop(prop)
            }
        }

        Ok(resource_manager.add(material_instance_properties, self.lifetime, false))
    }
}
