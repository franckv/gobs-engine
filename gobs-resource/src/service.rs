#[cfg(feature = "thread-local-services")]
use std::cell::Cell;
use std::sync::OnceLock;

use crate::SharedResourceManager;

static RESOURCE_MANAGER: OnceLock<SharedResourceManager> = OnceLock::new();

#[cfg(feature = "thread-local-services")]
thread_local! {
    static LOCAL_RESOURCE_MANAGER: Cell<Option<&'static SharedResourceManager>> = const { Cell::new(None) };
}

pub fn resource_manager() -> &'static SharedResourceManager {
    #[cfg(feature = "thread-local-services")]
    if let Some(resource_manager) = LOCAL_RESOURCE_MANAGER.with(Cell::get) {
        return resource_manager;
    }

    RESOURCE_MANAGER
        .get()
        .expect("Resource manager not initialized")
}

pub fn init_resource_manager(resource_manager: SharedResourceManager) {
    RESOURCE_MANAGER
        .set(resource_manager)
        .unwrap_or_else(|_| panic!("Resource manager already initialized"));
}

#[cfg(feature = "thread-local-services")]
pub fn init_local_resource_manager(resource_manager: SharedResourceManager) {
    let resource_manager = Box::leak(Box::new(resource_manager));
    LOCAL_RESOURCE_MANAGER.with(|c| c.set(Some(resource_manager)))
}
