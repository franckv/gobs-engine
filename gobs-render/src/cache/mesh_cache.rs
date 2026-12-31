use gobs_core::logger;
use gobs_graphics::{AlignMode, MeshGeometry, VertexAttribute, VertexData};
use gobs_render_hal::{BufferType, GfxContext};
use gobs_resource::{ResourceError, loader::ResourceLoader};

use crate::{
    cache::ResourceUploader,
    resources::{
        Mesh, MeshBackendData, MeshDescriptor, MeshPath, MeshPrimitiveType, MeshProperties,
        MeshSourceData,
    },
};

pub(crate) struct MeshLoader {
    uploader: ResourceUploader,
}

impl ResourceLoader for MeshLoader {
    type Backend = GfxContext;
    type Resource = Mesh;
    type ResourceProperties = MeshProperties;
    type ResourceSourceData = MeshSourceData;
    type ResourceBackendData = MeshBackendData;
    type ResourceDependencies = ();

    fn fetch(&self, descriptor: &MeshDescriptor) -> Result<MeshSourceData, ResourceError> {
        tracing::debug!(target: logger::RESOURCES, "Load mesh resource {}", descriptor.name);

        let data = match &descriptor.path {
            MeshPath::Default => todo!(),
            MeshPath::File(_) => todo!(),
            MeshPath::Bytes((vertices, indices)) => MeshSourceData {
                vertices: vertices.clone(),
                indices: indices.clone(),
                vertex_attributes: descriptor.vertex_attributes,
                layer: descriptor.layer,
            },
            MeshPath::Mesh(geometry) => {
                self.load_geometry(geometry, descriptor.vertex_attributes, descriptor.layer)
            }
        };

        Ok(data)
    }

    fn upload(
        &mut self,
        backend: &mut GfxContext,
        source: MeshSourceData,
        _dependencies: (),
    ) -> Result<(MeshBackendData, MeshProperties), ResourceError> {
        let vertices_size = source.vertices.len();
        let indices_size = std::mem::size_of_val(source.indices.as_slice());
        let staging_size = indices_size + vertices_size;

        let staging = self.uploader.begin(backend, staging_size)?;

        let vertex_view = backend.create_buffer("vertex", vertices_size, BufferType::Vertex);
        let index_view = backend.create_buffer("index", indices_size, BufferType::Index);

        backend.upload_buffer(staging, &source.vertices, 0);
        backend.upload_buffer(
            staging,
            bytemuck::cast_slice(&source.indices),
            vertices_size as u64,
        );

        self.uploader.cmd().copy_buffer_to_buffer(
            backend,
            staging,
            vertex_view,
            vertices_size,
            0,
            0,
        );
        self.uploader.cmd().copy_buffer_to_buffer(
            backend,
            staging,
            index_view,
            indices_size,
            vertices_size as u64,
            0,
        );

        let properties = MeshProperties {
            ty: MeshPrimitiveType::Triangle,
            index_len: source.indices.len(),
            vertex_attributes: source.vertex_attributes,
            layer: source.layer,
        };

        let data = MeshBackendData {
            vertex_view,
            index_view,
        };

        Ok((data, properties))
    }

    fn unload(&mut self, backend: &mut Self::Backend, data: Self::ResourceBackendData) {
        backend.destroy_buffer(data.vertex_view);
        backend.destroy_buffer(data.index_view);
    }

    fn flush(&mut self, _backend: &mut Self::Backend) {
        self.uploader.flush();
    }
}

impl MeshLoader {
    pub(crate) fn new(ctx: &mut GfxContext) -> Self {
        Self {
            uploader: ResourceUploader::new(ctx),
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn load_geometry(
        &self,
        geometry: &MeshGeometry,
        vertex_attributes: VertexAttribute,
        layer: u32,
    ) -> MeshSourceData {
        tracing::debug!(target: logger::INIT, "Loading geometry for {} with layout {:?}", &geometry.name, vertex_attributes);
        let mut vertices = Vec::new();

        VertexData::copy_data(
            &geometry.vertices,
            vertex_attributes,
            &mut vertices,
            AlignMode::Scalar,
        );

        let indices = geometry.indices.clone();

        debug_assert!(!vertices.is_empty());
        debug_assert!(!indices.is_empty());

        MeshSourceData {
            vertices,
            indices,
            vertex_attributes,
            layer,
        }
    }
}
