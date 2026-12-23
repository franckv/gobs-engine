mod barrier;
mod bindings;
mod command;
mod config;
mod data;
mod error;
mod hal;
mod images;
mod pipeline;
mod staging;

pub type GfxContext = dyn RenderHAL + 'static;

pub use barrier::{
    Barrier, BarrierAccess, BarrierStage, BarrierSyncScope, BarrierTarget, BarrierType,
};
pub use bindings::{
    BindResource, BindingGroupLayout, BindingGroupType, BindingId, BindingLifetime,
    DescriptorStage, DescriptorType,
};
pub use command::{CommandBuffer, CommandQueueType};
pub use config::RenderHalConfig;
pub use data::{ObjectDataLayout, ObjectDataProp, UniformBuffer, UniformData, UniformLayout};
pub use error::RenderBackendError;
pub use hal::{BufferType, Handle, RenderHAL};
pub use images::{ImageLayout, ImageUsage};
pub use pipeline::{
    BlendMode, CompareOp, ComputePipelineBuilder, CullMode, DynamicStateElem, FrontFace,
    GraphicsPipelineBuilder, PolygonMode, Rect2D, Viewport,
};
pub use staging::BufferPool;
