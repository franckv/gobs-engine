mod app;
mod config;
mod context;

use thiserror::Error;

use gobs_assets::AssetError;
use gobs_egui::UIError;
use gobs_render::RenderError;
use gobs_resource::ResourceError;

pub use app::{Application, GobsGame, RenderMode};
pub use config::GameConfig;
pub use context::{AppInfo, GameContext, GobsContext};

#[derive(Debug, Error)]
pub enum AppError {
    #[error("asset error")]
    AssetError(#[from] AssetError),
    #[error("render error")]
    RenderError(#[from] RenderError),
    #[error("resource error")]
    ResourceError(#[from] ResourceError),
    #[error("ui error")]
    UIError(#[from] UIError),
}
