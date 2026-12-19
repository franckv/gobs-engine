mod context;
mod texture;
mod ui;

use thiserror::Error;

use gobs_render::RenderError;

pub use context::UIContext;
pub use ui::UIRenderer;

#[derive(Debug, Error)]
pub enum UIError {
    #[error("render error")]
    RenderError(#[from] RenderError),
}
