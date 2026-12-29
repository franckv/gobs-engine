use gobs_core::{Color, ImageExtent2D, ImageFormat};
use gobs_resource::{ResourceError, ResourceHandle, ResourceLifetime, resource_manager};

use crate::resources::{Texture, TextureDescriptor, TextureType};

pub struct RenderTextureBuilder<'a> {
    name: &'a str,
    lifetime: ResourceLifetime,
    properties: Option<TextureDescriptor>,
}

impl<'a> RenderTextureBuilder<'a> {
    pub fn new(name: &'a str) -> Self {
        Self {
            name,
            lifetime: ResourceLifetime::Static,
            properties: None,
        }
    }

    pub fn transient(mut self, transient: bool) -> Self {
        if transient {
            self.lifetime = ResourceLifetime::Transient;
        } else {
            self.lifetime = ResourceLifetime::Static;
        }

        self
    }

    pub fn diffuse(mut self, filename: &str, format: ImageFormat) -> Self {
        let properties = TextureDescriptor::with_file(self.name, format, filename);

        self.properties = Some(properties);

        self
    }

    pub fn normal(mut self, filename: &str, format: ImageFormat) -> Self {
        let properties =
            TextureDescriptor::with_file(self.name, format, filename).with_ty(TextureType::Normal);

        self.properties = Some(properties);

        self
    }

    pub fn diffuse_atlas(mut self, filename: &[&str], format: ImageFormat, cols: usize) -> Self {
        let properties = TextureDescriptor::with_atlas(self.name, format, filename, cols);

        self.properties = Some(properties);

        self
    }

    pub fn normal_atlas(mut self, filename: &[&str], format: ImageFormat, cols: usize) -> Self {
        let mut properties = TextureDescriptor::with_atlas(self.name, format, filename, cols);
        properties.format.ty = TextureType::Normal;

        self.properties = Some(properties);

        self
    }

    pub fn diffuse_colors(
        mut self,
        format: ImageFormat,
        colors: &[Color],
        extent: ImageExtent2D,
    ) -> Self {
        let properties = TextureDescriptor::with_colors(self.name, format, colors, extent);

        self.properties = Some(properties);

        self
    }

    pub fn build(self) -> Result<ResourceHandle<Texture>, ResourceError> {
        Ok(resource_manager().lock().stores_mut().add(
            self.properties.ok_or(ResourceError::InvalidData)?,
            self.name,
            ResourceLifetime::Static,
            false,
        ))
    }
}
