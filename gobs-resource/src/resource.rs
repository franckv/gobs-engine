use std::{fmt::Debug, hash::Hash, io, marker::PhantomData};

use serde::Serialize;
use thiserror::Error;

use gobs_core::memory::recycler::AllocationError;

use crate::manager::{ResourceId, ResourceRegistry};

#[expect(unused)]
pub(crate) enum ResourceState<R: ResourceType> {
    Unloaded,
    Loading,
    Loaded(R::ResourceData),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ResourceLifetime {
    Static,
    Transient,
}

#[derive(Serialize)]
pub struct ResourceHandle<R> {
    pub id: ResourceId,
    pub(crate) ty: PhantomData<fn() -> R>,
}

impl<R> PartialEq for ResourceHandle<R> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<R> Eq for ResourceHandle<R> {}

impl<R> Hash for ResourceHandle<R> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

impl<R> Clone for ResourceHandle<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for ResourceHandle<R> {}

impl<R> Debug for ResourceHandle<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceHandle")
            .field("id", &self.id)
            .finish()
    }
}

impl<R> ResourceHandle<R> {
    pub fn new(id: ResourceId) -> Self {
        Self {
            id,
            ty: PhantomData,
        }
    }
}

pub trait ResourceType: Copy + Debug {
    type ResourceData: Send;
    type ResourceProperties: ResourceProperties + Clone;
}

pub struct Resource<R: ResourceType> {
    pub handle: ResourceHandle<R>,
    pub properties: R::ResourceProperties,
    pub(crate) data: ResourceState<R>,
    pub lifetime: ResourceLifetime,
    pub life: usize,
}

impl<R: ResourceType> Resource<R> {
    pub(crate) fn new(
        handle: ResourceHandle<R>,
        properties: R::ResourceProperties,
        lifetime: ResourceLifetime,
    ) -> Self {
        Self {
            handle,
            properties,
            data: ResourceState::Unloaded,
            lifetime,
            life: 0,
        }
    }

    pub(crate) fn is_loaded(&self) -> bool {
        matches!(self.data, ResourceState::Loaded(_))
    }
}

#[derive(Error, Debug)]
pub enum ResourceError {
    #[error("allocation error")]
    AllocationError(#[from] AllocationError),
    #[error("resource not found")]
    ResourceNotFound,
    #[error("resource not ready")]
    ResourceNotReady,
    #[error("invalid data")]
    InvalidData,
    #[error("asset not found")]
    AssetNotFound(String),
    #[error("io error")]
    IOError(#[from] io::Error),
    #[error("cannot load image")]
    ImageLoadingError(#[from] image::ImageError),
    #[error("generic load error")]
    GenericError(String),
}

pub trait ResourceProperties: Send {
    fn name(&self) -> &str;
}

pub trait ResourceLoader<R: ResourceType, B: ?Sized>: Send {
    fn load(
        &mut self,
        backend: &mut B,
        handle: &ResourceHandle<R>,
        resource_registry: &mut ResourceRegistry,
    ) -> Result<R::ResourceData, ResourceError>;

    fn unload(&mut self, backend: &mut B, data: R::ResourceData, properties: R::ResourceProperties);

    fn flush(&mut self);
}
