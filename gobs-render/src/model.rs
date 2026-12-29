use std::{fmt::Debug, sync::Arc};

use serde::Serialize;
use uuid::Uuid;

use gobs_core::logger;
use gobs_graphics::{Bounded, BoundingBox};
use gobs_resource::ResourceHandle;

use crate::{Mesh, resources::MaterialInstance};

pub type ModelId = Uuid;

#[derive(Serialize)]
pub struct Model {
    pub name: Arc<String>,
    pub id: ModelId,
    pub meshes: Vec<(
        ResourceHandle<Mesh>,
        Option<ResourceHandle<MaterialInstance>>,
    )>,
    #[serde(skip)]
    pub bounding_box: BoundingBox,
}

impl Model {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn dump(&self) -> String {
        serde_json::to_string(&self).unwrap_or("Invalid model".to_string())
    }
}

impl Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Model: {}", self.name)
    }
}

impl Bounded for Model {
    fn boundings(&self) -> BoundingBox {
        self.bounding_box
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        tracing::debug!(target: logger::MEMORY, "Drop Model: {}", &self.name);
    }
}
