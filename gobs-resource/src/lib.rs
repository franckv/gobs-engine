mod manager;
mod resource;
mod service;

pub use manager::{ResourceManager, SharedResourceManager};
pub use resource::{ResourceError, ResourceHandle, ResourceLifetime};
pub use service::{resource_manager, resource_manager_service};

pub mod cache;
pub mod load;
pub mod loader;
pub mod store;
