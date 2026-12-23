use slotmap::SlotMap;

use gobs_render_hal::Handle;

use crate::{
    hal::{buffer::BufferView, pipeline::VkPipeline, stats::GpuStats},
    images::{Image, Sampler},
};

#[derive(Default)]
pub(crate) struct ResourcesRegistry {
    pub(crate) buffers: SlotMap<Handle, BufferView>,
    pub(crate) images: SlotMap<Handle, Image>,
    pub(crate) samplers: SlotMap<Handle, Sampler>,
    pub(crate) pipelines: SlotMap<Handle, VkPipeline>,
    pub(crate) stats: SlotMap<Handle, GpuStats>,
}
