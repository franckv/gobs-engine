#[cfg(debug_assertions)]
use std::time::Duration;
use std::{
    ops::{Deref, DerefMut},
    panic::Location,
    sync::Arc,
};

use parking_lot::{Mutex, MutexGuard};

use gobs_core::{data::object_arena::Key, logger};

use crate::{
    resource::{ResourceHandle, ResourceLifetime},
    store::{ResourceStores, ResourceType},
};

pub(crate) type ResourceId = Key;

pub struct SharedResourceManagerGuard<'a> {
    inner: MutexGuard<'a, ResourceManager>,
}

impl Deref for SharedResourceManagerGuard<'_> {
    type Target = ResourceManager;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for SharedResourceManagerGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl Drop for SharedResourceManagerGuard<'_> {
    fn drop(&mut self) {
        tracing::debug!(target: logger::SYNC, "Release resource manager");
    }
}

#[derive(Clone)]
pub struct SharedResourceManager {
    inner: Arc<Mutex<ResourceManager>>,
}

impl SharedResourceManager {
    pub fn new(frames_in_flight: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(ResourceManager::new(frames_in_flight))),
        }
    }

    #[track_caller]
    pub fn lock(&self) -> SharedResourceManagerGuard<'_> {
        let caller = Location::caller();
        tracing::debug!(target: logger::SYNC, "Locking resource manager by {}", caller);

        #[cfg(debug_assertions)]
        let inner = self
            .inner
            .try_lock_for(Duration::from_secs(5))
            .unwrap_or_else(|| panic!("Lock not released {}", caller));

        #[cfg(not(debug_assertions))]
        let inner = self.inner.lock();

        SharedResourceManagerGuard { inner }
    }
}

pub struct ResourceManager {
    stores: ResourceStores,
}

impl ResourceManager {
    fn new(frames_in_flight: usize) -> Self {
        Self {
            stores: ResourceStores::new(frames_in_flight),
        }
    }

    pub fn stores(&self) -> &ResourceStores {
        &self.stores
    }

    pub fn stores_mut(&mut self) -> &mut ResourceStores {
        &mut self.stores
    }

    pub fn add<R: ResourceType + 'static>(
        &mut self,
        descriptor: R::ResourceDescriptor,
        lifetime: ResourceLifetime,
        tag: bool,
    ) -> ResourceHandle<R> {
        self.stores_mut().add::<R>(descriptor, lifetime, tag)
    }

    pub fn remove<R: ResourceType + 'static>(&mut self, handle: ResourceHandle<R>) {
        self.stores_mut().remove(handle)
    }

    pub fn get_by_name<R: ResourceType + 'static>(&self, name: &str) -> Option<ResourceHandle<R>> {
        self.stores().get_by_name(name)
    }

    pub fn get<R: ResourceType + 'static>(
        &self,
        handle: ResourceHandle<R>,
    ) -> Option<&R::ResourceDescriptor> {
        self.stores().get(handle).map(|(d, _)| d)
    }

    pub fn version<R: ResourceType + 'static>(&self, handle: ResourceHandle<R>) -> Option<u64> {
        self.stores().get(handle).map(|(_, v)| v)
    }

    pub fn modify<R: ResourceType + 'static>(
        &mut self,
        handle: ResourceHandle<R>,
        f: impl FnOnce(&mut R::ResourceDescriptor),
    ) {
        self.stores_mut().modify(handle, f);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update(&mut self) {
        tracing::trace!(target: logger::RESOURCES, "Update resource stores");

        self.stores_mut().update();
    }
}
