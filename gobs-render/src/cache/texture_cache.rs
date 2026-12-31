use futures::future::try_join_all;
use image::{
    DynamicImage, GenericImage as _, GenericImageView as _, ImageBuffer, imageops::FilterType,
};
use pollster::FutureExt as _;

use gobs_core::{Color, ImageExtent2D, logger};
use gobs_render_hal::{
    Barrier, BarrierAccess, BarrierStage, BarrierSyncScope, GfxContext, ImageLayout, ImageUsage,
};
use gobs_resource::{
    ResourceError,
    load::{self, AssetType},
    loader::ResourceLoader,
};

use crate::{
    cache::ResourceUploader,
    resources::{
        Texture, TextureBackendData, TextureDescriptor, TextureFormat, TexturePath,
        TextureProperties, TextureSourceData,
    },
};

pub struct TextureLoader {
    uploader: ResourceUploader,
}

impl ResourceLoader for TextureLoader {
    type Backend = GfxContext;
    type Resource = Texture;
    type ResourceProperties = TextureProperties;
    type ResourceSourceData = TextureSourceData;
    type ResourceBackendData = TextureBackendData;
    type ResourceDependencies = ();

    fn fetch(&self, descriptor: &TextureDescriptor) -> Result<TextureSourceData, ResourceError> {
        tracing::debug!(target: logger::RESOURCES, "Load texture resource {}", descriptor.name);
        tracing::trace!(target: logger::RESOURCES, "Texture properties: {:?}", descriptor.format);

        let mut format = descriptor.format.clone();
        let data = Self::get_bytes(&descriptor.path, &mut format)?;

        Ok(TextureSourceData {
            name: descriptor.name.clone(),
            data,
            format,
        })
    }

    fn upload(
        &mut self,
        backend: &mut GfxContext,
        source: TextureSourceData,
        _dependencies: (),
    ) -> Result<(TextureBackendData, TextureProperties), ResourceError> {
        let staging = self.uploader.begin(backend, source.data.len())?;

        backend.upload_buffer(staging, &source.data, 0);

        let image_format = source.format.format;
        let image = backend.create_image(
            &source.name,
            image_format,
            ImageUsage::Texture,
            source.format.extent,
        );

        let sampler = backend.create_sampler(source.format.mag_filter, source.format.min_filter);

        let barrier = Barrier::new("Upload texture")
            .image("texture")
            .layouts(ImageLayout::Undefined, ImageLayout::TransferDst)
            .transition(
                BarrierSyncScope {
                    stage: BarrierStage::TopOfPipe,
                    access: BarrierAccess::empty(),
                },
                BarrierSyncScope {
                    stage: BarrierStage::Transfer,
                    access: BarrierAccess::TransferWrite,
                },
            );
        self.uploader
            .cmd()
            .set_image_barrier(backend, &barrier, image);

        self.uploader
            .cmd()
            .copy_buffer_to_image(backend, staging, image, 0);

        self.uploader
            .cmd()
            .transition_image_layout(backend, image, ImageLayout::Shader);

        // TODO: need queue ownership transfer
        /*
        let barrier = Barrier::new("Transition texture")
            .image("texture")
            .layouts(ImageLayout::TransferDst, ImageLayout::Shader)
            .transition(
                BarrierSyncScope {
                    stage: BarrierStage::Transfer,
                    access: BarrierAccess::TransferWrite,
                },
                BarrierSyncScope {
                    stage: BarrierStage::FragmentShader,
                    access: BarrierAccess::ShaderSampledRead,
                },
            );
        self.cmd.set_image_barrier(hal, &barrier, image);
        */

        Ok((
            TextureBackendData { image, sampler },
            TextureProperties {
                format: source.format,
            },
        ))
    }

    fn unload(&mut self, backend: &mut GfxContext, data: TextureBackendData) {
        backend.destroy_image(data.image);
        backend.destroy_sampler(data.sampler);
    }

    fn flush(&mut self, _backend: &mut GfxContext) {
        self.uploader.flush();
    }
}

impl TextureLoader {
    pub(crate) fn new(ctx: &mut GfxContext) -> Self {
        Self {
            uploader: ResourceUploader::new(ctx),
        }
    }

    fn load_file(filename: &str, format: &mut TextureFormat) -> Result<Vec<u8>, ResourceError> {
        tracing::debug!(target: logger::RESOURCES, "Load file: {:?}", &filename);

        let img = load::load_image(filename, AssetType::IMAGE);
        let img = img.block_on()?;
        let data = img.to_rgba8().into_raw();

        format.extent = ImageExtent2D::new(img.width(), img.height());

        Ok(data)
    }

    const CHECKER_SIZE: usize = 8;

    fn load_checker(color1: Color, color2: Color) -> Vec<u8> {
        let mut data = vec![0; 4 * Self::CHECKER_SIZE * Self::CHECKER_SIZE];

        for y in 0..Self::CHECKER_SIZE {
            for x in 0..Self::CHECKER_SIZE {
                let color: [u8; 4] = if (x + y) % 2 == 0 {
                    color1.into()
                } else {
                    color2.into()
                };

                data[4 * y * Self::CHECKER_SIZE + 4 * x] = color[0];
                data[4 * y * Self::CHECKER_SIZE + 4 * x + 1] = color[1];
                data[4 * y * Self::CHECKER_SIZE + 4 * x + 2] = color[2];
                data[4 * y * Self::CHECKER_SIZE + 4 * x + 3] = color[3];
            }
        }

        data
    }

    fn load_color(color: Color) -> Vec<u8> {
        color.into()
    }

    fn load_colors(colors: &[Color]) -> Vec<u8> {
        colors
            .iter()
            .flat_map(|c| Into::<[u8; 4]>::into(*c))
            .collect::<Vec<u8>>()
    }

    fn load_atlas(
        texture_files: &[String],
        cols: usize,
        format: &mut TextureFormat,
    ) -> Result<Vec<u8>, ResourceError> {
        let n = texture_files.len();
        let cols = cols as u32;

        let (mut width, mut height) = (0, 0);

        let images = texture_files
            .iter()
            .map(|file| load::load_image(file, AssetType::IMAGE));

        let images = try_join_all(images).block_on()?;

        for img in &images {
            if img.width() > width {
                width = img.width();
            }
            if img.height() > height {
                height = img.height();
            }
        }

        let mut target = ImageBuffer::new(cols * width, n as u32 / cols * height);

        for (i, img) in images.into_iter().enumerate() {
            let col = i as u32 % cols;
            let row = i as u32 / cols;

            target
                .copy_from(
                    &img.resize_to_fill(width, height, FilterType::Triangle)
                        .into_rgba8(),
                    col * width,
                    row * height,
                )
                .map_err(|e| ResourceError::GenericError(e.to_string()))?;
        }

        let img = &DynamicImage::ImageRgba8(target);
        let data = img.to_rgba8().into_raw();

        format.extent = ImageExtent2D::new(img.dimensions().0, img.dimensions().1);

        Ok(data)
    }

    fn load_default() -> Vec<u8> {
        Self::load_color(Color::WHITE)
    }

    pub fn get_bytes(
        path: &TexturePath,
        format: &mut TextureFormat,
    ) -> Result<Vec<u8>, ResourceError> {
        let bytes = match path {
            TexturePath::Default => Self::load_default(),
            TexturePath::File(filename) => Self::load_file(filename, format)?,
            TexturePath::Bytes(items) => items.clone(),
            TexturePath::Atlas(files, cols) => Self::load_atlas(files, *cols, format)?,
            TexturePath::Color(color) => Self::load_color(*color),
            TexturePath::Colors(colors) => Self::load_colors(colors),
            TexturePath::Checker(color1, color2) => Self::load_checker(*color1, *color2),
        };

        Ok(bytes)
    }
}
