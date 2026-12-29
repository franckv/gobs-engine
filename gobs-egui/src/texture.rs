use std::collections::HashMap;

use egui::{ColorImage, TextureId, TexturesDelta, epaint::ImageDelta};

use gobs_core::{ImageExtent2D, ImageFormat, logger};
use gobs_render::{
    Material, MaterialInstance, MaterialInstanceProperties, MaterialsConfig, Texture,
    TextureDescriptor,
};
use gobs_resource::{ResourceError, ResourceHandle, ResourceLifetime, resource_manager};

pub(crate) struct TextureManager {
    material: ResourceHandle<Material>,
    font_texture: HashMap<TextureId, ResourceHandle<MaterialInstance>>,
}

impl TextureManager {
    pub(crate) fn new() -> Result<Self, ResourceError> {
        MaterialsConfig::load_resources_sync("ui_materials.ron")?;

        let material = resource_manager()
            .lock()
            .get_by_name("ui")
            .ok_or(ResourceError::ResourceNotFound)?;

        Ok(Self {
            material,
            font_texture: HashMap::new(),
        })
    }

    pub(crate) fn has_font_id(&self, id: &TextureId) -> bool {
        self.font_texture.contains_key(id)
    }

    pub(crate) fn font_by_id(&self, id: &TextureId) -> Option<ResourceHandle<MaterialInstance>> {
        self.font_texture.get(id).cloned()
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub(crate) fn update(&mut self, mut textures_delta: TexturesDelta) {
        for (id, imgs) in textures_delta.set.drain() {
            for img in imgs {
                tracing::debug!(target: logger::UI, "Updating font {:?}", id);
                if img.pos.is_some() {
                    self.patch_font(id, &img);
                } else if self.font_texture.contains_key(&id) {
                    self.replace_font(id, &img);
                } else {
                    self.add_font(id, &img);
                }
            }
        }

        for id in textures_delta.free.drain() {
            self.remove_font(id);
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn add_font(&mut self, id: TextureId, img: &ImageDelta) {
        tracing::debug!(target: logger::UI, "Allocate new texture");

        let texture = match &img.image {
            egui::ImageData::Color(color) => {
                let texture_handle = self.decode_image(color);
                let material_properties = MaterialInstanceProperties::new("font", self.material)
                    .textures(&[texture_handle]);

                resource_manager().lock().add::<MaterialInstance>(
                    material_properties,
                    ResourceLifetime::Static,
                    false,
                )
            }
        };

        self.font_texture.insert(id, texture);

        tracing::trace!(target: logger::UI, "Texture loaded");
    }

    fn remove_font(&mut self, id: TextureId) {
        tracing::debug!(target: logger::UI, "Remove texture {:?}", id);

        let mut resource_manager = resource_manager().lock();

        if let Some(handle) = self.font_texture.remove(&id)
            && let Ok(material) = resource_manager.get(&handle)
        {
            let textures = material.properties.textures.clone();
            for texture in textures {
                resource_manager.stores_mut().remove(texture);
            }
            resource_manager.schedule_removal(&handle);
        }
    }

    fn replace_font(&mut self, id: TextureId, img: &ImageDelta) {
        tracing::warn!(target: logger::UI, "Replacing Font texture {:?}", id);

        self.remove_font(id);
        self.add_font(id, img);
    }

    fn patch_font(&mut self, id: TextureId, img: &ImageDelta) {
        tracing::debug!(target: logger::UI, "Patching texture");
        self.patch_texture(
            self.font_texture
                .get(&id)
                .cloned()
                .expect("Cannot update unallocated texture"),
            img,
        );
    }

    fn decode_image(&self, color: &ColorImage) -> ResourceHandle<Texture> {
        let bytes: Vec<u8> = bytemuck::cast_slice(color.pixels()).to_vec();
        let name = "Font texture";

        let texture_properties = TextureDescriptor::with_data(
            name,
            ImageFormat::R8g8b8a8Srgb,
            bytes,
            ImageExtent2D::new(color.width() as u32, color.height() as u32),
        );

        resource_manager().lock().stores_mut().add(
            texture_properties,
            name,
            ResourceLifetime::Static,
            false,
        )
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn patch_texture(&self, material: ResourceHandle<MaterialInstance>, img: &ImageDelta) {
        match &img.image {
            egui::ImageData::Color(color) => {
                let bytes: &[u8] = bytemuck::cast_slice(color.pixels());

                let pos = img.pos.expect("Can only patch texture with start position");

                tracing::trace!(target: logger::UI,
                    "Patching texture origin: {}/{}, size: {}/{} len={}",
                    color.width(),
                    color.height(),
                    pos[0],
                    pos[1],
                    bytes.len()
                );

                let mut resource_manager = resource_manager().lock();

                let texture = resource_manager
                    .get(&material)
                    .expect("UI material not registered")
                    .properties
                    .textures[0];

                resource_manager.stores_mut().modify(texture, |desc| {
                    tracing::trace!(target: logger::UI,
                        "Patching texture original size: {:?}",
                        desc.format.extent
                    );

                    desc.patch(
                        pos[0] as u32,
                        pos[1] as u32,
                        color.width() as u32,
                        color.height() as u32,
                        bytes,
                    )
                });
            }
        }
    }
}
