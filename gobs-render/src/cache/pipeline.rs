use std::sync::Arc;

use ahash::HashMap;

use gobs_core::{ImageFormat, logger};
use gobs_graphics::VertexAttribute;
use gobs_render_hal::{
    BindingGroupLayout, BindingGroupType, BlendMode, CompareOp, CullMode, DescriptorStage,
    DescriptorType, DynamicStateElem, FrontFace, GfxContext, Handle, ObjectDataLayout, PolygonMode,
    Rect2D, Viewport,
};
use gobs_resource::{ResourceError, load};

use crate::data::SceneDataLayout;

pub(crate) struct PipelineCache {
    loader: PipelineLoader,
    pipelines: HashMap<String, Handle>,
}

impl PipelineCache {
    pub(crate) fn new() -> Self {
        Self {
            loader: PipelineLoader::new(),
            pipelines: Default::default(),
        }
    }

    fn add(&mut self, pipeline: Handle, pipeline_name: &str) {
        self.pipelines.insert(pipeline_name.to_string(), pipeline);
    }

    pub(crate) fn get(&self, pipeline_name: &str) -> Option<Handle> {
        self.pipelines.get(pipeline_name).copied()
    }

    pub(crate) fn clear(&mut self, ctx: &mut GfxContext) {
        for (_, handle) in self.pipelines.drain() {
            ctx.destroy_pipeline(handle);
        }
    }

    pub(crate) fn load_compute(
        &mut self,
        ctx: &mut GfxContext,
        descriptor: &ComputePipelineDescriptor,
        pipeline_name: &str,
    ) -> Result<Handle, ResourceError> {
        let handle = self.loader.load_compute(ctx, descriptor)?;

        self.add(handle, pipeline_name);

        Ok(handle)
    }

    pub(crate) fn load_graphics(
        &mut self,
        ctx: &mut GfxContext,
        descriptor: &GraphicsPipelineDescriptor,
        pipeline_name: &str,
    ) -> Result<Handle, ResourceError> {
        let handle = self.loader.load_graphics(ctx, descriptor)?;

        self.add(handle, pipeline_name);

        Ok(handle)
    }
}

struct PipelineLoader {}

impl PipelineLoader {
    fn new() -> Self {
        Self {}
    }

    fn load_compute(
        &self,
        ctx: &mut GfxContext,
        properties: &ComputePipelineDescriptor,
    ) -> Result<Handle, ResourceError> {
        let mut pipeline = ctx.create_compute_pipeline(&properties.name);

        if let Some(shader) = &properties.compute_shader {
            let shader = load::get_asset_dir(shader, load::AssetType::SHADER)?;
            pipeline = pipeline.shader(&shader, &properties.compute_entry);
        }

        for binding_group_layout in &properties.binding_groups {
            pipeline = pipeline.binding_group(binding_group_layout.clone());
        }

        let pipeline = pipeline.build(ctx);

        Ok(pipeline)
    }

    fn load_graphics(
        &self,
        ctx: &mut GfxContext,
        properties: &GraphicsPipelineDescriptor,
    ) -> Result<Handle, ResourceError> {
        tracing::debug!(target: logger::RESOURCES, "Loading pipeline: {:?}", properties);

        #[cfg(debug_assertions)]
        self.validate_pipeline_properties(ctx, properties);

        let mut pipeline = ctx
            .create_graphics_pipeline(&properties.name)
            .instance_layout(properties.object_data_layout.clone())
            .push_constants(properties.push_data_layout.clone())
            .vertex_attributes(properties.vertex_attributes)
            .viewports(vec![Viewport::new(0., 0., 0., 0.)])
            .scissors(vec![Rect2D::new(0, 0, 0, 0)])
            .dynamic_states(&[DynamicStateElem::Viewport, DynamicStateElem::Scissor])
            .polygon_mode(properties.polygon_mode)
            .front_face(properties.front_face)
            .cull_mode(properties.cull_mode)
            .blending_enabled(properties.blend_mode)
            .attachments(properties.color_format, properties.depth_format);

        if let Some(shader) = &properties.vertex_shader
            && let Some(entry) = &properties.vertex_entry
        {
            let shader = load::get_asset_dir(shader, load::AssetType::SHADER)?;
            pipeline = pipeline.vertex_shader(&shader, entry);
        }

        if let Some(shader) = &properties.fragment_shader
            && let Some(entry) = &properties.fragment_entry
        {
            let shader = load::get_asset_dir(shader, load::AssetType::SHADER)?;
            pipeline = pipeline.fragment_shader(&shader, entry);
        }

        if properties.depth_test_enable {
            pipeline = pipeline
                .depth_test_enable(properties.depth_test_write_enable, properties.depth_test_op);
        } else {
            pipeline = pipeline.depth_test_disable();
        }

        for binding_group_layout in &properties.binding_groups {
            pipeline = pipeline.binding_group(binding_group_layout.clone());
        }

        let pipeline = pipeline.build(ctx);

        tracing::debug!(target: logger::RESOURCES, "Loaded pipeline: {:?}", pipeline);

        Ok(pipeline)
    }

    #[cfg(debug_assertions)]
    fn validate_pipeline_properties(
        &self,
        ctx: &mut GfxContext,
        properties: &GraphicsPipelineDescriptor,
    ) {
        if let Some(count) = properties
            .binding_groups
            .iter()
            .find(|g| g.binding_group_type == BindingGroupType::BindlessTextures)
            .and_then(|g| {
                g.bindings
                    .iter()
                    .find(|(ty, ..)| *ty == DescriptorType::SampledImage)
            })
            .map(|(_, _, count)| *count as usize)
        {
            debug_assert_eq!(count, ctx.max_textures(), "bindless array_size mismatch");
        }
    }
}

#[derive(Debug)]
pub(crate) struct GraphicsPipelineDescriptor {
    name: String,
    vertex_entry: Option<String>,
    vertex_shader: Option<String>,
    fragment_entry: Option<String>,
    fragment_shader: Option<String>,
    binding_groups: Vec<Arc<BindingGroupLayout>>,
    object_data_layout: ObjectDataLayout,
    push_data_layout: ObjectDataLayout,
    scene_data_layout: SceneDataLayout,
    vertex_attributes: VertexAttribute,
    color_format: Option<ImageFormat>,
    depth_format: Option<ImageFormat>,
    depth_test_enable: bool,
    depth_test_write_enable: bool,
    depth_test_op: CompareOp,
    front_face: FrontFace,
    polygon_mode: PolygonMode,
    cull_mode: CullMode,
    blend_mode: BlendMode,
}

impl GraphicsPipelineDescriptor {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            vertex_entry: None,
            vertex_shader: None,
            fragment_entry: None,
            fragment_shader: None,
            binding_groups: Vec::new(),
            object_data_layout: ObjectDataLayout::new(false),
            push_data_layout: ObjectDataLayout::new(false),
            scene_data_layout: SceneDataLayout::new(),
            vertex_attributes: VertexAttribute::empty(),
            color_format: None,
            depth_format: None,
            depth_test_enable: true,
            depth_test_write_enable: true,
            depth_test_op: CompareOp::Never,
            polygon_mode: PolygonMode::default(),
            front_face: FrontFace::default(),
            cull_mode: CullMode::default(),
            blend_mode: BlendMode::None,
        }
    }

    pub(crate) fn vertex_entry(mut self, entry: &str) -> Self {
        self.vertex_entry = Some(entry.to_string());

        self
    }

    pub(crate) fn vertex_shader(mut self, shader: &str) -> Self {
        self.vertex_shader = Some(shader.to_string());

        self
    }

    pub(crate) fn fragment_entry(mut self, entry: &str) -> Self {
        self.fragment_entry = Some(entry.to_string());

        self
    }

    pub(crate) fn fragment_shader(mut self, shader: &str) -> Self {
        self.fragment_shader = Some(shader.to_string());

        self
    }

    pub(crate) fn color_format(mut self, format: ImageFormat) -> Self {
        self.color_format = Some(format);

        self
    }

    pub(crate) fn depth_format(mut self, format: ImageFormat) -> Self {
        self.depth_format = Some(format);

        self
    }

    pub(crate) fn depth_test_disable(mut self) -> Self {
        self.depth_test_enable = false;

        self
    }

    pub(crate) fn depth_test_enable(mut self, write_enable: bool, op: CompareOp) -> Self {
        self.depth_test_enable = true;
        self.depth_test_write_enable = write_enable;
        self.depth_test_op = op;

        self
    }

    pub(crate) fn front_face(mut self, front_face: FrontFace) -> Self {
        self.front_face = front_face;

        self
    }

    pub(crate) fn cull_mode(mut self, cull_mode: CullMode) -> Self {
        self.cull_mode = cull_mode;

        self
    }

    pub(crate) fn polygon_mode(mut self, polygon_mode: PolygonMode) -> Self {
        self.polygon_mode = polygon_mode;

        self
    }

    #[expect(dead_code)]
    pub(crate) fn blend_mode(mut self, blend_mode: BlendMode) -> Self {
        self.blend_mode = blend_mode;

        self
    }

    pub(crate) fn binding_group(mut self, ty: BindingGroupType) -> Self {
        self.binding_groups.push(BindingGroupLayout::new(ty));

        self
    }

    pub(crate) fn binding(
        mut self,
        ty: DescriptorType,
        stage: DescriptorStage,
        count: u32,
    ) -> Self {
        if let Some(group) = self.binding_groups.pop() {
            let group = group.add_binding(ty, stage, count);
            self.binding_groups.push(group);
        }

        self
    }

    pub(crate) fn object_data_layout(mut self, layout: ObjectDataLayout) -> Self {
        self.object_data_layout = layout;

        self
    }

    pub(crate) fn push_data_layout(mut self, layout: ObjectDataLayout) -> Self {
        self.push_data_layout = layout;

        self
    }

    #[expect(dead_code)]
    pub(crate) fn scene_data_layout(mut self, layout: SceneDataLayout) -> Self {
        self.scene_data_layout = layout;

        self
    }

    pub(crate) fn vertex_attributes(mut self, vertex_attributes: VertexAttribute) -> Self {
        self.vertex_attributes = vertex_attributes;

        self
    }
}

#[derive(Debug)]
pub(crate) struct ComputePipelineDescriptor {
    name: String,
    compute_entry: String,
    compute_shader: Option<String>,
    binding_groups: Vec<Arc<BindingGroupLayout>>,
}

impl ComputePipelineDescriptor {
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            compute_entry: "main".to_string(),
            compute_shader: None,
            binding_groups: Vec::new(),
        }
    }

    pub(crate) fn compute_entry(mut self, entry: &str) -> Self {
        self.compute_entry = entry.to_string();

        self
    }

    pub(crate) fn compute_shader(mut self, shader: &str) -> Self {
        self.compute_shader = Some(shader.to_string());

        self
    }

    pub(crate) fn binding_group(mut self, ty: BindingGroupType) -> Self {
        self.binding_groups.push(BindingGroupLayout::new(ty));

        self
    }

    pub(crate) fn binding(
        mut self,
        ty: DescriptorType,
        stage: DescriptorStage,
        count: u32,
    ) -> Self {
        if let Some(group) = self.binding_groups.pop() {
            let group = group.add_binding(ty, stage, count);
            self.binding_groups.push(group);
        }

        self
    }
}
