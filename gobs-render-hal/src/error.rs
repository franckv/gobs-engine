use std::error::Error as StdError;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderBackendError {
    #[error("backend error")]
    BackendError(#[source] Box<dyn StdError + Send + Sync>),
}
