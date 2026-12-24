use std::sync::Arc;

use crate::MeshGeometry;

#[derive(Clone, Debug)]
pub enum MeshPath {
    Default,
    File(String),
    Mesh(Arc<MeshGeometry>),
    Bytes((Vec<u8>, Vec<u32>)),
}
