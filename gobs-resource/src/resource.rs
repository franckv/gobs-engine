use std::{fmt::Debug, hash::Hash, io, marker::PhantomData};

use serde::Serialize;
use thiserror::Error;

use gobs_core::memory::recycler::AllocationError;

use crate::manager::ResourceId;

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
