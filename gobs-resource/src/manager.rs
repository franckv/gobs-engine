#[cfg(debug_assertions)]
use std::time::Duration;
use std::{
    ops::{Deref, DerefMut},
    panic::Location,
    sync::Arc,
};

use parking_lot::{Mutex, MutexGuard};

use gobs_core::{
    data::{
        anymap::AnyMap,
        object_arena::{Key, ObjectArena},
        objectmap::ObjectMap,
    },
    logger,
};

use crate::{
    resource::{
        Resource, ResourceError, ResourceHandle, ResourceLifetime, ResourceLoader,
        ResourceProperties, ResourceState, ResourceType,
    },
    store::ResourceStores,
};

pub type ResourceId = Key;

#[derive(Default)]
pub struct ResourceRegistry {
    registry: ObjectArena,
    labels: ObjectMap<String, ResourceId>,
}

pub struct ResourceData<'res, R: ResourceType> {
    pub data: &'res R::ResourceData,
    pub properties: &'res R::ResourceProperties,
}

pub struct ResourceDataMut<'res, R: ResourceType> {
    pub data: &'res mut R::ResourceData,
    pub properties: &'res mut R::ResourceProperties,
}

impl ResourceRegistry {
    pub fn add<R: ResourceType + 'static>(
        &mut self,
        properties: R::ResourceProperties,
        lifetime: ResourceLifetime,
        tag: bool,
    ) -> ResourceHandle<R> {
        let key = self.registry.insert_with_key(|key| {
            Resource::<R>::new(ResourceHandle::new(key), properties, lifetime)
        });

        let resource: &Resource<R> = self.registry.get(key).unwrap();
        tracing::debug!(target: logger::RESOURCES, "New resource: {} ({}): {:?}", &resource.properties.name(), std::any::type_name::<R>(), resource.handle.id);

        if tag {
            self.labels
                .insert::<R>(resource.properties.name().to_string(), key);
        }

        resource.handle
    }

    pub fn remove<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Option<Resource<R>> {
        self.registry.remove::<Resource<R>>(handle.id)
    }

    pub fn schedule_removal<R: ResourceType + 'static>(&mut self, handle: &ResourceHandle<R>) {
        if let Ok(resource) = self.get_mut(handle) {
            resource.life = 0;
            resource.lifetime = ResourceLifetime::Transient;
        } else {
            tracing::warn!(
                target: logger::RESOURCES,
                "Scheduling for removal: resource not found"
            );
        }
    }

    /// Clone a resource and schedule old resource for deletion
    /// Avoid mutating a resource that is still being used
    pub fn replace<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Result<ResourceHandle<R>, ResourceError> {
        tracing::trace!(target: logger::RESOURCES, "Resource cloned: {:?}", handle);

        let old_resource = self.get_mut::<R>(handle)?;

        let properties = old_resource.properties.clone();
        let lifetime = old_resource.lifetime;
        old_resource.life = 0;
        old_resource.lifetime = ResourceLifetime::Transient;

        let key = self.registry.insert_with_key(|key| {
            Resource::<R>::new(ResourceHandle::new(key), properties, lifetime)
        });

        let resource: &Resource<R> = self.registry.get(key).unwrap();
        tracing::debug!(target: logger::RESOURCES, "New resource: {} ({}): {:?}", &resource.properties.name(), std::any::type_name::<R>(), resource.handle.id);

        Ok(resource.handle)
    }

    pub fn get_by_name<R: ResourceType + 'static>(&self, name: &str) -> Option<ResourceHandle<R>> {
        let id = self.labels.get::<R, _>(name);

        if id.is_none() {
            tracing::warn!(target: logger::RESOURCES, "Resource not found: {}", name);
        }

        id.map(|id| ResourceHandle::new(*id))
    }

    pub fn get<R: ResourceType + 'static>(
        &self,
        handle: &ResourceHandle<R>,
    ) -> Result<&Resource<R>, ResourceError> {
        self.registry
            .get::<Resource<R>>(handle.id)
            .ok_or(ResourceError::ResourceNotFound)
    }

    pub fn get_mut<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Result<&mut Resource<R>, ResourceError> {
        self.registry
            .get_mut::<Resource<R>>(handle.id)
            .ok_or(ResourceError::ResourceNotFound)
    }

    pub fn values<R: ResourceType + 'static>(&self) -> impl Iterator<Item = &Resource<R>> {
        self.registry.values()
    }

    pub fn values_mut<R: ResourceType + 'static>(
        &mut self,
    ) -> impl Iterator<Item = &mut Resource<R>> {
        self.registry.values_mut()
    }
}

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
    frames_in_flight: usize,
    registry: ResourceRegistry,
    loader: AnyMap,
    stores: ResourceStores,
}

impl ResourceManager {
    fn new(frames_in_flight: usize) -> Self {
        Self {
            frames_in_flight,
            registry: ResourceRegistry::default(),
            loader: AnyMap::default(),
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
        properties: R::ResourceProperties,
        lifetime: ResourceLifetime,
        tag: bool,
    ) -> ResourceHandle<R> {
        self.registry.add(properties, lifetime, tag)
    }

    pub fn remove<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Option<Resource<R>> {
        self.registry.remove(handle)
    }

    pub fn schedule_removal<R: ResourceType + 'static>(&mut self, handle: &ResourceHandle<R>) {
        self.registry.schedule_removal(handle);
    }

    pub fn replace<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Result<ResourceHandle<R>, ResourceError> {
        self.registry.replace(handle)
    }

    pub fn get_by_name<R: ResourceType + 'static>(&self, name: &str) -> Option<ResourceHandle<R>> {
        self.registry.get_by_name(name)
    }

    pub fn get<R: ResourceType + 'static>(
        &self,
        handle: &ResourceHandle<R>,
    ) -> Result<&Resource<R>, ResourceError> {
        self.registry.get(handle)
    }

    pub fn get_mut<R: ResourceType + 'static>(
        &mut self,
        handle: &ResourceHandle<R>,
    ) -> Result<&mut Resource<R>, ResourceError> {
        self.registry.get_mut(handle)
    }

    pub fn values<R: ResourceType + 'static>(&self) -> impl Iterator<Item = &Resource<R>> {
        self.registry.values()
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update<R: ResourceType + 'static, B: ?Sized + 'static>(&mut self, backend: &mut B) {
        tracing::trace!(target: logger::RESOURCES, "Update registry for {:?}", std::any::type_name::<R>());

        let mut to_delete: Vec<ResourceHandle<R>> = vec![];

        for value in self.registry.values_mut() {
            tracing::trace!(target: logger::RESOURCES, "Registry Type={:?}, key={:?}, life={}, lifetime={:?}", std::any::type_name::<R>(), value.handle.id, value.life, value.lifetime);

            if value.lifetime == ResourceLifetime::Transient {
                value.life += 1;
                if value.life > self.frames_in_flight {
                    tracing::trace!(target: logger::RESOURCES, "Transient resource to be removed: {:?}", value.handle.id);
                    to_delete.push(value.handle);
                }
            }
        }

        let loader = self
            .loader
            .get_mut::<Box<dyn ResourceLoader<R, B>>>()
            .unwrap();
        for handle in to_delete {
            if let Some(resource) = self.registry.remove(&handle)
                && let ResourceState::Loaded(data) = resource.data
            {
                loader.unload(backend, data, resource.properties);
            }
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn flush<R: ResourceType + 'static, B: ?Sized + 'static>(&mut self) {
        tracing::trace!(target: logger::RESOURCES, "Flush loader {:?}", std::any::type_name::<R>());

        let loader = self
            .loader
            .get_mut::<Box<dyn ResourceLoader<R, B>>>()
            .unwrap_or_else(|| panic!("Loader not registered: {:?}", std::any::type_name::<R>()));

        loader.flush();
    }

    pub fn register_resource<R: ResourceType + 'static, B: ?Sized + 'static>(
        &mut self,
        loader: impl ResourceLoader<R, B> + 'static,
    ) {
        let loader: Box<dyn ResourceLoader<R, B>> = Box::new(loader);

        self.loader.insert(loader);
    }

    fn load_data<R: ResourceType + 'static, B: ?Sized + 'static>(
        &mut self,
        backend: &mut B,
        handle: &ResourceHandle<R>,
    ) -> Result<(), ResourceError> {
        let resource = self.get_mut(handle)?;

        if !resource.is_loaded() {
            let loader = self
                .loader
                .get_mut::<Box<dyn ResourceLoader<R, B>>>()
                .unwrap_or_else(|| {
                    panic!("Loader not registered: {:?}", std::any::type_name::<R>())
                });

            tracing::trace!(target: logger::RESOURCES, "Loading resource {:?}", handle);
            let data = loader.load(backend, handle, &mut self.registry)?;

            let resource = self.get_mut::<R>(handle)?;

            resource.data = ResourceState::Loaded(data);
        }

        Ok(())
    }

    pub fn get_data<R: ResourceType + 'static, B: ?Sized + 'static>(
        &'_ mut self,
        backend: &mut B,
        handle: &ResourceHandle<R>,
    ) -> Result<ResourceData<'_, R>, ResourceError> {
        self.load_data::<R, B>(backend, handle)?;

        let resource = self.get(handle)?;

        let data = match &resource.data {
            ResourceState::Loaded(data) => data,
            _ => unreachable!(),
        };

        Ok(ResourceData {
            data,
            properties: &resource.properties,
        })
    }

    pub fn get_data_mut<R: ResourceType + 'static, B: ?Sized + 'static>(
        &'_ mut self,
        backend: &mut B,
        handle: &ResourceHandle<R>,
    ) -> Result<ResourceDataMut<'_, R>, ResourceError> {
        self.load_data::<R, B>(backend, handle)?;

        let resource = self.get_mut(handle)?;

        let data = match &mut resource.data {
            ResourceState::Loaded(data) => data,
            _ => unreachable!(),
        };

        Ok(ResourceDataMut {
            data,
            properties: &mut resource.properties,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use slotmap::SlotMap;
    use tracing::Level;
    use tracing_subscriber::{EnvFilter, FmtSubscriber, fmt::format::FmtSpan};

    use gobs_core::{logger, utils::timer::Timer};

    use crate::{
        manager::ResourceManager,
        resource::{
            ResourceError, ResourceHandle, ResourceLifetime, ResourceLoader, ResourceProperties,
            ResourceType,
        },
    };

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Dummy;

    pub struct Backend;

    impl ResourceType for Dummy {
        type ResourceData = DummyData;
        type ResourceProperties = DummyProperties;
    }

    #[derive(Clone, Debug)]
    pub struct DummyProperties {
        pub name: String,
    }

    impl ResourceProperties for DummyProperties {
        fn name(&self) -> &str {
            &self.name
        }
    }

    #[derive(Clone)]
    pub struct DummyData {}

    pub struct DummyLoader {}

    impl ResourceLoader<Dummy, Backend> for DummyLoader {
        fn load(
            &mut self,
            _backend: &mut Backend,
            _handle: &ResourceHandle<Dummy>,
            _resource_registry: &mut super::ResourceRegistry,
        ) -> Result<DummyData, ResourceError> {
            Ok(DummyData {})
        }

        fn unload(
            &mut self,
            _backend: &mut Backend,
            _data: DummyData,
            _properties: DummyProperties,
        ) {
        }

        fn flush(&mut self) {}
    }

    fn setup() {
        let sub = FmtSubscriber::builder()
            .with_max_level(Level::INFO)
            .with_span_events(FmtSpan::CLOSE)
            .with_env_filter(EnvFilter::from_default_env())
            .finish();
        tracing::subscriber::set_global_default(sub).unwrap_or_default();
    }

    #[test]
    fn bench_insert() {
        setup();

        let mut resource_manager = ResourceManager::new(2);
        resource_manager.register_resource::<Dummy, Backend>(DummyLoader {});

        let mut backend = Backend;

        let props = DummyProperties {
            name: "dummy".to_string(),
        };

        let mut timer = Timer::new();

        let mut keys = vec![];
        for _ in 0..10000 {
            keys.push(resource_manager.add::<Dummy>(
                props.clone(),
                ResourceLifetime::Static,
                false,
            ));
        }
        tracing::debug!(target: logger::PROFILE, "insert resource: {}", 1000. * timer.delta());

        for handle in keys {
            let _d = resource_manager.get_data(&mut backend, &handle);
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
