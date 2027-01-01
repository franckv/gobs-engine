use std::{cmp::Ordering, sync::Arc};

use gobs_core::logger;
use gobs_graphics::{AttributeData, MaterialConstantData, MaterialDataProp, MaterialDataPropData};
use gobs_render_hal::{
    BindResource, BindingGroupLayout, BindingGroupType, BufferType, DescriptorType, GfxContext,
    Handle, RenderHAL, UniformData as _,
};
use gobs_resource::{ResourceError, ResourceHandle, ResourceManager};

use crate::{
    cache::RenderCache,
    data::{MaterialDataLayout, RenderFlags, SceneDataLayout},
    resources::{MaterialInstance, MaterialProperties, TextureBackendData},
};

#[derive(Clone, Debug)]
pub(crate) enum MaterialDataBinding {
    None,
    Binded(BindResource),
    Bindless(usize),
}

#[derive(Clone, Debug)]
pub(crate) enum TextureBinding {
    None,
    Binded(BindResource),
    Bindless(Vec<usize>),
}

#[derive(Clone, Debug)]
pub(crate) struct MaterialBinding {
    material_data_binding: MaterialDataBinding,
    material_textures: TextureBinding,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct MaterialRenderData {
    pub(crate) material_render_flags: RenderFlags,
    pub(crate) pipeline: Option<Handle>,
    pub(crate) material_data: Option<BindResource>,
    pub(crate) material_textures: Option<BindResource>,
    pub(crate) material_offset: Option<u32>,
    pub(crate) scene_layout: Option<SceneDataLayout>,
    pub(crate) texture_indexing: bool,
    pub(crate) material_indexing: bool,
}

impl Ord for MaterialRenderData {
    fn cmp(&self, other: &Self) -> Ordering {
        self.pipeline
            .cmp(&other.pipeline)
            .then(
                self.material_data
                    .as_ref()
                    .map(|bind| bind.id)
                    .cmp(&other.material_data.as_ref().map(|bind| bind.id)),
            )
            .then(
                self.material_textures
                    .as_ref()
                    .map(|bind| bind.id)
                    .cmp(&other.material_textures.as_ref().map(|bind| bind.id)),
            )
    }
}

impl PartialEq for MaterialRenderData {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl PartialOrd for MaterialRenderData {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for MaterialRenderData {}

pub(crate) struct MaterialSystem;

impl MaterialSystem {
    pub(crate) fn get_material_data(
        hal: &mut GfxContext,
        cache: &mut RenderCache,
        resource_manager: &ResourceManager,
        material_instance_handle: ResourceHandle<MaterialInstance>,
    ) -> Result<MaterialRenderData, ResourceError> {
        let material_instance = resource_manager
            .get(material_instance_handle)
            .ok_or(ResourceError::ResourceNotFound)?;

        let (material_instance_data, _) = cache
            .get_material_instance(hal, resource_manager.stores(), material_instance_handle)
            .loaded()?;

        let (material, material_properties) = cache
            .get_material(hal, resource_manager.stores(), material_instance.material)
            .loaded()?;

        let material_render_flags = if material_properties.blending_enabled {
            RenderFlags::TRANSPARENT
        } else {
            RenderFlags::OPAQUE
        };

        let material_binding = material_instance_data.material_binding;

        let texture_indexing = material_properties.texture_data_layout.texture_indexing;
        let material_indexing = material_properties.material_data_layout.material_indexing;

        let (material_data, material_offset) = match material_binding.material_data_binding {
            MaterialDataBinding::None => (None, None),
            MaterialDataBinding::Binded(material_data) => (Some(material_data), None),
            MaterialDataBinding::Bindless(index) => {
                let offset = hal
                    .get_material_offset(index)
                    .expect("Material offset is None");

                (None, Some(offset))
            }
        };

        let material_textures = match material_binding.material_textures {
            TextureBinding::None => None,
            TextureBinding::Binded(bind_resource) => Some(bind_resource),
            TextureBinding::Bindless(_) => None,
        };

        Ok(MaterialRenderData {
            material_render_flags,
            pipeline: Some(material.pipeline),
            material_data,
            material_textures,
            material_offset,
            scene_layout: Some(material_properties.scene_data_layout),
            texture_indexing,
            material_indexing,
        })
    }

    fn get_material_textures_binding(
        textures: &[TextureBackendData],
        texture_data_layout: Arc<BindingGroupLayout>,
    ) -> BindResource {
        let mut texture_idx = 0;
        let mut sampler_idx = 0;

        let mut resource = BindResource::new(texture_data_layout.clone());

        for (ty, _, count) in &texture_data_layout.bindings {
            resource = resource.next();
            match ty {
                DescriptorType::SampledImage => {
                    let to_write = (textures.len() - texture_idx).min(*count as usize);

                    for i in 0..to_write {
                        resource = resource.binding(textures[texture_idx + i].image, i)
                    }
                    texture_idx += to_write;
                }
                DescriptorType::Sampler => {
                    let to_write = (textures.len() - sampler_idx).min(*count as usize);

                    for i in 0..to_write {
                        resource = resource.binding(textures[sampler_idx + i].sampler, i)
                    }
                    sampler_idx += to_write;
                }
                _ => unimplemented!(),
            }
        }

        resource
    }

    pub(crate) fn create_binding(
        hal: &mut dyn RenderHAL,
        name: &str,
        mut material_data: Option<MaterialConstantData>,
        textures: &[TextureBackendData],
        material_properties: &MaterialProperties,
    ) -> MaterialBinding {
        let texture_layout = &material_properties.texture_data_layout;
        let material_layout = &material_properties.material_data_layout;

        assert_eq!(
            textures.len(),
            texture_layout.layout().len(),
            "Material instance {name} textures count does not match material layout"
        );

        let material_textures = if textures.is_empty() {
            TextureBinding::None
        } else if texture_layout.texture_indexing {
            // bindless textures, update texture index with image data
            let mut indices = Vec::new();
            for (&texture_prop, texture) in texture_layout.layout().iter().zip(textures) {
                let index = hal.allocate_texture_index();
                tracing::debug!(target: logger::RESOURCES, "Alloc texture index {} for {:?}", index, texture_prop);

                indices.push(index);
                hal.update_texture_index(index, texture.image);

                let prop = MaterialDataPropData::texture_index(texture_prop, index as u32);
                material_data.get_or_insert_default().add_prop(prop);
            }
            TextureBinding::Bindless(indices)
        } else {
            let texture_data_layout =
                Self::binding_group(material_properties, BindingGroupType::MaterialTextures)
                    .expect("Material with textures but no layout");

            let binding = Self::get_material_textures_binding(textures, texture_data_layout);

            TextureBinding::Binded(binding)
        };

        assert!(
            material_data.is_some() || material_layout.is_empty(),
            "Material instance {} does not contain material data",
            name
        );

        // update material data buffer
        let material_data_binding = if material_layout.material_indexing {
            material_data
                .as_ref()
                .map(|material_data| {
                    Self::upload_material_data(hal, material_layout, material_data)
                })
                .map_or(MaterialDataBinding::None, MaterialDataBinding::Bindless)
        } else {
            Self::binding_group(material_properties, BindingGroupType::MaterialData)
                .zip(material_data.as_ref())
                .map_or(MaterialDataBinding::None, |(layout, data)| {
                    let material_buffer =
                        Self::create_material_buffer(hal, name, material_layout, data);

                    MaterialDataBinding::Binded(BindResource::with_resources(
                        layout,
                        vec![material_buffer],
                    ))
                })
        };

        MaterialBinding {
            material_data_binding,
            material_textures,
        }
    }

    fn binding_group(
        props: &MaterialProperties,
        ty: BindingGroupType,
    ) -> Option<Arc<BindingGroupLayout>> {
        props
            .binding_groups
            .iter()
            .find(|group| group.binding_group_type == ty)
            .cloned()
    }

    fn collect_material_data(
        material_data_layout: &MaterialDataLayout,
        material_data: &MaterialConstantData,
    ) -> Vec<u8> {
        let mut data = Vec::new();

        material_data_layout.copy_data(&mut data, |prop| match prop {
            MaterialDataProp::DiffuseColor => AttributeData::Vec4F(material_data.diffuse_color),
            MaterialDataProp::EmissionColor => AttributeData::Vec4F(material_data.emission_color),
            MaterialDataProp::SpecularColor => AttributeData::Vec4F(material_data.specular_color),
            MaterialDataProp::SpecularPower => AttributeData::F32(material_data.specular_power),
            MaterialDataProp::DiffuseIndex => AttributeData::U32(material_data.diffuse_index),
            MaterialDataProp::NormalIndex => AttributeData::U32(material_data.normal_index),
            MaterialDataProp::EmissionIndex => AttributeData::U32(material_data.emission_index),
            MaterialDataProp::SpecularIndex => AttributeData::U32(material_data.specular_index),
        });

        tracing::debug!(target: logger::RESOURCES, "Create material data buffer {:?}", &data);

        data
    }

    fn upload_material_data(
        hal: &mut dyn RenderHAL,
        material_data_layout: &MaterialDataLayout,
        material_data: &MaterialConstantData,
    ) -> usize {
        let data = Self::collect_material_data(material_data_layout, material_data);

        let index = hal.allocate_material_index();

        hal.update_material_data(index, &data);

        index
    }

    fn create_material_buffer(
        hal: &mut dyn RenderHAL,
        name: &str,
        material_data_layout: &MaterialDataLayout,
        material_data: &MaterialConstantData,
    ) -> Handle {
        let data = Self::collect_material_data(material_data_layout, material_data);

        let buffer = hal.create_buffer(name, data.len(), BufferType::Uniform);
        hal.upload_buffer(buffer, &data, 0);

        buffer
    }

    pub(crate) fn destroy_binding(hal: &mut dyn RenderHAL, material_binding: MaterialBinding) {
        match &material_binding.material_data_binding {
            MaterialDataBinding::Binded(resource) => {
                let handle = resource.slot(0);
                if let Some(buffer) = handle {
                    hal.destroy_buffer(buffer);
                }
            }
            MaterialDataBinding::Bindless(index) => {
                hal.release_material_index(*index);
            }
            MaterialDataBinding::None => (),
        }

        if let TextureBinding::Bindless(indices) = material_binding.material_textures {
            for index in indices {
                hal.release_texture_index(index);
            }
        }
    }
}
