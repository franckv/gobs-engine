mod manager;
mod resource;
mod service;

pub use manager::{ResourceManager, ResourceRegistry, SharedResourceManager};
pub use resource::{
    Resource, ResourceError, ResourceHandle, ResourceLifetime, ResourceLoader, ResourceProperties,
    ResourceType,
};
#[cfg(feature = "thread-local-services")]
pub use service::init_local_resource_manager;
pub use service::{init_resource_manager, resource_manager};

pub mod load;
