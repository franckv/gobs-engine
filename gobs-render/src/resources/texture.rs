use gobs_core::{Color, ImageExtent2D, ImageFormat, SamplerFilter, logger};
use gobs_render_hal::Handle;
use gobs_resource::store::{ResourceDescriptor, ResourceType};

#[derive(Clone, Copy, Debug)]
pub struct Texture;

#[derive(Clone, Debug)]
pub enum TexturePath {
    Default,
    File(String),
    Atlas(Vec<String>, usize),
    Bytes(Vec<u8>),
    Color(Color),
    Colors(Vec<Color>),
    Checker(Color, Color),
}

#[derive(Clone, Debug)]
pub struct TextureFormat {
    pub ty: TextureType,
    pub format: ImageFormat,
    pub extent: ImageExtent2D,
    pub mag_filter: SamplerFilter,
    pub min_filter: SamplerFilter,
}

impl TextureFormat {
    fn new(ty: TextureType, format: ImageFormat, extent: ImageExtent2D) -> Self {
        Self {
            ty,
            format,
            extent,
            mag_filter: SamplerFilter::FilterLinear,
            min_filter: SamplerFilter::FilterLinear,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TextureType {
    Diffuse,
    Normal,
    Emission,
    Specular,
    // TODO: Opacity, Glossiness, ...
}

impl ResourceType for Texture {
    type ResourceDescriptor = TextureDescriptor;
}

#[derive(Clone, Debug)]
pub struct TextureDescriptor {
    pub name: String,
    pub path: TexturePath,
    pub format: TextureFormat,
}

impl ResourceDescriptor for TextureDescriptor {
    fn name(&self) -> &str {
        &self.name
    }
}

impl TextureDescriptor {
    pub fn new(
        name: &str,
        ty: TextureType,
        path: TexturePath,
        format: ImageFormat,
        extent: ImageExtent2D,
    ) -> Self {
        Self {
            name: name.to_string(),
            path,
            format: TextureFormat::new(ty, format, extent),
        }
    }

    pub fn with_ty(mut self, ty: TextureType) -> Self {
        self.format.ty = ty;

        self
    }

    pub fn with_filters(mut self, mag: SamplerFilter, min: SamplerFilter) -> Self {
        self.format.mag_filter = mag;
        self.format.min_filter = min;

        self
    }

    pub fn with_data(
        name: &str,
        format: ImageFormat,
        data: Vec<u8>,
        extent: ImageExtent2D,
    ) -> Self {
        Self::new(
            name,
            TextureType::Diffuse,
            TexturePath::Bytes(data),
            format,
            extent,
        )
    }

    pub fn with_file(name: &str, format: ImageFormat, filename: &str) -> Self {
        Self::new(
            name,
            TextureType::Diffuse,
            TexturePath::File(filename.to_string()),
            format,
            ImageExtent2D::new(0, 0),
        )
    }

    pub fn with_atlas(name: &str, format: ImageFormat, filenames: &[&str], cols: usize) -> Self {
        Self::new(
            name,
            TextureType::Diffuse,
            TexturePath::Atlas(filenames.iter().map(|&f| f.to_string()).collect(), cols),
            format,
            ImageExtent2D::new(1, 1),
        )
    }

    pub fn with_color(name: &str, format: ImageFormat, color: Color) -> Self {
        Self::new(
            name,
            TextureType::Diffuse,
            TexturePath::Color(color),
            format,
            ImageExtent2D::new(1, 1),
        )
    }

    pub fn with_colors(
        name: &str,
        format: ImageFormat,
        colors: &[Color],
        extent: ImageExtent2D,
    ) -> Self {
        Self::new(
            name,
            TextureType::Diffuse,
            TexturePath::Colors(colors.to_vec()),
            format,
            extent,
        )
    }

    pub fn patch(&mut self, start_x: u32, start_y: u32, width: u32, height: u32, data: &[u8]) {
        if let TexturePath::Bytes(old_data) = &self.path {
            let extent = self.format.extent;

            let mut new_data = old_data.clone();

            for x in 0..width {
                for y in 0..height {
                    let local_idx = (x + y * width) as usize;
                    let global_idx = ((start_x + x) + (start_y + y) * extent.width) as usize;

                    new_data[4 * global_idx] = data[4 * local_idx];
                    new_data[4 * global_idx + 1] = data[4 * local_idx + 1];
                    new_data[4 * global_idx + 2] = data[4 * local_idx + 2];
                    new_data[4 * global_idx + 3] = data[4 * local_idx + 3];
                }
            }

            self.path = TexturePath::Bytes(new_data);
        } else {
            tracing::error!(target: logger::RESOURCES, "Cannot patch resource: self.source");
        }
    }
}

impl Default for TextureDescriptor {
    fn default() -> Self {
        Self {
            name: "Default texture".to_string(),
            path: TexturePath::Default,
            format: TextureFormat::new(
                TextureType::Diffuse,
                ImageFormat::R8g8b8a8Srgb,
                ImageExtent2D::new(1, 1),
            ),
        }
    }
}

pub struct TextureSourceData {
    pub(crate) name: String,
    pub(crate) data: Vec<u8>,
    pub(crate) format: TextureFormat,
}

#[expect(dead_code)]
#[derive(Clone, Debug)]
pub struct TextureProperties {
    pub(crate) format: TextureFormat,
}

#[derive(Clone, Debug)]
pub struct TextureBackendData {
    pub image: Handle,
    pub sampler: Handle,
}
