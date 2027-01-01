use std::hash::{DefaultHasher, Hash as _, Hasher};

use gobs_graphics::{MaterialConstantData, MaterialDataPropData};
use gobs_resource::{
    ResourceHandle,
    store::{ResourceDescriptor, ResourceStores, ResourceType},
};

use crate::{
    material_system::MaterialBinding,
    resources::{Material, MaterialProperties, Texture, TextureBackendData},
};

#[derive(Clone, Copy, Debug)]
pub struct MaterialInstance;

impl ResourceType for MaterialInstance {
    type ResourceDescriptor = MaterialInstanceDescriptor;
}

#[derive(Clone, Debug)]
pub struct MaterialInstanceDescriptor {
    pub name: String,
    pub material_data: Option<MaterialConstantData>,
    pub material: ResourceHandle<Material>,
    pub textures: Vec<ResourceHandle<Texture>>,
}

impl ResourceDescriptor for MaterialInstanceDescriptor {
    fn name(&self) -> &str {
        &self.name
    }

    fn dependencies_version(&self, stores: &ResourceStores) -> Option<u64> {
        let mut hasher = DefaultHasher::new();

        stores.get(self.material)?.1.hash(&mut hasher);
        for &texture in &self.textures {
            stores.get(texture)?.1.hash(&mut hasher);
        }

        Some(hasher.finish())
    }
}

impl MaterialInstanceDescriptor {
    pub fn new(name: &str, material: ResourceHandle<Material>) -> Self {
        Self {
            name: name.to_string(),
            material_data: None,
            material,
            textures: Vec::new(),
        }
    }

    pub fn textures(mut self, textures: &[ResourceHandle<Texture>]) -> Self {
        self.textures.extend_from_slice(textures);

        self
    }

    pub fn add_prop(&mut self, prop: MaterialDataPropData) {
        self.material_data.get_or_insert_default().add_prop(prop);
    }

    pub fn prop(mut self, prop: MaterialDataPropData) -> Self {
        self.add_prop(prop);

        self
    }
}

pub(crate) struct MaterialInstanceSourceData {
    pub(crate) name: String,
    pub(crate) material_data: Option<MaterialConstantData>,
}

pub(crate) struct MaterialInstanceDependencies {
    pub(crate) material: MaterialProperties,
    pub(crate) textures: Vec<TextureBackendData>,
}

#[derive(Clone, Debug)]
pub(crate) struct MaterialInstanceProperties {}

#[derive(Clone, Debug)]
pub(crate) struct MaterialInstanceBackendData {
    pub(crate) material_binding: MaterialBinding,
}
