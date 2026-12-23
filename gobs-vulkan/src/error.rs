use std::{ffi::NulError, io};

use thiserror::Error;

use gobs_render_hal::RenderBackendError;

#[derive(Debug, Error)]
pub enum VulkanError {
    #[error("failed to create surface")]
    SurfaceCreateError,
    #[error("failed to create instance")]
    InstanceCreateError,
    #[error("io error")]
    IOError(#[from] io::Error),
    #[error("null error")]
    NULError(#[from] NulError),
    #[error("vk result")]
    VkResult(#[from] ash::vk::Result),
}

impl From<VulkanError> for RenderBackendError {
    fn from(e: VulkanError) -> Self {
        RenderBackendError::BackendError(Box::new(e))
    }
}
