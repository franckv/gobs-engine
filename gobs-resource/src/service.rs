use gobs_core::Service;

use crate::SharedResourceManager;

static RESOURCE_MANAGER: Service<SharedResourceManager> = Service::new("ResourceManager");

pub fn resource_manager() -> &'static SharedResourceManager {
    RESOURCE_MANAGER.get()
}

pub fn resource_manager_service() -> &'static Service<SharedResourceManager> {
    &RESOURCE_MANAGER
}
