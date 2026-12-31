use std::collections::{HashMap, hash_map::Entry};

use gobs_core::logger;

use crate::{
    ResourceError, ResourceHandle,
    loader::ResourceLoader,
    store::{ResourceStores, ResourceType},
};

#[derive(Clone)]
pub enum ResourceState<D, P> {
    Loading,
    Loaded { data: D, properties: P },
    Failed,
}

impl<D, P> ResourceState<D, P> {
    pub fn loaded(self) -> Result<(D, P), ResourceError> {
        match self {
            ResourceState::Loaded { data, properties } => Ok((data, properties)),
            ResourceState::Loading => Err(ResourceError::ResourceNotReady),
            ResourceState::Failed => Err(ResourceError::ResourceNotFound),
        }
    }
}

struct ResourceCacheEntry<L: ResourceLoader> {
    state: ResourceState<L::ResourceBackendData, L::ResourceProperties>,
    version: u64,
}

pub struct ResourceCache<L: ResourceLoader> {
    loader: L,
    entries: HashMap<ResourceHandle<L::Resource>, ResourceCacheEntry<L>>,
    release: Vec<(L::ResourceBackendData, usize)>,
    frames_in_flight: usize,
}

impl<L: ResourceLoader> ResourceCache<L> {
    pub fn new(loader: L, frames_in_flight: usize) -> Self {
        Self {
            loader,
            entries: Default::default(),
            release: Default::default(),
            frames_in_flight,
        }
    }

    pub fn get_with<F>(
        &mut self,
        backend: &mut L::Backend,
        stores: &ResourceStores,
        handle: ResourceHandle<L::Resource>,
        resolve: F,
    ) -> ResourceState<L::ResourceBackendData, L::ResourceProperties>
    where
        F: FnOnce(
            &mut L::Backend,
            &<L::Resource as ResourceType>::ResourceDescriptor,
        ) -> Result<L::ResourceDependencies, ResourceError>,
    {
        if let Some((descriptor, version)) = stores.get(handle) {
            match self.entries.entry(handle) {
                Entry::Occupied(mut e) => {
                    let entry = e.get_mut();
                    if entry.version != version {
                        let state =
                            Self::fetch_and_load(&mut self.loader, backend, descriptor, resolve);

                        let old_state = std::mem::replace(&mut entry.state, state.clone());
                        entry.version = version;
                        if let ResourceState::Loaded { data, .. } = old_state {
                            self.release.push((data, self.frames_in_flight));
                        }

                        state
                    } else {
                        entry.state.clone()
                    }
                }
                Entry::Vacant(e) => {
                    let state =
                        Self::fetch_and_load(&mut self.loader, backend, descriptor, resolve);

                    e.insert(ResourceCacheEntry {
                        state: state.clone(),
                        version,
                    });

                    state
                }
            }
        } else {
            tracing::warn!(target: logger::RESOURCES, "Resource descriptor not found: {:?}", handle);

            if let Some(entry) = self.entries.remove(&handle)
                && let ResourceState::Loaded { data, .. } = entry.state
            {
                self.release.push((data, self.frames_in_flight));
            }
            ResourceState::Failed
        }
    }

    fn fetch_and_load<F>(
        loader: &mut L,
        backend: &mut L::Backend,
        descriptor: &<L::Resource as ResourceType>::ResourceDescriptor,
        resolve: F,
    ) -> ResourceState<L::ResourceBackendData, L::ResourceProperties>
    where
        F: FnOnce(
            &mut L::Backend,
            &<L::Resource as ResourceType>::ResourceDescriptor,
        ) -> Result<L::ResourceDependencies, ResourceError>,
    {
        let result = resolve(backend, descriptor).and_then(|deps| {
            let source = loader.fetch(descriptor)?;
            loader.upload(backend, source, deps)
        });

        match result {
            Ok((data, properties)) => ResourceState::Loaded { data, properties },
            Err(err) => {
                tracing::warn!(target: logger::RESOURCES, "Resource loading failed: {:?}", err);
                ResourceState::Failed
            }
        }
    }

    pub fn remove(&mut self, handle: ResourceHandle<L::Resource>) {
        match self.entries.remove(&handle) {
            Some(entry) => {
                if let ResourceState::Loaded { data, .. } = entry.state {
                    self.release.push((data, self.frames_in_flight));
                }
            }
            _ => {
                tracing::warn!(target: logger::RESOURCES, "Removed cache entry does not exist: {:?}", handle)
            }
        }
    }

    pub fn update(&mut self, backend: &mut L::Backend) {
        for (data, _) in self.release.extract_if(.., |(_, life)| {
            *life = life.saturating_sub(1);
            *life == 0
        }) {
            self.loader.unload(backend, data);
        }
    }

    pub fn clear(&mut self, backend: &mut L::Backend, immediate: bool) {
        if immediate {
            self.loader.flush(backend);
        }

        for (_, entry) in self.entries.drain() {
            if let ResourceState::Loaded { data, .. } = entry.state {
                self.release.push((data, self.frames_in_flight));
            }
        }

        if immediate {
            for (data, _) in self.release.drain(..) {
                self.loader.unload(backend, data);
            }
        }
    }

    pub fn flush(&mut self, backend: &mut L::Backend) {
        self.loader.flush(backend);
    }
}

impl<L: ResourceLoader<ResourceDependencies = ()>> ResourceCache<L> {
    pub fn get(
        &mut self,
        backend: &mut L::Backend,
        stores: &ResourceStores,
        handle: ResourceHandle<L::Resource>,
    ) -> ResourceState<L::ResourceBackendData, L::ResourceProperties> {
        self.get_with(backend, stores, handle, |_, _| Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        ResourceError, ResourceHandle, ResourceLifetime,
        cache::{ResourceCache, ResourceState},
        loader::ResourceLoader,
        store::{ResourceDescriptor, ResourceStores, ResourceType},
    };

    const FRAMES_IN_FLIGHT: usize = 2;

    #[derive(Clone, Copy, Debug)]
    struct TestResource;

    #[derive(Clone)]
    struct TestDescriptor {
        name: String,
        value: u32,
        fail: bool,
    }

    impl ResourceDescriptor for TestDescriptor {
        fn name(&self) -> &str {
            &self.name
        }
    }

    impl ResourceType for TestResource {
        type ResourceDescriptor = TestDescriptor;
    }

    #[derive(Default)]
    struct TestBackend {
        uploads: u32,
        unloaded: Vec<u32>,
        flushes: u32,
    }

    struct TestLoader;

    impl ResourceLoader for TestLoader {
        type Backend = TestBackend;
        type Resource = TestResource;
        type ResourceProperties = u32;
        type ResourceSourceData = TestDescriptor;
        type ResourceBackendData = u32;
        type ResourceDependencies = ();

        fn fetch(&self, descriptor: &TestDescriptor) -> Result<TestDescriptor, ResourceError> {
            Ok(descriptor.clone())
        }

        fn upload(
            &mut self,
            backend: &mut TestBackend,
            source: TestDescriptor,
            _dependencies: (),
        ) -> Result<(u32, u32), ResourceError> {
            backend.uploads += 1;

            if source.fail {
                Err(ResourceError::InvalidData)
            } else {
                Ok((backend.uploads, source.value))
            }
        }

        fn unload(&mut self, backend: &mut TestBackend, data: u32) {
            backend.unloaded.push(data);
        }

        fn flush(&mut self, backend: &mut TestBackend) {
            backend.flushes += 1;
        }
    }

    struct Fixture {
        stores: ResourceStores,
        cache: ResourceCache<TestLoader>,
        backend: TestBackend,
    }

    impl Fixture {
        fn new(frames_in_flight: usize) -> Self {
            Self {
                stores: ResourceStores::new(frames_in_flight),
                cache: ResourceCache::new(TestLoader, frames_in_flight),
                backend: TestBackend::default(),
            }
        }

        fn add(&mut self, name: String, value: u32, fail: bool) -> ResourceHandle<TestResource> {
            self.stores.add(
                TestDescriptor { name, value, fail },
                ResourceLifetime::Static,
                false,
            )
        }

        // Some((data, properties)) if loaded, None if failed
        fn get(&mut self, handle: ResourceHandle<TestResource>) -> Option<(u32, u32)> {
            match self.cache.get(&mut self.backend, &self.stores, handle) {
                ResourceState::Loaded { data, properties } => Some((data, properties)),
                ResourceState::Failed => None,
                ResourceState::Loading => panic!("Synchronous loading never returns Loading"),
            }
        }

        fn update(&mut self, frames: usize) {
            for _ in 0..frames {
                self.cache.update(&mut self.backend);
            }
        }
    }

    #[test]
    fn test_load_once() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let handle = f.add("test".to_string(), 10, false);

        assert_eq!(f.get(handle), Some((1, 10)));
        assert_eq!(f.get(handle), Some((1, 10)));
        assert_eq!(f.backend.uploads, 1);
    }

    #[test]
    fn test_reload_on_modify() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let handle = f.add("test".to_string(), 10, false);
        f.get(handle);

        f.stores.modify(handle, |d| d.value = 20);

        assert_eq!(f.get(handle), Some((2, 20)));
        f.update(FRAMES_IN_FLIGHT);
        assert_eq!(f.backend.unloaded, vec![1]);
    }

    #[test]
    fn test_failed_retry_only_on_modify() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let handle = f.add("test".to_string(), 10, true);

        assert_eq!(f.get(handle), None);
        assert_eq!(f.get(handle), None);
        assert_eq!(f.backend.uploads, 1);

        f.stores.modify(handle, |d| d.fail = false);

        assert_eq!(f.get(handle), Some((2, 10)));
        f.update(FRAMES_IN_FLIGHT);
        assert!(f.backend.unloaded.is_empty());
    }

    #[test]
    fn test_missing_descriptor() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let handle = f.add("test".to_string(), 10, false);
        f.get(handle);

        f.stores.remove(handle);

        assert_eq!(f.get(handle), None);
        f.update(FRAMES_IN_FLIGHT);
        assert_eq!(f.backend.unloaded, vec![1]);
    }

    #[test]
    fn test_deferred_release() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let a = f.add("test".to_string(), 1, false);
        let b = f.add("test".to_string(), 2, false);
        let c = f.add("test".to_string(), 3, false);
        f.get(a);
        f.get(b);
        f.get(c);

        f.cache.remove(a);
        f.cache.remove(b);
        f.update(FRAMES_IN_FLIGHT - 1);
        assert!(f.backend.unloaded.is_empty());

        f.cache.remove(c);
        f.update(1);
        assert_eq!(f.backend.unloaded, vec![1, 2]);

        f.update(FRAMES_IN_FLIGHT - 1);
        assert_eq!(f.backend.unloaded, vec![1, 2, 3]);
    }

    #[test]
    fn test_clear_deferred() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let handle = f.add("test".to_string(), 10, false);
        f.get(handle);

        f.cache.clear(&mut f.backend, false);
        assert!(f.backend.unloaded.is_empty());

        assert_eq!(f.get(handle), Some((2, 10)));
        f.update(FRAMES_IN_FLIGHT);
        assert_eq!(f.backend.unloaded, vec![1]);
    }

    #[test]
    fn test_clear_immediate() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);
        let a = f.add("test".to_string(), 1, false);
        let b = f.add("test".to_string(), 2, false);
        f.get(a);
        f.get(b);
        f.stores.modify(a, |d| d.value = 3);
        f.get(a);

        f.cache.clear(&mut f.backend, true);

        let mut unloaded = f.backend.unloaded.clone();
        unloaded.sort();
        assert_eq!(unloaded, vec![1, 2, 3]);
    }

    #[test]
    fn test_flush() {
        let mut f = Fixture::new(FRAMES_IN_FLIGHT);

        f.cache.flush(&mut f.backend);

        assert_eq!(f.backend.flushes, 1);
    }

    #[test]
    fn test_zero_frames_in_flight() {
        let mut f = Fixture::new(0);
        let handle = f.add("test".to_string(), 10, false);
        f.get(handle);

        f.cache.remove(handle);
        f.update(1);

        assert_eq!(f.backend.unloaded, vec![1]);
    }
}
