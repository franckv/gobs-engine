use gobs_render_hal::GfxContext;
use gobs_render_material::RenderFlags;
use gobs_resource::{ResourceError, SharedResourceManager};

use crate::RenderBatch;

pub trait Renderable {
    fn draw(
        &self,
        ctx: &mut GfxContext,
        resource_manager: SharedResourceManager,
        batch: &mut RenderBatch,
        render_flags: RenderFlags,
    ) -> Result<(), ResourceError>;
}
