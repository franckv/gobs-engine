use std::collections::HashMap;

use egui::{ColorImage, FullOutput, TextureId, epaint::ImageDelta};

use gobs_core::{GobsConfig, ImageExtent2D, ImageFormat, logger};
use gobs_render::{
    GfxContext, Material, MaterialInstance, MaterialInstanceProperties, MaterialsConfig, Texture,
    TextureProperties, TextureUpdate as _,
};
use gobs_resource::{ResourceHandle, ResourceLifetime, ResourceManager};

pub struct TextureManager {
    material: ResourceHandle<Material>,
    font_texture: HashMap<TextureId, ResourceHandle<MaterialInstance>>,
}

impl TextureManager {
    pub fn new(config: GobsConfig, resource_manager: &mut ResourceManager) -> Self {
        MaterialsConfig::load_resources_sync(config, "ui_materials.ron", resource_manager);

        let material = resource_manager.get_by_name("ui").unwrap();

        Self {
            material,
            font_texture: HashMap::new(),
        }
    }

    pub fn has_font_id(&self, id: &TextureId) -> bool {
        self.font_texture.contains_key(id)
    }

    pub fn font_by_id(&self, id: &TextureId) -> Option<ResourceHandle<MaterialInstance>> {
        self.font_texture.get(id).cloned()
    }

    pub fn update(
        &mut self,
        ctx: &mut GfxContext,
        output: &mut FullOutput,
        resource_manager: &mut ResourceManager,
    ) {
        self.update_textures(output, resource_manager);
        self.cleanup_textures(ctx, output, resource_manager);
        output.textures_delta.clear();
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update_textures(
        &mut self,
        output: &mut FullOutput,
        resource_manager: &mut ResourceManager,
    ) {
        for (id, imgs) in &output.textures_delta.set {
            for img in imgs {
                tracing::debug!(target: logger::UI, "New texture {:?}", id);
                if img.pos.is_some() {
                    tracing::debug!(target: logger::UI, "Patching texture");
                    let texture = self.patch_texture(
                        resource_manager,
                        self.font_texture
                            .get(id)
                            .cloned()
                            .expect("Cannot update unallocated texture"),
                        img,
                    );

                    let material_properties =
                        MaterialInstanceProperties::new("font", self.material).textures(&[texture]);

                    let material_instance = resource_manager.add::<MaterialInstance>(
                        material_properties,
                        ResourceLifetime::Static,
                        false,
                    );

                    let prev = std::mem::replace(
                        self.font_texture.get_mut(id).unwrap(),
                        material_instance,
                    );
                    resource_manager.schedule_removal(&prev);
                } else if self.font_texture.contains_key(id) {
                    tracing::warn!(target: logger::UI, "Replacing Font texture {:?}", id);

                    let old_material_handle = self.font_texture.remove(id).unwrap();

                    if let Ok(old_material) = resource_manager.get(&old_material_handle) {
                        let old_textures = old_material.properties.textures.clone();
                        for old_texture in old_textures {
                            resource_manager.schedule_removal(&old_texture);
                        }
                        resource_manager.schedule_removal(&old_material_handle);

                        let texture = self.decode_texture(resource_manager, img);

                        self.font_texture.insert(*id, texture);
                        tracing::trace!(target: logger::UI, "Texture reloaded");
                    };
                } else {
                    tracing::debug!(target: logger::UI, "Allocate new texture");
                    let texture = self.decode_texture(resource_manager, img);
                    self.font_texture.insert(*id, texture);
                    tracing::trace!(target: logger::UI, "Texture loaded");
                }
            }
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn cleanup_textures(
        &mut self,
        ctx: &mut GfxContext,
        output: &mut FullOutput,
        resource_manager: &mut ResourceManager,
    ) {
        for id in &output.textures_delta.free {
            tracing::debug!(target: logger::UI, "Remove texture {:?}", id);

            let material_handle = self.font_texture.remove(id);
            let mut to_remove = Vec::new();

            if let Some(material_handle) = material_handle {
                let material = resource_manager.get_data(ctx, &material_handle);
                if let Ok(material) = material {
                    for texture in &material.properties.textures {
                        to_remove.push(*texture);
                    }
                }
                resource_manager.schedule_removal(&material_handle);
            }

            for texture in to_remove {
                resource_manager.schedule_removal(&texture);
            }
        }
    }

    fn import_texture(
        &self,
        resource_manager: &mut ResourceManager,
        texture_handle: ResourceHandle<Texture>,
    ) -> ResourceHandle<MaterialInstance> {
        let material_properties =
            MaterialInstanceProperties::new("font", self.material).textures(&[texture_handle]);

        resource_manager.add::<MaterialInstance>(
            material_properties,
            ResourceLifetime::Static,
            false,
        )
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn decode_texture(
        &self,
        resource_manager: &mut ResourceManager,
        img: &ImageDelta,
    ) -> ResourceHandle<MaterialInstance> {
        match &img.image {
            egui::ImageData::Color(color) => {
                let texture_handle = self.decode_image(resource_manager, color);

                self.import_texture(resource_manager, texture_handle)
            }
        }
    }

    pub fn decode_image(
        &self,
        resource_manager: &mut ResourceManager,
        color: &ColorImage,
    ) -> ResourceHandle<Texture> {
        let bytes: Vec<u8> = bytemuck::cast_slice(color.pixels()).to_vec();

        let texture_properties = TextureProperties::with_data(
            "Font texture",
            ImageFormat::R8g8b8a8Srgb,
            bytes,
            ImageExtent2D::new(color.width() as u32, color.height() as u32),
        );

        resource_manager.add(texture_properties, ResourceLifetime::Static, false)
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn patch_texture(
        &self,
        resource_manager: &mut ResourceManager,
        material: ResourceHandle<MaterialInstance>,
        img: &ImageDelta,
    ) -> ResourceHandle<Texture> {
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

                let texture = resource_manager
                    .get(&material)
                    .expect("UI material not registered")
                    .properties
                    .textures[0];
                let handle = resource_manager
                    .replace(&texture)
                    .expect("UI texture not registered");
                let texture = resource_manager
                    .get_mut(&handle)
                    .expect("UI texture image not registered");
                tracing::trace!(target: logger::UI,
                    "Patching texture original size: {:?}",
                    texture.properties.format.extent
                );

                texture.patch(
                    pos[0] as u32,
                    pos[1] as u32,
                    color.width() as u32,
                    color.height() as u32,
                    bytes,
                )
            }
        }
    }
}
