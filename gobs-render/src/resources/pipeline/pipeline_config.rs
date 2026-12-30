use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use gobs_core::{ImageFormat, logger};
use gobs_graphics::VertexAttribute;
use gobs_render_hal::{
    BindingGroupType, CompareOp, CullMode, DescriptorStage, DescriptorType, FrontFace, GfxContext,
    Handle, ObjectDataLayout, ObjectDataProp, PolygonMode, UniformData as _,
};
use gobs_resource::{
    ResourceError,
    load::{self, AssetType},
};

use crate::{
    cache::{ComputePipelineDescriptor, GraphicsPipelineDescriptor, PipelineCache},
    data::{SceneDataLayout, SceneDataProp},
};

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct PipelinesConfig {
    compute_pipelines: HashMap<String, ComputePipelineConfig>,
    graphics_pipelines: HashMap<String, GraphicsPipelineConfig>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ComputePipelineConfig {
    compute_shader: Option<ShaderConfig>,
    #[serde(default)]
    bindings: Vec<BindingConfig>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GraphicsPipelineConfig {
    vertex_shader: Option<ShaderConfig>,
    fragment_shader: Option<ShaderConfig>,
    object_layout: Vec<ObjectDataProp>,
    object_instancing: bool,
    scene_layout: Vec<SceneDataProp>,
    vertex_attributes: VertexAttribute,
    #[serde(default)]
    bindings: Vec<BindingConfig>,
    polygon_mode: PolygonMode,
    attachments: AttachmentFormat,
    depth_test: DepthConfig,
    cull_mode: CullMode,
    front_face: FrontFace,
}

#[derive(Debug, Serialize, Deserialize)]
struct ShaderConfig {
    file: String,
    entry: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct BindingConfig {
    group: BindingGroupType,
    stage: DescriptorStage,
    descriptor_type: DescriptorType,
    count: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct AttachmentFormat {
    color_format: Option<ImageFormat>,
    depth_format: Option<ImageFormat>,
}

#[derive(Debug, Serialize, Deserialize)]
struct DepthConfig {
    enable: bool,
    #[serde(default)]
    write_enable: bool,
    #[serde(default)]
    compare: CompareOp,
}

impl PipelinesConfig {
    pub(crate) fn load_resources(
        ctx: &mut GfxContext,
        filename: &str,
        cache: &mut PipelineCache,
    ) -> Result<(), ResourceError> {
        let data = load::load_string_sync(filename, AssetType::RESOURCES)?;

        Self::load_resources_with_data(ctx, &data, cache)
    }

    fn load_resources_with_data(
        ctx: &mut GfxContext,
        data: &str,
        cache: &mut PipelineCache,
    ) -> Result<(), ResourceError> {
        let options = ron::options::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let config: PipelinesConfig = options
            .from_str(data)
            .map_err(|_| ResourceError::InvalidData)?;

        for pipeline_name in config.compute_pipelines.keys() {
            let _ = Self::load_compute_pipeline(ctx, &config, pipeline_name, cache);
        }

        for pipeline_name in config.graphics_pipelines.keys() {
            let _ = Self::load_graphics_pipeline(ctx, &config, pipeline_name, cache);
        }

        Ok(())
    }

    fn load_compute_pipeline(
        ctx: &mut GfxContext,
        config: &PipelinesConfig,
        name: &str,
        cache: &mut PipelineCache,
    ) -> Option<Handle> {
        let pipeline = config.compute_pipelines.get(name)?;

        let mut descriptor = ComputePipelineDescriptor::new(name);

        if let Some(shader) = &pipeline.compute_shader {
            descriptor = descriptor
                .compute_shader(&shader.file)
                .compute_entry(&shader.entry);
        }

        let mut last_group = BindingGroupType::None;
        for binding in &pipeline.bindings {
            if binding.group != last_group {
                descriptor = descriptor.binding_group(binding.group);
                last_group = binding.group;
            }
            descriptor = descriptor.binding(binding.descriptor_type, binding.stage, binding.count);
        }

        cache.load_compute(ctx, &descriptor, name).ok()
    }

    fn load_graphics_pipeline(
        ctx: &mut GfxContext,
        config: &PipelinesConfig,
        name: &str,
        cache: &mut PipelineCache,
    ) -> Option<Handle> {
        let pipeline = config.graphics_pipelines.get(name)?;

        let mut object_layout = ObjectDataLayout::new(pipeline.object_instancing);
        for prop in &pipeline.object_layout {
            object_layout = object_layout.prop(*prop);
        }

        let push_layout = if object_layout.instancing {
            ObjectDataLayout::new(false).prop(ObjectDataProp::InstanceBufferAddress)
        } else {
            object_layout.clone()
        };

        let mut scene_layout = SceneDataLayout::new();
        for prop in &pipeline.scene_layout {
            scene_layout = scene_layout.prop(*prop);
        }

        let mut descriptor = GraphicsPipelineDescriptor::new(name)
            .object_data_layout(object_layout)
            .push_data_layout(push_layout)
            .vertex_attributes(pipeline.vertex_attributes)
            .polygon_mode(pipeline.polygon_mode)
            .cull_mode(pipeline.cull_mode)
            .front_face(pipeline.front_face);

        tracing::debug!(target: logger::INIT, "Loading pipeline {} with bindings: {:#?}", name, &pipeline.bindings);

        let mut last_group = BindingGroupType::None;
        for binding in &pipeline.bindings {
            if binding.group != last_group {
                descriptor = descriptor.binding_group(binding.group);
                last_group = binding.group;
            }
            descriptor = descriptor.binding(binding.descriptor_type, binding.stage, binding.count);
        }

        if let Some(format) = pipeline.attachments.color_format {
            descriptor = descriptor.color_format(format);
        }
        if let Some(format) = pipeline.attachments.depth_format {
            descriptor = descriptor.depth_format(format);
        }

        if let Some(shader) = &pipeline.vertex_shader {
            descriptor = descriptor
                .vertex_shader(&shader.file)
                .vertex_entry(&shader.entry);
        }

        if let Some(shader) = &pipeline.fragment_shader {
            descriptor = descriptor
                .fragment_shader(&shader.file)
                .fragment_entry(&shader.entry);
        }

        if pipeline.depth_test.enable {
            descriptor = descriptor.depth_test_enable(
                pipeline.depth_test.write_enable,
                pipeline.depth_test.compare,
            );
        } else {
            descriptor = descriptor.depth_test_disable();
        }

        cache.load_graphics(ctx, &descriptor, name).ok()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use tracing::Level;
    use tracing_subscriber::{FmtSubscriber, fmt::format::FmtSpan};

    use gobs_core::{ConfigWriter as _, GobsConfig, ImageFormat, config_service};
    use gobs_graphics::VertexAttribute;
    use gobs_render_hal::{CompareOp, CullMode, FrontFace, PolygonMode, RenderHalConfig};
    use gobs_resource::{SharedResourceManager, resource_manager_service};
    use gobs_vulkan::hal::VulkanHAL;

    use crate::{
        cache::PipelineCache,
        resources::{
            PipelinesConfig,
            pipeline::pipeline_config::{AttachmentFormat, DepthConfig, GraphicsPipelineConfig},
        },
    };

    fn setup() {
        let sub = FmtSubscriber::builder()
            .with_max_level(Level::INFO)
            .with_span_events(FmtSpan::CLOSE)
            .finish();
        tracing::subscriber::set_global_default(sub).unwrap_or_default();
    }

    #[test]
    #[cfg_attr(feature = "ci", ignore)]
    fn test_load_resources() {
        setup();

        let config = GobsConfig::default();
        config.register::<RenderHalConfig>();
        config_service().init_local(config);

        let mut ctx = VulkanHAL::create_hal("test", None, false);

        let resource_manager = SharedResourceManager::new(ctx.frames_in_flight());
        resource_manager_service().init_local(resource_manager);

        let data = include_str!("../../../../examples/resources/pipelines.ron");

        let mut cache = PipelineCache::new();

        PipelinesConfig::load_resources_with_data(ctx.as_mut(), data, &mut cache).unwrap();
    }

    #[test]
    #[cfg_attr(feature = "ci", ignore)]
    fn test_load_pipeline() {
        setup();

        let config = GobsConfig::default();
        config.register::<RenderHalConfig>();
        config_service().init_local(config);

        let mut ctx = VulkanHAL::create_hal("test", None, false);

        let resource_manager = SharedResourceManager::new(ctx.frames_in_flight());
        resource_manager_service().init_local(resource_manager);

        let data = include_str!("../../../../examples/resources/pipelines.ron");

        let mut cache = PipelineCache::new();

        let options = ron::options::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);

        let pipeline_config: PipelinesConfig = options.from_str(data).unwrap();

        let _pipeline = PipelinesConfig::load_graphics_pipeline(
            ctx.as_mut(),
            &pipeline_config,
            "wireframe",
            &mut cache,
        )
        .unwrap();
    }

    #[test]
    fn test_serialize() {
        setup();

        let config = PipelinesConfig {
            compute_pipelines: HashMap::new(),
            graphics_pipelines: HashMap::from([(
                "wireframe".to_string(),
                GraphicsPipelineConfig {
                    vertex_shader: None,
                    fragment_shader: None,
                    object_layout: Vec::new(),
                    object_instancing: false,
                    scene_layout: Vec::new(),
                    vertex_attributes: VertexAttribute::POSITION,
                    bindings: Vec::new(),
                    polygon_mode: PolygonMode::Fill,
                    attachments: AttachmentFormat {
                        color_format: Some(ImageFormat::R16g16b16a16Sfloat),
                        depth_format: None,
                    },
                    depth_test: DepthConfig {
                        enable: true,
                        write_enable: true,
                        compare: CompareOp::Less,
                    },
                    cull_mode: CullMode::Back,
                    front_face: FrontFace::CCW,
                },
            )]),
        };

        let options = ron::options::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);

        let ron = options
            .to_string_pretty(&config, ron::ser::PrettyConfig::default())
            .unwrap();

        tracing::info!("Load data: {}", ron);
    }
}
