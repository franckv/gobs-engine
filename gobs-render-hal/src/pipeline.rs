use std::{path::Path, sync::Arc};

use serde::{Deserialize, Serialize};

use gobs_core::ImageFormat;
use gobs_graphics::VertexAttribute;

use crate::{Handle, ObjectDataLayout, RenderHAL, bindings::BindingGroupLayout};

#[derive(Clone, Copy)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

impl Viewport {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Viewport {
            x,
            y,
            width,
            height,
            min_depth: 0.,
            max_depth: 1.,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Rect2D {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect2D {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Rect2D {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum PolygonMode {
    #[default]
    Fill,
    Line,
    Point,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
pub enum BlendMode {
    #[default]
    None,
    Additive,
    Alpha,
    Premultiplied,
}

#[derive(Clone, Copy)]
pub enum DynamicStateElem {
    Viewport,
    Scissor,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CompareOp {
    #[default]
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    GreaterEqual,
    NotEqual,
    Always,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum CullMode {
    None,
    Front,
    #[default]
    Back,
    FrontBack,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FrontFace {
    CW,
    #[default]
    CCW,
}

pub trait ComputePipelineBuilder {
    fn shader(self: Box<Self>, filename: &Path, entry: &str) -> Box<dyn ComputePipelineBuilder>;
    fn binding_group(
        self: Box<Self>,
        binding_group_layout: Arc<BindingGroupLayout>,
    ) -> Box<dyn ComputePipelineBuilder>;
    fn build(self: Box<Self>, hal: &mut dyn RenderHAL) -> Handle;
}

pub trait GraphicsPipelineBuilder {
    fn vertex_shader(
        self: Box<Self>,
        filename: &Path,
        entry: &str,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn fragment_shader(
        self: Box<Self>,
        filename: &Path,
        entry: &str,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn instance_layout(
        self: Box<Self>,
        layout: ObjectDataLayout,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn push_constants(
        self: Box<Self>,
        layout: ObjectDataLayout,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn vertex_attributes(
        self: Box<Self>,
        vertex_attributes: VertexAttribute,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn vertex_binding(
        self: Box<Self>,
        vertex_attributes: VertexAttribute,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn binding_group(
        self: Box<Self>,
        binding_group_layout: Arc<BindingGroupLayout>,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn polygon_mode(self: Box<Self>, mode: PolygonMode) -> Box<dyn GraphicsPipelineBuilder>;
    fn viewports(self: Box<Self>, viewports: Vec<Viewport>) -> Box<dyn GraphicsPipelineBuilder>;
    fn scissors(self: Box<Self>, scissors: Vec<Rect2D>) -> Box<dyn GraphicsPipelineBuilder>;
    fn dynamic_states(
        self: Box<Self>,
        states: &[DynamicStateElem],
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn attachments(
        self: Box<Self>,
        color_format: Option<ImageFormat>,
        depth_format: Option<ImageFormat>,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn depth_test_disable(self: Box<Self>) -> Box<dyn GraphicsPipelineBuilder>;
    fn depth_test_enable(
        self: Box<Self>,
        write_enable: bool,
        op: CompareOp,
    ) -> Box<dyn GraphicsPipelineBuilder>;
    fn blending_enabled(self: Box<Self>, blend_mode: BlendMode)
    -> Box<dyn GraphicsPipelineBuilder>;
    fn cull_mode(self: Box<Self>, cull_mode: CullMode) -> Box<dyn GraphicsPipelineBuilder>;
    fn front_face(self: Box<Self>, front_face: FrontFace) -> Box<dyn GraphicsPipelineBuilder>;
    fn build(self: Box<Self>, ctx: &mut dyn RenderHAL) -> Handle;
}
