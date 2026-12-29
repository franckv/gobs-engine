pub mod config;
pub mod gltf_load;
pub mod manager;

use thiserror::Error;

use gobs_resource::ResourceError;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("GLTF error")]
    GLTFError(#[from] gltf::Error),
    #[error("resource error")]
    ResourceError(#[from] ResourceError),
}
