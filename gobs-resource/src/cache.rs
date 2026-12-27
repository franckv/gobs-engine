use std::collections::{HashMap, hash_map::Entry};

use gobs_core::logger;

use crate::{
    ResourceHandle,
    loader::ResourceLoader,
    store::{ResourceStores, ResourceType},
};

#[derive(Clone)]
pub enum ResourceState<D, P> {
    Loading,
    Loaded { data: D, properties: P },
    Failed,
}

pub struct ResourceCacheEntry<L: ResourceLoader> {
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

    pub fn get(
        &mut self,
        backend: &mut L::Backend,
        store: &ResourceStores,
        handle: ResourceHandle<L::Resource>,
    ) -> ResourceState<L::ResourceBackendData, L::ResourceProperties> {
        if let Some((descriptor, version)) = store.get(handle) {
            match self.entries.entry(handle) {
                Entry::Occupied(mut e) => {
                    let entry = e.get_mut();
                    if entry.version != version {
                        let state = Self::fetch_and_load(&mut self.loader, backend, descriptor);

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
                    let state = Self::fetch_and_load(&mut self.loader, backend, descriptor);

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

    fn fetch_and_load(
        loader: &mut L,
        backend: &mut L::Backend,
        descriptor: &<L::Resource as ResourceType>::ResourceDescriptor,
    ) -> ResourceState<L::ResourceBackendData, L::ResourceProperties> {
        match loader
            .fetch(descriptor)
            .and_then(|source| loader.upload(backend, source))
        {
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
