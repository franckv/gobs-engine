use glam::Vec3;
use slotmap::Key;

use gobs_core::Transform;
use gobs_graphics::{Camera, Light};
use gobs_render::{RenderFlags, Snapshot};

use crate::{
    components::{NodeId, NodeValue},
    graph::scenegraph::SceneGraph,
};

pub struct Scene {
    pub graph: SceneGraph,
    pub camera: NodeId,
    pub light: NodeId,
}

impl Scene {
    pub fn new(camera: Camera, camera_position: Vec3, light: Light, light_position: Vec3) -> Self {
        let mut graph = SceneGraph::new();

        let camera = graph
            .insert(
                graph.root,
                NodeValue::Camera(camera),
                Transform::from_translation(camera_position),
            )
            .expect("Cannot insert camera");

        let light = graph
            .insert(
                graph.root,
                NodeValue::Light(light),
                Transform::from_translation(light_position),
            )
            .expect("Cannot insert light");

        Scene {
            graph,
            camera,
            light,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update(&mut self, _delta: f32) {
        self.graph.update_nodes();
    }

    pub fn camera(&self) -> (Transform, &Camera) {
        if let Some(node) = self.graph.get(self.camera)
            && let NodeValue::Camera(camera) = &node.base.value
        {
            return (*node.global_transform(), camera);
        }

        unreachable!()
    }

    pub fn update_camera<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut Transform, &mut Camera) -> bool,
    {
        self.graph.update(self.camera, |node| {
            if let NodeValue::Camera(ref mut camera) = node.base.value {
                f(&mut node.transform, camera)
            } else {
                false
            }
        });
    }

    pub fn light(&self) -> (Transform, &Light) {
        if let Some(node) = self.graph.get(self.light)
            && let NodeValue::Light(light) = &node.base.value
        {
            return (*node.global_transform(), light);
        }

        unreachable!();
    }

    pub fn update_light<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut Transform, &mut Light) -> bool,
    {
        self.graph.update(self.light, |node| {
            if let NodeValue::Light(ref mut light) = node.base.value {
                f(&mut node.transform, light)
            } else {
                false
            }
        });
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.update_camera(|_, camera| {
            camera.resize(width, height);
            false
        });
    }

    pub fn select_node(&self, _x: f32, _y: f32) -> Option<NodeId> {
        None
    }

    pub fn extract(&self, snapshot: &mut Snapshot) {
        let render_flags = RenderFlags::empty();

        self.graph.visit(self.graph.root, &mut |node| {
            if let NodeValue::Model(model) = node.value() {
                let mut render_flags = render_flags;

                if node.base.selected {
                    render_flags |= RenderFlags::SELECTED;
                }

                let transform = *node.global_transform();
                let bounding_box = node.bounding.bounding_box;

                snapshot.add_model(
                    node.base.id.data().as_ffi(),
                    model.clone(),
                    transform,
                    Some(bounding_box),
                    render_flags,
                );
            }
        });

        let (light_transform, light) = self.light();
        snapshot.add_light(light.clone(), light_transform);

        let (camera_transform, camera) = self.camera();
        snapshot.set_camera(camera.clone(), camera_transform);
    }
}
