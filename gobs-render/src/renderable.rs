use gobs_render_hal::GfxContext;
use gobs_resource::ResourceError;

use crate::{RenderBatch, data::RenderFlags};

pub trait Renderable {
    fn draw(
        &self,
        ctx: &mut GfxContext,
        batch: &mut RenderBatch,
        render_flags: RenderFlags,
    ) -> Result<(), ResourceError>;
}
