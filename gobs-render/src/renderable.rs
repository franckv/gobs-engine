use gobs_resource::ResourceError;

use crate::{RenderBatch, data::RenderFlags};

pub trait Renderable {
    fn draw(&self, batch: &mut RenderBatch, render_flags: RenderFlags)
    -> Result<(), ResourceError>;
}
