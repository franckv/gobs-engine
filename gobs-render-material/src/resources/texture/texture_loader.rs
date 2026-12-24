use futures::future::try_join_all;
use image::{DynamicImage, GenericImage, GenericImageView, ImageBuffer, imageops::FilterType};
use pollster::FutureExt;

use gobs_core::{Color, ImageExtent2D, logger};
use gobs_graphics::{TextureFormat, TexturePath};
use gobs_render_hal::{
    Barrier, BarrierAccess, BarrierStage, BarrierSyncScope, BufferPool, BufferType, CommandBuffer,
    CommandQueueType, GfxContext, ImageLayout, ImageUsage, RenderHAL,
};
use gobs_resource::{
    ResourceRegistry,
    load::{self, AssetType},
    {ResourceError, ResourceHandle, ResourceLoader, ResourceProperties},
};

use crate::resources::{Texture, TextureData, TextureProperties};

pub struct TextureLoader {
    cmd: Box<dyn CommandBuffer>,
    buffer_pool: BufferPool,
    recording: bool,
}

impl TextureLoader {
    pub fn new(ctx: &mut GfxContext) -> Self {
        Self {
            cmd: ctx.create_command_buffer("Mesh loader", CommandQueueType::Transfer),
            buffer_pool: BufferPool::new(),
            recording: false,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn start_recording(&mut self) {
        tracing::debug!(target: logger::RENDER, "Record texture loading command");
        self.recording = true;

        self.cmd.reset();

        self.cmd.begin(0);
        self.cmd.begin_label("Texture upload");
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn stop_recording(&mut self) {
        tracing::debug!(target: logger::RENDER, "Submit texture loading command");
        self.cmd.end_label();
        self.cmd.end();
        self.cmd.submit_transfer();

        self.cmd.wait();

        self.buffer_pool.recycle_all();

        self.recording = false;
    }

    fn load_file<F>(filename: &str, format: &mut TextureFormat, mut f: F)
    where
        F: FnMut(&[u8]),
    {
        tracing::debug!(target: logger::RESOURCES, "Load file: {:?}", &filename);

        let img = load::load_image(filename, AssetType::IMAGE);
        let img = img.block_on().unwrap();
        let data = &img.to_rgba8().into_raw();

        format.extent = ImageExtent2D::new(img.width(), img.height());

        f(data)
    }

    const CHECKER_SIZE: usize = 8;

    fn load_checker<F>(color1: Color, color2: Color, mut f: F)
    where
        F: FnMut(&[u8]),
    {
        let mut data: [u8; 4 * Self::CHECKER_SIZE * Self::CHECKER_SIZE] =
            [0; 4 * Self::CHECKER_SIZE * Self::CHECKER_SIZE];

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

        f(&data)
    }

    fn load_color<F>(color: Color, mut f: F)
    where
        F: FnMut(&[u8]),
    {
        let data: [u8; 4] = color.into();

        f(&data)
    }

    fn load_colors<F>(colors: &[Color], mut f: F)
    where
        F: FnMut(&[u8]),
    {
        let data = &colors
            .iter()
            .flat_map(|c| Into::<[u8; 4]>::into(*c))
            .collect::<Vec<u8>>();

        f(data)
    }

    fn load_atlas<F>(texture_files: &[String], cols: usize, format: &mut TextureFormat, mut f: F)
    where
        F: FnMut(&[u8]),
    {
        let n = texture_files.len();
        let cols = cols as u32;

        let (mut width, mut height) = (0, 0);

        let images = texture_files
            .iter()
            .map(|file| load::load_image(file, AssetType::IMAGE));

        let images = try_join_all(images).block_on().unwrap();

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
                .unwrap();
        }

        let img = &DynamicImage::ImageRgba8(target);
        let data = &img.to_rgba8().into_raw();

        format.extent = ImageExtent2D::new(img.dimensions().0, img.dimensions().1);

        f(data);
    }

    fn load_default<F>(f: F)
    where
        F: FnMut(&[u8]),
    {
        Self::load_color(Color::WHITE, f);
    }

    pub fn get_bytes<F>(path: &TexturePath, format: &mut TextureFormat, mut f: F)
    where
        F: FnMut(&[u8]),
    {
        match path {
            TexturePath::Default => Self::load_default(f),
            TexturePath::File(filename) => Self::load_file(filename, format, f),
            TexturePath::Bytes(items) => f(items),
            TexturePath::Atlas(files, cols) => Self::load_atlas(files, *cols, format, f),
            TexturePath::Color(color) => Self::load_color(*color, f),
            TexturePath::Colors(colors) => Self::load_colors(colors, f),
            TexturePath::Checker(color1, color2) => Self::load_checker(*color1, *color2, f),
        }
    }
}

impl ResourceLoader<Texture, GfxContext> for TextureLoader {
    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn load<'a>(
        &mut self,
        hal: &mut (dyn RenderHAL + 'a),
        handle: &ResourceHandle<Texture>,
        registry: &mut ResourceRegistry,
    ) -> Result<TextureData, ResourceError> {
        let resource = registry.get_mut(handle)?;
        let properties = &mut resource.properties;

        tracing::debug!(target: logger::RESOURCES, "Load texture resource {}", properties.name());
        tracing::trace!(target: logger::RESOURCES, "Texture properties: {:?}", properties.format);

        let mut staging_data = vec![];

        Self::get_bytes(&properties.path, &mut properties.format, |data| {
            staging_data.extend_from_slice(data);
        });

        if !self.recording {
            self.start_recording();
        }

        let staging = self.buffer_pool.allocate(
            hal,
            "image staging",
            staging_data.len(),
            BufferType::Staging,
        );
        hal.upload_buffer(staging.buffer, &staging_data, 0);

        let image_format = properties.format.format;
        let image = hal.create_image(
            properties.name(),
            image_format,
            ImageUsage::Texture,
            properties.format.extent,
        );

        let sampler =
            hal.create_sampler(properties.format.mag_filter, properties.format.min_filter);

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
        self.cmd.set_image_barrier(hal, &barrier, image);

        self.cmd.copy_buffer_to_image(hal, staging.buffer, image, 0);

        self.cmd
            .transition_image_layout(hal, image, ImageLayout::Shader);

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

        Ok(TextureData {
            format: image_format,
            image,
            sampler,
        })
    }

    fn unload<'a>(
        &mut self,
        hal: &mut (dyn RenderHAL + 'a),
        data: TextureData,
        _properties: TextureProperties,
    ) {
        hal.destroy_image(data.image);
        hal.destroy_sampler(data.sampler);
    }

    fn flush(&mut self) {
        if self.recording {
            self.stop_recording();
        }
    }
}
