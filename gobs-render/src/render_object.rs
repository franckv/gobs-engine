use std::{cmp::Ordering, sync::Arc};

use gobs_core::Transform;
use gobs_graphics::VertexAttribute;
use gobs_render_hal::Handle;

use crate::{data::RenderFlags, material_system::MaterialRenderData};

pub(crate) struct RenderObject {
    pub(crate) model: Arc<String>,
    pub(crate) transform: Transform,
    pub(crate) vertex_buffer: Handle,
    pub(crate) index_buffer: Handle,
    pub(crate) index_len: usize,
    pub(crate) vertex_attribute: VertexAttribute,
    pub(crate) material: MaterialRenderData,
    pub(crate) render_flags: RenderFlags,
    pub(crate) layer: u32,
}

impl RenderObject {
    pub(crate) fn is_transparent(&self) -> bool {
        self.render_flags.contains(RenderFlags::TRANSPARENT)
    }
}

// sort order: pass, transparent, material, model
impl Ord for RenderObject {
    fn cmp(&self, other: &Self) -> Ordering {
        self.layer
            .cmp(&other.layer)
            .then(self.is_transparent().cmp(&other.is_transparent()))
            .then(self.material.cmp(&other.material))
            .then(self.index_buffer.cmp(&other.index_buffer))
    }
}

impl PartialEq for RenderObject {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl PartialOrd for RenderObject {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Eq for RenderObject {}
