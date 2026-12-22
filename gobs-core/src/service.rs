use std::sync::OnceLock;

#[cfg(feature = "thread-local-services")]
use crate::data::anymap::AnyMap;
#[cfg(feature = "thread-local-services")]
use std::cell::RefCell;

#[cfg(feature = "thread-local-services")]
thread_local! {
    static LOCAL_SERVICES: RefCell<AnyMap> = RefCell::default();
}

pub struct Service<T: 'static> {
    name: &'static str,
    service: OnceLock<T>,
}

impl<T: Send + Sync + 'static> Service<T> {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            service: OnceLock::new(),
        }
    }

    pub fn init(&self, service: T) {
        self.service
            .set(service)
            .unwrap_or_else(|_| panic!("Service {} already initialized", self.name));
    }

    #[cfg(feature = "thread-local-services")]
    pub fn init_local(&self, service: T) {
        let service: &'static T = Box::leak(Box::new(service));
        LOCAL_SERVICES.with_borrow_mut(|services| services.insert(service));
    }

    pub fn get(&'static self) -> &'static T {
        #[cfg(feature = "thread-local-services")]
        if let Some(service) =
            LOCAL_SERVICES.with_borrow(|services| services.get::<&'static T>().copied())
        {
            return service;
        }

        self.service
            .get()
            .unwrap_or_else(|| panic!("Service {} not initialized", self.name))
    }
}
