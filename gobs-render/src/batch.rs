use std::{collections::hash_map::Entry, sync::Arc};

use ahash::HashMap;

use gobs_core::{ImageExtent2D, Transform, logger};
use gobs_graphics::{BoundingBox, Camera, Light, ShapeBuilder, VertexData};
use gobs_render_hal::GfxContext;
use gobs_resource::{ResourceError, ResourceHandle, ResourceManager, resource_manager};

use crate::{
    RenderMeshBuilder, RenderModelBuilder,
    data::{RenderFlags, SceneData},
    material_system::{MaterialRenderData, MaterialSystem},
    model::Model,
    render_object::RenderObject,
    renderer::RenderCache,
    resources::{Material, MaterialInstance, Pipeline},
};

struct RenderBatchItem {
    model: Arc<Model>,
    transform: Transform,
    flags: RenderFlags,
}

pub struct RenderBatch {
    items: Vec<RenderBatchItem>,
    pub render_list: Vec<RenderObject>,
    pub(crate) camera: Camera,
    pub(crate) camera_transform: Transform,
    pub(crate) lights: Vec<(Light, Transform)>,
    pub(crate) extent: ImageExtent2D,
    generate_bounds: bool,
    bounding_geometry: Option<ShapeBuilder>,
    material_cache: HashMap<ResourceHandle<MaterialInstance>, MaterialRenderData>,
}

impl RenderBatch {
    pub fn new() -> Self {
        tracing::debug!(target: logger::RENDER, ">>> Prepare render batch");

        Self {
            items: Vec::new(),
            render_list: Vec::new(),
            camera: Camera::default(),
            camera_transform: Transform::default(),
            lights: vec![],
            extent: ImageExtent2D::default(),
            generate_bounds: false,
            bounding_geometry: None,
            material_cache: HashMap::default(),
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn reset(&mut self) {
        self.items.clear();
        self.render_list.clear();
        self.bounding_geometry = None;
        self.material_cache.clear();
    }

    pub fn generate_bounds(&mut self, generate_bounds: bool) {
        self.generate_bounds = generate_bounds;
    }

    fn get_material(
        ctx: &mut GfxContext,
        cache: &mut RenderCache,
        material_cache: &mut HashMap<ResourceHandle<MaterialInstance>, MaterialRenderData>,
        resource_manager: &mut ResourceManager,
        material_instance_handle: &Option<ResourceHandle<MaterialInstance>>,
    ) -> Result<MaterialRenderData, ResourceError> {
        if let Some(material_instance_handle) = material_instance_handle {
            match material_cache.entry(*material_instance_handle) {
                Entry::Occupied(e) => Ok(e.get().clone()),
                Entry::Vacant(e) => {
                    let material = MaterialSystem::get_material_data(
                        ctx,
                        cache,
                        resource_manager,
                        *material_instance_handle,
                    )?;

                    Ok(e.insert(material).clone())
                }
            }
        } else {
            Ok(MaterialRenderData::default())
        }
    }

    pub fn add_model(
        &mut self,
        _ctx: &mut GfxContext,
        model: Arc<Model>,
        transform: Transform,
        bounding_box: Option<BoundingBox>,
        flags: RenderFlags,
    ) -> Result<(), ResourceError> {
        tracing::debug!(target: logger::RENDER, "Add model: {} to render list", model.name());

        if let Some(bounding_box) = bounding_box
            && self.generate_bounds
        {
            self.add_bounds(bounding_box);
        }

        self.items.push(RenderBatchItem {
            model: model.clone(),
            transform,
            flags,
        });

        Ok(())
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn add_bounds(&mut self, bounding_box: BoundingBox) {
        tracing::debug!(target: logger::RENDER, "Add bounding box");

        let (left, bottom, back) = bounding_box.bottom_left().into();
        let (right, top, front) = bounding_box.top_right().into();

        let v = [
            [left, top, front],
            [right, top, front],
            [left, bottom, front],
            [right, bottom, front],
            [left, top, back],
            [right, top, back],
            [left, bottom, back],
            [right, bottom, back],
        ];

        const VI: [u32; 36] = [
            2, 3, 1, 2, 1, 0, // F
            7, 6, 4, 7, 4, 5, // B
            6, 2, 0, 6, 0, 4, // L
            3, 7, 5, 3, 5, 1, // R
            0, 1, 5, 0, 5, 4, // U
            6, 7, 3, 6, 3, 2, // D
        ];

        tracing::trace!(target: logger::RENDER, "Bounding box mesh={:?}", &v);

        let builder = match self.bounding_geometry.take() {
            Some(builder) => builder,
            None => ShapeBuilder::new("bounding").geometry_only(),
        };

        let vertices: Vec<_> = v
            .iter()
            .map(|&pos| VertexData::builder().position(pos.into()).build())
            .collect();

        self.bounding_geometry = Some(builder.add_vertices(&vertices, &VI));
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn add_camera_data(
        &mut self,
        camera: &Camera,
        camera_transform: Transform,
        light: &Light,
        light_transform: Transform,
    ) {
        self.camera = camera.clone();
        self.camera_transform = camera_transform;
        self.lights.clear();
        self.lights.push((light.clone(), light_transform));
    }

    pub fn add_extent_data(&mut self, extent: ImageExtent2D) {
        self.extent = extent;
    }

    pub fn scene_data(&'_ self) -> SceneData<'_> {
        let default_light = &self.lights.first();

        SceneData {
            camera: &self.camera,
            camera_transform: &self.camera_transform,
            light: default_light.map(|l| &l.0),
            light_transform: default_light.map(|l| &l.1),
            extent: self.extent,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn sort(&mut self) {
        self.render_list.sort_unstable();
    }

    #[cfg(debug_assertions)]
    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn validate(&mut self, ctx: &mut GfxContext) {
        for obj in &self.render_list {
            if let Some(pipeline) = obj.material.pipeline {
                let descriptors = ctx.get_pipeline_descriptor_types(pipeline);
                for descriptor_type in descriptors {
                    let descriptor_layout =
                        ctx.get_pipeline_descriptor_layout(pipeline, &descriptor_type);
                    tracing::trace!(target: logger::RENDER, "Render object: {}, descriptor layout: {:#?}", &obj.model, descriptor_layout);
                }

                let vertex_attributes = ctx.get_pipeline_vertex_attributes(pipeline);
                debug_assert_eq!(
                    vertex_attributes, obj.vertex_attribute,
                    "Invalid vertex layout for {}",
                    obj.model
                );
            }
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub(crate) fn finish(&mut self, ctx: &mut GfxContext, cache: &mut RenderCache) {
        let bb = self.bounding_geometry.take();

        if let Some(bb) = bb {
            let bb = bb.build();

            let mesh = RenderMeshBuilder::new("box")
                .with_geometry(bb)
                .transient(true)
                .build();

            let model = RenderModelBuilder::new("box").with_mesh(mesh).build();

            self.add_model(ctx, model, Transform::IDENTITY, None, RenderFlags::BOUNDS)
                .expect("Add bounding box");
        } else {
            tracing::debug!(target: logger::RENDER, "No bounding box");
        }

        {
            let mut resource_manager = resource_manager().lock();

            for item in self.items.drain(..) {
                for (mesh, material_instance_handle) in &item.model.meshes {
                    let material = Self::get_material(
                        ctx,
                        cache,
                        &mut self.material_cache,
                        &mut resource_manager,
                        material_instance_handle,
                    );

                    let mesh_state = cache.mesh.get(ctx, resource_manager.stores(), *mesh);

                    let material = match material {
                        Ok(material) => material,
                        Err(ResourceError::ResourceNotReady) => continue,
                        Err(err) => {
                            tracing::warn!(target: logger::RESOURCES, "Material loading failed: {}", err);
                            continue;
                        }
                    };

                    let (mesh_data, mesh_properties) = match mesh_state.loaded() {
                        Ok(val) => val,
                        Err(ResourceError::ResourceNotReady) => continue,
                        Err(err) => {
                            tracing::warn!(target: logger::RESOURCES, "Mesh loading failed: {}", err);
                            continue;
                        }
                    };

                    let render_flags = item.flags.union(material.material_render_flags);

                    if material.pipeline.is_none() {
                        tracing::debug!("No material for model {}", item.model.name());
                    }

                    tracing::debug!(target: logger::RENDER, "Add mesh: {} to render list [{:?}]", item.model.name(), render_flags);

                    let render_object = RenderObject {
                        model: item.model.name.clone(),
                        transform: item.transform,
                        vertex_buffer: mesh_data.vertex_view,
                        index_buffer: mesh_data.index_view,
                        index_len: mesh_properties.index_len,
                        vertex_attribute: mesh_properties.vertex_attributes,
                        material,
                        render_flags,
                        layer: mesh_properties.layer,
                    };

                    self.render_list.push(render_object);
                }
            }
        }

        #[cfg(debug_assertions)]
        self.validate(ctx);

        self.sort();

        tracing::debug!(target: logger::RENDER, "Flush resource loaders");
        {
            let mut resource_manager = resource_manager().lock();
            resource_manager.flush::<Pipeline, GfxContext>();
            resource_manager.flush::<Material, GfxContext>();
            resource_manager.flush::<MaterialInstance, GfxContext>();
            cache.flush(ctx);
        }

        tracing::debug!(target: logger::RENDER, "<<< Finish render batch");
    }
}

impl Default for RenderBatch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use tracing::Level;
    use tracing_subscriber::{EnvFilter, FmtSubscriber, fmt::format::FmtSpan};

    use gobs_core::{
        Color, ConfigWriter as _, GobsConfig, Transform, config_service, logger,
        utils::timer::Timer,
    };
    use gobs_graphics::Shapes;
    use gobs_render_hal::{GfxContext, RenderHalConfig};
    use gobs_resource::{SharedResourceManager, resource_manager_service};
    use gobs_vulkan::hal::VulkanHAL;

    use crate::{
        RenderBatch, RenderConfig, RenderMeshBuilder, RenderModelBuilder,
        data::RenderFlags,
        renderer::RenderCache,
        resources::{
            Material, MaterialInstance, MaterialInstanceLoader, MaterialLoader, Pipeline,
            PipelineLoader,
        },
    };

    fn setup() {
        let sub = FmtSubscriber::builder()
            .with_max_level(Level::INFO)
            .with_span_events(FmtSpan::CLOSE)
            .with_env_filter(EnvFilter::from_default_env())
            .finish();
        tracing::subscriber::set_global_default(sub).unwrap_or_default();
    }

    #[test]
    fn test_sort() {
        setup();

        let span = tracing::trace_span!(target: logger::PROFILE, "sort").entered();

        let config = GobsConfig::default();
        config.register::<RenderConfig>();
        config.register::<RenderHalConfig>();
        config_service().init_local(config);

        let mut ctx = VulkanHAL::create_hal("test", None, false);

        let resource_manager = SharedResourceManager::new(ctx.frames_in_flight());
        {
            let mut resource_manager = resource_manager.lock();
            let pipeline_loader = PipelineLoader::new();
            resource_manager.register_resource::<Pipeline, GfxContext>(pipeline_loader);
            let material_loader = MaterialLoader::new();
            resource_manager.register_resource::<Material, GfxContext>(material_loader);
            let material_instance_loader = MaterialInstanceLoader::new();
            resource_manager
                .register_resource::<MaterialInstance, GfxContext>(material_instance_loader);
        }

        resource_manager_service().init_local(resource_manager);

        let mesh = RenderMeshBuilder::new("triangle")
            .with_geometry(Shapes::triangle(
                &[Color::RED, Color::GREEN, Color::BLUE],
                1.,
            ))
            .build();
        let triangle = RenderModelBuilder::new("triangle").with_mesh(mesh).build();

        let mut cache = RenderCache::new(ctx.as_mut());

        let mut batch = RenderBatch::new();

        let mut timer = Timer::new();

        {
            for _ in 0..30000 {
                let _ = batch.add_model(
                    ctx.as_mut(),
                    triangle.clone(),
                    Transform::IDENTITY,
                    None,
                    RenderFlags::empty(),
                );
            }
        }

        batch.finish(ctx.as_mut(), &mut cache);
        batch.sort();

        span.exit();

        tracing::trace!(target: logger::PROFILE, "sort: {}", 1000. * timer.delta());
    }
}
