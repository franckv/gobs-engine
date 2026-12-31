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
    data::{MaterialDataLayout, RenderFlags, SceneDataLayout, TextureDataLayout},
    resources::{MaterialInstance, MaterialProperties, Texture, TextureBackendData},
};

#[derive(Clone, Debug)]
pub(crate) enum MaterialDataBinding {
    None,
    Binded(BindResource),
    Bindless(usize),
}

#[derive(Debug, Clone)]
pub(crate) struct MaterialBinding {
    material_data_binding: MaterialDataBinding,
    texture_data_layout: TextureDataLayout,
    texture_binding_group_layout: Option<Arc<BindingGroupLayout>>,
    scene_layout: SceneDataLayout,
}

#[derive(Clone, Debug, Default)]
pub struct MaterialRenderData {
    pub material_render_flags: RenderFlags,
    pub pipeline: Option<Handle>,
    pub material_data: Option<BindResource>,
    pub material_textures: Option<BindResource>,
    pub material_offset: Option<u32>,
    pub scene_layout: Option<SceneDataLayout>,
    pub texture_indexing: bool,
    pub material_indexing: bool,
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
        resource_manager: &mut ResourceManager,
        material_instance_handle: ResourceHandle<MaterialInstance>,
    ) -> Result<MaterialRenderData, ResourceError> {
        let mut material_render_flags = RenderFlags::default();

        let pipeline = Self::get_pipeline(
            hal,
            cache,
            resource_manager,
            material_instance_handle,
            &mut material_render_flags,
        )?;

        let (material_instance_data, _) = cache
            .get_material_instance(hal, resource_manager.stores(), material_instance_handle)
            .loaded()?;

        let descriptor = resource_manager
            .get(material_instance_handle)
            .ok_or(ResourceError::ResourceNotFound)?;

        let material_binding = material_instance_data.material_binding.clone();
        let material_constant_data = material_instance_data.material_data.clone();

        let textures_data =
            Self::resolve_textures(hal, cache, resource_manager, &descriptor.textures)?;

        let texture_indexing = material_binding.texture_data_layout.texture_indexing;

        if texture_indexing && let Some(material_constant_data) = material_constant_data {
            for (&prop, texture) in material_binding
                .texture_data_layout
                .layout()
                .iter()
                .zip(&textures_data)
            {
                let index = material_constant_data.texture_index(prop);

                hal.update_texture_index(index as usize, texture.image);
                tracing::debug!(target: logger::RENDER, "Update texture {:?} with index {}", texture.image, index);
            }
        }

        let material_textures = if textures_data.is_empty() || texture_indexing {
            None
        } else {
            Some(Self::get_material_textures_binding(
                &textures_data,
                material_binding
                    .texture_binding_group_layout
                    .expect("Material with textures but no layout"),
            ))
        };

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

        Ok(MaterialRenderData {
            material_render_flags,
            pipeline: Some(pipeline),
            material_data,
            material_textures,
            material_offset,
            scene_layout: Some(material_binding.scene_layout),
            texture_indexing,
            material_indexing: material_offset.is_some(),
        })
    }

    fn resolve_textures(
        hal: &mut GfxContext,
        cache: &mut RenderCache,
        resource_manager: &ResourceManager,
        textures: &[ResourceHandle<Texture>],
    ) -> Result<Vec<TextureBackendData>, ResourceError> {
        let states = textures
            .iter()
            .map(|&handle| cache.get_texture(hal, resource_manager.stores(), handle))
            .collect::<Vec<_>>();

        states
            .into_iter()
            .map(|state| state.loaded().map(|(data, _)| data))
            .collect()
    }

    fn get_pipeline(
        hal: &mut GfxContext,
        cache: &mut RenderCache,
        resource_manager: &mut ResourceManager,
        material_instance_handle: ResourceHandle<MaterialInstance>,
        render_flags: &mut RenderFlags,
    ) -> Result<Handle, ResourceError> {
        let material_instance = resource_manager
            .get(material_instance_handle)
            .ok_or(ResourceError::InvalidData)?;

        let material_handle = material_instance.material;
        let material = resource_manager
            .get(material_handle)
            .ok_or(ResourceError::InvalidData)?;

        let (material_data, material_properties) = cache
            .get_material(hal, resource_manager.stores(), material_handle)
            .loaded()?;

        if material_properties.blending_enabled {
            *render_flags |= RenderFlags::TRANSPARENT;
        } else {
            *render_flags |= RenderFlags::OPAQUE;
        }

        tracing::trace!(target: logger::RENDER, "Using pipeline {:?}", material.pipeline);
        Ok(material_data.pipeline)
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

    pub(crate) fn get_material_binding(
        hal: &mut dyn RenderHAL,
        name: &str,
        material_data: &mut Option<MaterialConstantData>,
        material_properties: &MaterialProperties,
    ) -> MaterialBinding {
        let texture_layout = &material_properties.texture_data_layout;
        let material_layout = &material_properties.material_data_layout;

        if texture_layout.texture_indexing {
            for &texture_prop in texture_layout.layout() {
                let index = hal.allocate_texture_index() as u32;

                tracing::debug!(target: logger::RESOURCES, "Alloc texture index {} for {:?}", index, texture_prop);

                let prop = MaterialDataPropData::texture_index(texture_prop, index);

                material_data.get_or_insert_default().add_prop(prop);
            }
        }

        debug_assert!(
            material_data.is_some() || material_layout.is_empty(),
            "Material instance {} does not contain material data",
            name
        );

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

        let texture_binding_group_layout =
            Self::binding_group(material_properties, BindingGroupType::MaterialTextures);

        let scene_layout = material_properties.scene_data_layout.clone();

        MaterialBinding {
            material_data_binding,
            texture_data_layout: material_properties.texture_data_layout.clone(),
            texture_binding_group_layout,
            scene_layout,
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

    pub(crate) fn destroy_material_binding(
        hal: &mut dyn RenderHAL,
        material_binding: MaterialBinding,
        material_data: Option<MaterialConstantData>,
    ) {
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

        if material_binding.texture_data_layout.texture_indexing
            && let Some(data) = material_data
        {
            for &prop in material_binding.texture_data_layout.layout() {
                let index = data.texture_index(prop);

                hal.release_texture_index(index as usize);
            }
        }
    }
}
