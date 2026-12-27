mod manager;
mod resource;
mod service;

pub use manager::{ResourceManager, ResourceRegistry, SharedResourceManager};
pub use resource::{
    Resource, ResourceError, ResourceHandle, ResourceLifetime, ResourceLoader, ResourceProperties,
    ResourceType,
};
pub use service::{resource_manager, resource_manager_service};

pub mod cache;
pub mod load;
pub mod loader;
pub mod store;
