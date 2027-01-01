use std::{
    any::{Any, TypeId, type_name},
    collections::HashMap,
    fmt::Debug,
    hash::{DefaultHasher, Hash as _, Hasher},
    sync::atomic::{AtomicU64, Ordering},
};

use slotmap::SlotMap;

use gobs_core::logger;

use crate::{ResourceHandle, ResourceLifetime, manager::ResourceId};

static NEXT_VERSION: AtomicU64 = AtomicU64::new(0);

fn next_version() -> u64 {
    NEXT_VERSION.fetch_add(1, Ordering::Relaxed)
}

fn combine_versions(version: u64, deps: Option<u64>) -> u64 {
    let mut hasher = DefaultHasher::new();
    (version, deps).hash(&mut hasher);

    hasher.finish()
}

pub trait ResourceDescriptor: Clone + Sync + Send {
    fn name(&self) -> &str;

    fn dependencies_version(&self, _stores: &ResourceStores) -> Option<u64> {
        Some(0)
    }
}

pub trait ResourceType: Copy + Debug + 'static {
    type ResourceDescriptor: ResourceDescriptor;
}

trait AnyStore: Any + Send {
    fn update(&mut self, frames_in_flight: usize);
}

impl dyn AnyStore {
    fn any(&self) -> &dyn Any {
        self
    }

    fn any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

struct ResourceStore<R: ResourceType> {
    entries: SlotMap<ResourceId, Entry<R>>,
    labels: HashMap<String, ResourceId>,
    removed: Vec<ResourceHandle<R>>,
}

impl<R: ResourceType> Default for ResourceStore<R> {
    fn default() -> Self {
        Self {
            entries: Default::default(),
            labels: Default::default(),
            removed: Default::default(),
        }
    }
}

impl<R: ResourceType> ResourceStore<R> {
    fn add(
        &mut self,
        descriptor: R::ResourceDescriptor,
        lifetime: ResourceLifetime,
        tag: bool,
    ) -> ResourceHandle<R> {
        let name = descriptor.name().to_string();

        let key = self.entries.insert(Entry::<R> {
            name: name.clone(),
            descriptor,
            version: next_version(),
            lifetime,
            life: 0,
        });

        let handle = ResourceHandle::new(key);

        if tag {
            if self.labels.contains_key(&name) {
                tracing::warn!(target: logger::RESOURCES, "Duplicate resource label: {}", name);
            } else {
                self.labels.insert(name.to_string(), key);
            }
        }

        tracing::debug!(target: logger::RESOURCES, "New resource: {} ({}): {:?}", name, type_name::<R>(), handle);

        handle
    }

    fn remove(&mut self, handle: ResourceHandle<R>) {
        if let Some(entry) = self.entries.remove(handle.id) {
            if let Some(label) = self.labels.get(&entry.name)
                && *label == handle.id
            {
                self.labels.remove(&entry.name);
            }

            self.removed.push(handle);
        }
    }

    fn get(&self, handle: ResourceHandle<R>) -> Option<(&R::ResourceDescriptor, u64)> {
        self.entries
            .get(handle.id)
            .map(|entry| (&entry.descriptor, entry.version))
    }

    fn get_by_name(&self, name: &str) -> Option<ResourceHandle<R>> {
        self.labels.get(name).map(|key| ResourceHandle::new(*key))
    }

    fn modify(&mut self, handle: ResourceHandle<R>, f: impl FnOnce(&mut R::ResourceDescriptor)) {
        if let Some(entry) = self.entries.get_mut(handle.id) {
            f(&mut entry.descriptor);
            entry.version = next_version();
        }
    }

    fn drain_removed(&mut self) -> impl Iterator<Item = ResourceHandle<R>> {
        self.removed.drain(..)
    }

    fn values(&self) -> impl Iterator<Item = ResourceInfo<'_, R>> {
        self.entries.iter().map(|(key, entry)| ResourceInfo {
            handle: ResourceHandle::new(key),
            name: &entry.name,
            descriptor: &entry.descriptor,
            version: entry.version,
            lifetime: entry.lifetime,
            life: entry.life,
        })
    }
}

impl<R: ResourceType> AnyStore for ResourceStore<R> {
    fn update(&mut self, frames_in_flight: usize) {
        let mut to_delete: Vec<ResourceHandle<R>> = vec![];

        for (key, entry) in &mut self.entries {
            tracing::trace!(target: logger::RESOURCES, "Registry Type={:?}, key={:?}, life={}, lifetime={:?}",
                type_name::<R>(), key, entry.life, entry.lifetime);

            if entry.lifetime == ResourceLifetime::Transient {
                entry.life += 1;
                if entry.life > frames_in_flight {
                    tracing::trace!(target: logger::RESOURCES, "Transient resource to be removed: {:?}", key);
                    to_delete.push(ResourceHandle::new(key));
                }
            }
        }

        for handle in to_delete {
            self.remove(handle);
        }
    }
}

struct Entry<R: ResourceType> {
    name: String,
    descriptor: R::ResourceDescriptor,
    version: u64,
    lifetime: ResourceLifetime,
    life: usize,
}

pub struct ResourceInfo<'a, R: ResourceType> {
    pub name: &'a str,
    pub handle: ResourceHandle<R>,
    pub descriptor: &'a R::ResourceDescriptor,
    pub version: u64,
    pub lifetime: ResourceLifetime,
    pub life: usize,
}

pub struct ResourceStores {
    frames_in_flight: usize,
    stores: HashMap<TypeId, Box<dyn AnyStore>>,
}

impl ResourceStores {
    pub fn new(frames_in_flight: usize) -> Self {
        Self {
            frames_in_flight,
            stores: Default::default(),
        }
    }

    fn store<R: ResourceType>(&self) -> Option<&ResourceStore<R>> {
        self.stores
            .get(&TypeId::of::<R>())
            .and_then(|store| store.any().downcast_ref::<ResourceStore<R>>())
    }

    fn store_mut<R: ResourceType>(&mut self) -> &mut ResourceStore<R> {
        self.stores
            .entry(TypeId::of::<R>())
            .or_insert_with(|| Box::new(ResourceStore::<R>::default()))
            .any_mut()
            .downcast_mut::<ResourceStore<R>>()
            .expect("Downcast resource store")
    }

    pub fn values<R: ResourceType>(&self) -> impl Iterator<Item = ResourceInfo<'_, R>> {
        self.store::<R>()
            .into_iter()
            .flat_map(|store| store.values())
    }

    pub fn add<R: ResourceType>(
        &mut self,
        descriptor: R::ResourceDescriptor,
        lifetime: ResourceLifetime,
        tag: bool,
    ) -> ResourceHandle<R> {
        let store = self.store_mut();

        store.add(descriptor, lifetime, tag)
    }

    pub fn get<R: ResourceType>(
        &self,
        handle: ResourceHandle<R>,
    ) -> Option<(&R::ResourceDescriptor, u64)> {
        let (descriptor, version) = self.store()?.get(handle)?;

        let version = combine_versions(version, descriptor.dependencies_version(self));

        Some((descriptor, version))
    }

    pub fn get_by_name<R: ResourceType>(&self, name: &str) -> Option<ResourceHandle<R>> {
        self.store().and_then(|store| store.get_by_name(name))
    }

    pub fn modify<R: ResourceType>(
        &mut self,
        handle: ResourceHandle<R>,
        f: impl FnOnce(&mut R::ResourceDescriptor),
    ) {
        self.store_mut().modify(handle, f);
    }

    pub fn remove<R: ResourceType>(&mut self, handle: ResourceHandle<R>) {
        self.store_mut().remove(handle);
    }

    pub fn drain_removed<R: ResourceType>(&mut self) -> impl Iterator<Item = ResourceHandle<R>> {
        self.store_mut().drain_removed()
    }

    pub fn update(&mut self) {
        for store in self.stores.values_mut() {
            store.update(self.frames_in_flight);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use gobs_core::{logger, utils::timer::Timer};
    use slotmap::SlotMap;

    use super::{ResourceStores, ResourceType};
    use crate::{ResourceHandle, ResourceLifetime, store::ResourceDescriptor};

    #[derive(Clone, Copy, Debug)]
    struct ResourceA;

    #[derive(Clone, Copy, Debug)]
    struct ResourceB;

    #[derive(Clone, Copy, Debug)]
    struct ResourceC;

    #[derive(Clone, Debug, PartialEq)]
    struct DescriptorA(&'static str, u32);

    impl ResourceDescriptor for DescriptorA {
        fn name(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct DescriptorB(&'static str);

    impl ResourceDescriptor for DescriptorB {
        fn name(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Debug, PartialEq)]
    struct DescriptorC(&'static str, Option<ResourceHandle<ResourceC>>);

    impl ResourceDescriptor for DescriptorC {
        fn name(&self) -> &str {
            self.0
        }

        fn dependencies_version(&self, stores: &ResourceStores) -> Option<u64> {
            self.1.and_then(|dep| stores.get(dep)).map(|(_, v)| v)
        }
    }

    impl ResourceType for ResourceA {
        type ResourceDescriptor = DescriptorA;
    }

    impl ResourceType for ResourceB {
        type ResourceDescriptor = DescriptorB;
    }

    impl ResourceType for ResourceC {
        type ResourceDescriptor = DescriptorC;
    }

    const FRAMES_IN_FLIGHT: usize = 2;

    fn removed<R: ResourceType>(stores: &ResourceStores) -> Vec<ResourceHandle<R>> {
        stores
            .store::<R>()
            .map(|store| store.removed.clone())
            .unwrap_or_default()
    }

    #[test]
    fn test_add() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let handle = stores.add::<ResourceA>(DescriptorA("a", 1), ResourceLifetime::Static, false);

        assert_eq!(
            stores.get(handle).map(|(d, _)| d),
            Some(&DescriptorA("a", 1))
        );
    }

    #[test]
    fn test_get_by_name() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let tagged =
            stores.add::<ResourceA>(DescriptorA("tagged", 1), ResourceLifetime::Static, true);
        stores.add::<ResourceA>(DescriptorA("untagged", 2), ResourceLifetime::Static, false);

        assert_eq!(stores.get_by_name::<ResourceA>("tagged"), Some(tagged));
        assert_eq!(stores.get_by_name::<ResourceA>("untagged"), None);
        assert_eq!(stores.get_by_name::<ResourceA>("missing"), None);
    }

    #[test]
    fn test_same_name() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let first =
            stores.add::<ResourceA>(DescriptorA("same", 1), ResourceLifetime::Static, false);
        let second =
            stores.add::<ResourceA>(DescriptorA("same", 2), ResourceLifetime::Static, false);

        assert_ne!(first, second);
        assert_eq!(
            stores.get(first).map(|(d, _)| d),
            Some(&DescriptorA("same", 1))
        );
        assert_eq!(
            stores.get(second).map(|(d, _)| d),
            Some(&DescriptorA("same", 2))
        );
    }

    #[test]
    fn test_duplicate_label() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let first = stores.add::<ResourceA>(DescriptorA("dup", 1), ResourceLifetime::Static, true);
        let second = stores.add::<ResourceA>(DescriptorA("dup", 2), ResourceLifetime::Static, true);

        assert_eq!(stores.get_by_name::<ResourceA>("dup"), Some(first));

        stores.remove(second);
        assert_eq!(stores.get_by_name::<ResourceA>("dup"), Some(first));

        stores.remove(first);
        assert_eq!(stores.get_by_name::<ResourceA>("dup"), None);
    }

    #[test]
    fn test_remove() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let handle = stores.add::<ResourceA>(DescriptorA("a", 1), ResourceLifetime::Static, true);

        stores.remove(handle);
        assert_eq!(stores.get(handle), None);
        assert_eq!(stores.get_by_name::<ResourceA>("a"), None);
        assert_eq!(removed::<ResourceA>(&stores), vec![handle]);

        stores.remove(handle);
        assert_eq!(removed::<ResourceA>(&stores), vec![handle]);
    }

    #[test]
    fn test_modify() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let handle = stores.add::<ResourceA>(DescriptorA("a", 1), ResourceLifetime::Static, false);
        let old_version = stores.get(handle).map(|(_, v)| v);

        stores.modify(handle, |desc| desc.1 = 42);
        let new_version = stores.get(handle).map(|(_, v)| v);

        assert_eq!(
            stores.get(handle).map(|(d, _)| d),
            Some(&DescriptorA("a", 42))
        );

        assert_ne!(old_version, new_version);
    }

    #[test]
    fn test_transient() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let transient = stores.add::<ResourceA>(
            DescriptorA("transient", 1),
            ResourceLifetime::Transient,
            false,
        );
        let fixed =
            stores.add::<ResourceA>(DescriptorA("static", 2), ResourceLifetime::Static, false);

        for _ in 0..FRAMES_IN_FLIGHT {
            stores.update();
        }
        assert!(stores.get(transient).is_some());
        assert!(removed::<ResourceA>(&stores).is_empty());

        stores.update();
        assert_eq!(stores.get(transient), None);
        assert_eq!(removed::<ResourceA>(&stores), vec![transient]);

        for _ in 0..10 {
            stores.update();
        }
        assert_eq!(
            stores.get(fixed).map(|(d, _)| d),
            Some(&DescriptorA("static", 2))
        );
    }

    #[test]
    fn test_update() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let a = stores.add::<ResourceA>(DescriptorA("a", 1), ResourceLifetime::Transient, false);
        let b = stores.add::<ResourceB>(DescriptorB("b"), ResourceLifetime::Transient, false);

        for _ in 0..=FRAMES_IN_FLIGHT {
            stores.update();
        }

        assert_eq!(removed::<ResourceA>(&stores), vec![a]);
        assert_eq!(removed::<ResourceB>(&stores), vec![b]);
    }

    #[test]
    fn test_invalid_handle_type() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let a = stores.add::<ResourceA>(DescriptorA("a", 1), ResourceLifetime::Static, true);
        let b = ResourceHandle::<ResourceB>::new(a.id);

        assert_eq!(stores.get(b), None);
        assert_eq!(stores.get_by_name::<ResourceB>("a"), None);
        assert!(stores.store::<ResourceB>().is_none());
    }

    #[test]
    fn test_deps() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let a = stores.add::<ResourceC>(DescriptorC("a", None), ResourceLifetime::Static, false);
        let b = stores.add::<ResourceC>(DescriptorC("b", Some(a)), ResourceLifetime::Static, false);
        let c = stores.add::<ResourceC>(DescriptorC("c", Some(b)), ResourceLifetime::Static, false);

        let version = |stores: &ResourceStores| stores.get(c).map(|(_, v)| v);

        let v0 = version(&stores);
        assert_eq!(v0, version(&stores));

        stores.modify(a, |_| {});
        let v1 = version(&stores);
        assert_ne!(v0, v1);

        stores.remove(b);
        let v2 = version(&stores);
        assert_ne!(v2, v1);
        assert_eq!(v2, version(&stores))
    }

    #[test]
    fn bench_insert() {
        let mut stores = ResourceStores::new(FRAMES_IN_FLIGHT);

        let mut timer = Timer::new();

        let mut keys = vec![];
        for _ in 0..10000 {
            keys.push(stores.add::<ResourceA>(
                DescriptorA("a", 1),
                ResourceLifetime::Static,
                false,
            ));
        }
        tracing::debug!(target: logger::PROFILE, "insert resource: {}", 1000. * timer.delta());

        for handle in keys {
            let _d = stores.get(handle);
        }
        tracing::debug!(target: logger::PROFILE, "get resource: {}", 1000. * timer.delta());

        let mut h = HashMap::new();
        for i in 0..10000 {
            h.insert(i, i);
        }
        tracing::debug!(target: logger::PROFILE, "insert hashmap: {}", 1000. * timer.delta());

        for i in 0..10000 {
            let _v = h.get(&i);
        }
        tracing::debug!(target: logger::PROFILE, "get hashmap: {}", 1000. * timer.delta());

        let mut v = Vec::new();
        for i in 0..10000 {
            v.push(i);
        }
        tracing::debug!(target: logger::PROFILE, "insert vec: {}", 1000. * timer.delta());

        for key in &v {
            let _d = v.get(*key);
        }
        tracing::debug!(target: logger::PROFILE, "get vec: {}", 1000. * timer.delta());

        let mut keys = vec![];
        let mut m = SlotMap::new();
        for i in 0..10000 {
            keys.push(m.insert(i));
        }
        tracing::debug!(target: logger::PROFILE, "insert slotmap: {}", 1000. * timer.delta());

        for key in &keys {
            let _d = m.get(*key);
        }
        tracing::debug!(target: logger::PROFILE, "get slotmap: {}", 1000. * timer.delta());
    }
}
