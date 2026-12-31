use std::sync::Arc;

use gobs_graphics::{MeshGeometry, VertexAttribute};
use gobs_render_hal::Handle;
use gobs_resource::store::{ResourceDescriptor, ResourceType};

#[derive(Clone, Copy, Debug)]
pub struct Mesh;

impl ResourceType for Mesh {
    type ResourceDescriptor = MeshDescriptor;
}

#[derive(Clone, Debug)]
pub enum MeshPath {
    Default,
    File(String),
    Mesh(Arc<MeshGeometry>),
    Bytes((Vec<u8>, Vec<u32>)),
}

#[derive(Clone, Debug)]
pub struct MeshDescriptor {
    pub name: String,
    pub path: MeshPath,
    pub vertex_attributes: VertexAttribute,
    pub layer: u32,
}

impl ResourceDescriptor for MeshDescriptor {
    fn name(&self) -> &str {
        &self.name
    }
}

impl MeshDescriptor {
    pub fn with_geometry(
        name: &str,
        geometry: Arc<MeshGeometry>,
        vertex_attributes: VertexAttribute,
        layer: u32,
    ) -> Self {
        Self {
            name: name.to_string(),
            path: MeshPath::Mesh(geometry),
            vertex_attributes,
            layer,
        }
    }

    pub fn with_bytes(
        name: &str,
        bytes: Vec<u8>,
        indices: Vec<u32>,
        vertex_attributes: VertexAttribute,
        layer: u32,
    ) -> Self {
        Self {
            name: name.to_string(),
            path: MeshPath::Bytes((bytes, indices)),
            vertex_attributes,
            layer,
        }
    }
}

pub(crate) struct MeshSourceData {
    pub(crate) vertices: Vec<u8>,
    pub(crate) indices: Vec<u32>,
    pub(crate) vertex_attributes: VertexAttribute,
    pub(crate) layer: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum MeshPrimitiveType {
    Triangle,
}

#[expect(dead_code)]
#[derive(Clone, Debug)]
pub(crate) struct MeshProperties {
    pub ty: MeshPrimitiveType,
    pub index_len: usize,
    pub vertex_attributes: VertexAttribute,
    pub layer: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct MeshBackendData {
    pub vertex_view: Handle,
    pub index_view: Handle,
}
