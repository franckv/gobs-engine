use std::{marker::PhantomData, sync::Arc};

use egui::{ColorImage, TextureHandle};
use egui_extras::{Column, TableBody, TableBuilder};
use glam::Vec3;

use gobs::{
    core::{Transform, logger},
    game::{AppInfo, GobsContext},
    render::{Material, MaterialInstance, Mesh, Pipeline, Renderer, Texture, TextureLoader},
    resource::{ResourceHandle, ResourceProperties, ResourceType, resource_manager, store},
    scene::{
        components::{NodeId, NodeValue},
        graph::{node::Node, scenegraph::SceneGraph},
        scene::Scene,
    },
};

pub struct Ui<C> {
    show_resources: bool,
    show_texture: bool,
    pub ui_hovered: bool,
    texture_view: Option<TextureHandle>,
    selected_node: NodeId,
    selected_texture: Option<ResourceHandle<Texture>>,
    selected_mesh: (
        Option<ResourceHandle<Mesh>>,
        Option<ResourceHandle<MaterialInstance>>,
    ),
    context: PhantomData<C>,
}

#[expect(unused)]
impl<C> Ui<C>
where
    C: GobsContext,
{
    pub fn new() -> Self {
        Self {
            show_resources: false,
            show_texture: false,
            ui_hovered: false,
            texture_view: None,
            selected_node: NodeId::default(),
            selected_texture: None,
            selected_mesh: (None, None),
            context: PhantomData,
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn draw(&mut self, ctx: &mut C, scene: &mut Scene, delta: f32, visible: bool) {
        let info = ctx.info().clone();

        ctx.ui_mut().update(delta, |ui| {
            if visible {
                self.draw_ui(ui, info.clone(), scene);
            }
        });
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_ui(&mut self, ui: &mut egui::Ui, info: Arc<AppInfo>, scene: &mut Scene) {
        let s = ui.style_mut();
        for id in s.text_styles.values_mut() {
            id.size = 24.;
        }

        egui::Panel::left("left").show(ui, |ui| {
            ui.heading(&info.name);

            self.show_resources(ui);

            // self.draw_general(ui, renderer, scene);

            self.show_texture(ui);

            ui.separator();

            self.draw_graph(ui, &mut scene.graph);

            ui.separator();

            self.draw_camera(ui, scene);

            ui.separator();
        });

        if self.selected_node != NodeId::default() {
            egui::Panel::right("right").show(ui, |ui| {
                self.draw_properties(ui, &mut scene.graph);
                ui.separator();
            });
        }

        self.ui_hovered = ui.egui_wants_pointer_input();
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn show_resources(&mut self, ui: &mut egui::Ui) {
        if ui.button("Show resources").clicked() {
            self.show_resources = true;
        }

        let mut show_resources = self.show_resources;

        egui::Window::new("Resources")
            .open(&mut show_resources)
            .show(ui, |ui| {
                let s = ui.style_mut();
                for id in s.text_styles.values_mut() {
                    id.size = 24.;
                }

                egui::ScrollArea::vertical().show(ui, |ui| {
                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .auto_shrink(false)
                        .columns(Column::auto(), 4)
                        .column(Column::remainder())
                        .header(10., |mut headers| {
                            headers.col(|ui| {
                                ui.heading("resource type");
                            });
                            headers.col(|ui| {
                                ui.heading("resource name");
                            });
                            headers.col(|ui| {
                                ui.heading("resource id");
                            });
                            headers.col(|ui| {
                                ui.heading("lifetime");
                            });
                            headers.col(|ui| {
                                ui.heading("life");
                            });
                        })
                        .body(|mut body| {
                            self.show_resource::<Texture>(&mut body, "Textures");
                            self.show_resource2::<Pipeline>(&mut body, "Pipelines");
                            self.show_resource2::<Material>(&mut body, "Materials");
                            self.show_resource2::<MaterialInstance>(
                                &mut body,
                                "Material instances",
                            );
                            self.show_resource::<Mesh>(&mut body, "Meshes");
                        });
                });
            });

        self.show_resources = show_resources;
    }

    fn show_resource<R: store::ResourceType + 'static>(
        &mut self,
        body: &mut TableBody,
        label: &str,
    ) {
        let resource_manager = resource_manager().lock();

        for resource in resource_manager.stores().values::<R>() {
            body.row(10., |mut row| {
                row.col(|ui| {
                    ui.label(format!("{:?}", label));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.name));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.handle.id));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.lifetime));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.life));
                });
            });
        }
    }

    fn show_resource2<R: ResourceType + 'static>(&mut self, body: &mut TableBody, label: &str) {
        let resource_manager = resource_manager().lock();

        for resource in resource_manager.values::<R>() {
            body.row(10., |mut row| {
                row.col(|ui| {
                    ui.label(format!("{:?}", label));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.properties.name()));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.handle.id));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.lifetime));
                });
                row.col(|ui| {
                    ui.label(format!("{:?}", resource.life));
                });
            });
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_general(&mut self, ui: &mut egui::Ui, renderer: &Renderer, scene: &mut Scene) {
        egui::CollapsingHeader::new("Settings")
            .default_open(true)
            .show(ui, |ui| {
                let extent = renderer.extent();

                ui.label(format!("Frame: {}", renderer.frame_number));
                ui.label(format!(
                    "Frame in flight: {}",
                    renderer.gfx.frames_in_flight()
                ));
                ui.label(format!("FPS: {}", renderer.fps()));
                ui.horizontal(|ui| {
                    ui.label("Screen");
                    ui.add(egui::Button::new(format!("{}", extent.width)));
                    ui.add(egui::Button::new(format!("{}", extent.height)));
                });

                let (camera_transform, camera) = scene.camera();

                let (mut x, mut y) = (0., 0.);
                ui.input(|input| {
                    if let Some(pos) = input.pointer.latest_pos() {
                        x = pos.x;
                        y = pos.y;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Mouse");
                    ui.add(egui::Button::new(format!("{x}")));
                    ui.add(egui::Button::new(format!("{y}")));
                });

                let pos = Vec3::new(x, y, 0.);
                let ndc = camera.screen_to_ndc(pos, extent.width as f32, extent.height as f32);
                ui.horizontal(|ui| {
                    ui.label("NDC");
                    ui.add(egui::Button::new(format!("{:.2}", ndc.x)));
                    ui.add(egui::Button::new(format!("{:.2}", ndc.y)));
                    ui.add(egui::Button::new(format!("{:.2}", ndc.z)));
                });

                let pos_world = camera.screen_to_world(
                    pos,
                    camera_transform,
                    extent.width as f32,
                    extent.height as f32,
                );
                ui.horizontal(|ui| {
                    ui.label("World");
                    ui.add(egui::Button::new(format!("{:.2}", pos_world.x)));
                    ui.add(egui::Button::new(format!("{:.2}", pos_world.y)));
                    ui.add(egui::Button::new(format!("{:.2}", pos_world.z)));
                    ui.add(egui::Button::new(format!("{:.2}", pos_world.w)));
                });
            });
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_graph(&mut self, ui: &mut egui::Ui, graph: &mut SceneGraph) {
        let old_selected = self.selected_node;
        egui::CollapsingHeader::new("Graph")
            .default_open(false)
            .show(ui, |ui| {
                egui::CollapsingHeader::new("scene")
                    .default_open(true)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            self.draw_node(ui, graph, graph.root);
                        });
                    });
            });

        if self.selected_node != old_selected {
            graph.set_selected(old_selected, false);
            graph.set_selected(self.selected_node, true);
            self.selected_mesh = (None, None);
            self.selected_texture = None;
        }
    }

    fn draw_node(&mut self, ui: &mut egui::Ui, graph: &SceneGraph, node_key: NodeId) {
        let Some(node) = graph.get(node_key) else {
            return;
        };
        let node_name = match &node.base.value {
            NodeValue::None => "None",
            NodeValue::Model(_model) => "Model",
            NodeValue::Camera(_camera) => "Camera",
            NodeValue::Light(_light) => "Light",
        };
        let has_children = !node.base.children.is_empty();

        if has_children {
            egui::collapsing_header::CollapsingState::load_with_default_open(
                ui.ctx(),
                ui.make_persistent_id(node.base.id),
                true,
            )
            .show_header(ui, |ui| {
                ui.selectable_value(&mut self.selected_node, node.base.id, node_name.to_string());
            })
            .body(|ui| {
                for child in &node.base.children {
                    self.draw_node(ui, graph, *child);
                }
            });
        } else {
            ui.selectable_value(&mut self.selected_node, node.base.id, node_name.to_string());
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_camera(&mut self, ui: &mut egui::Ui, scene: &Scene) {
        let (camera_transform, camera) = scene.camera();

        let mut translation = camera_transform.translation();
        let mut yaw = camera.yaw.to_degrees();
        let mut pitch = camera.pitch.to_degrees();

        egui::CollapsingHeader::new("Camera")
            .default_open(true)
            .show(ui, |ui| {
                ui.label("Position");
                ui.horizontal(|ui| {
                    ui.label("x: ");
                    ui.add(egui::DragValue::new(&mut translation.x));
                    ui.label("y: ");
                    ui.add(egui::DragValue::new(&mut translation.y));
                    ui.label("z: ");
                    ui.add(egui::DragValue::new(&mut translation.z));
                });
                ui.label("Orientation");
                ui.horizontal(|ui| {
                    ui.label("pitch: ");
                    ui.add(egui::DragValue::new(&mut pitch));
                    ui.label("yaw: ");
                    ui.add(egui::DragValue::new(&mut yaw));
                });
            });
    }

    const SPEED: f64 = 0.05;

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_transform(
        &mut self,
        ui: &mut egui::Ui,
        transform: &mut Transform,
        update: bool,
    ) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            let mut translation = transform.translation();
            ui.label("Translation");
            ui.label("x: ");
            changed |= ui
                .add(egui::DragValue::new(&mut translation.x).speed(Self::SPEED))
                .changed();
            ui.label("y: ");
            changed |= ui
                .add(egui::DragValue::new(&mut translation.y).speed(Self::SPEED))
                .changed();
            ui.label("z: ");
            changed |= ui
                .add(egui::DragValue::new(&mut translation.z).speed(Self::SPEED))
                .changed();
            if changed && update {
                transform.set_translation(translation);
            }
        });

        ui.horizontal(|ui| {
            let mut rotation = transform.rotation();
            ui.label("Rotation     ");
            ui.label("x: ");
            changed |= ui
                .add(egui::DragValue::new(&mut rotation.x).speed(Self::SPEED))
                .changed();
            ui.label("y: ");
            changed |= ui
                .add(egui::DragValue::new(&mut rotation.y).speed(Self::SPEED))
                .changed();
            ui.label("z: ");
            changed |= ui
                .add(egui::DragValue::new(&mut rotation.z).speed(Self::SPEED))
                .changed();
            ui.label("w: ");
            changed |= ui
                .add(egui::DragValue::new(&mut rotation.w).speed(Self::SPEED))
                .changed();
            if changed && update {
                transform.set_rotation(rotation);
            }
        });

        ui.horizontal(|ui| {
            let mut scaling = transform.scaling();
            ui.label("Scaling        ");
            ui.label("x: ");
            changed |= ui
                .add(egui::DragValue::new(&mut scaling.x).speed(Self::SPEED))
                .changed();
            ui.label("y: ");
            changed |= ui
                .add(egui::DragValue::new(&mut scaling.y).speed(Self::SPEED))
                .changed();
            ui.label("z: ");
            changed |= ui
                .add(egui::DragValue::new(&mut scaling.z).speed(Self::SPEED))
                .changed();
            if changed && update {
                transform.set_scaling(scaling);
            }
        });

        changed
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_local_properties(&mut self, ui: &mut egui::Ui, node: &mut Node) {
        egui::CollapsingHeader::new("Local")
            .default_open(true)
            .show(ui, |ui| {
                node.update_transform(|transform| self.draw_transform(ui, transform, true));

                ui.label("");
            });
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_global_properties(&mut self, ui: &mut egui::Ui, node: &mut Node) {
        egui::CollapsingHeader::new("Global")
            .default_open(true)
            .show(ui, |ui| {
                let global = node.global_transform();
                self.draw_transform(ui, &mut global.clone(), false);

                ui.label("");
            });
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_aabb(&mut self, ui: &mut egui::Ui, node: &mut Node) {
        egui::CollapsingHeader::new("AABB")
            .default_open(true)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("x min: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.x_min)
                            .speed(Self::SPEED),
                    );
                    ui.label("y min: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.y_min)
                            .speed(Self::SPEED),
                    );
                    ui.label("z min: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.z_min)
                            .speed(Self::SPEED),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("x max: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.x_max)
                            .speed(Self::SPEED),
                    );
                    ui.label("y max: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.y_max)
                            .speed(Self::SPEED),
                    );
                    ui.label("z max: ");
                    ui.add(
                        egui::DragValue::new(&mut node.bounding.bounding_box.z_max)
                            .speed(Self::SPEED),
                    );
                });
                ui.label("");
            });
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_mesh(&mut self, ui: &mut egui::Ui) {
        let resource_manager = resource_manager().lock();

        let (mesh, _) = &self.selected_mesh;

        if let Some(mesh) = mesh {
            let mesh_props = resource_manager
                .stores()
                .get(*mesh)
                .expect("Mesh not registered")
                .0;
            egui::CollapsingHeader::new("Mesh")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(format!("Name: {}", mesh_props.name));
                });
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn show_texture(&mut self, ui: &egui::Ui) {
        let mut show_texture = self.show_texture;

        let resource_manager = resource_manager().lock();

        egui::Window::new("Texture")
            .open(&mut show_texture)
            .show(ui, |ui| {
                if self.texture_view.is_none()
                    && let Some(texture) = self.selected_texture
                    && let Some((properties, _)) = resource_manager.stores().get(texture)
                {
                    let mut format = properties.format.clone();
                    match TextureLoader::get_bytes(&properties.path, &mut format) {
                        Ok(data) => {
                            let size = format.extent.into();
                            let img = ColorImage::from_rgba_unmultiplied(size, &data);
                            self.texture_view =
                                Some(ui.load_texture("texture-view", img, Default::default()));
                        }
                        Err(_) => {
                            tracing::warn!(
                                target: logger::UI,
                                "Cannot read texture: {}", properties.name
                            );
                        }
                    }
                }

                if let Some(texture) = &self.texture_view {
                    ui.image(texture);
                }
            });

        self.show_texture = show_texture;
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_material(&mut self, ui: &mut egui::Ui) {
        let resource_manager = resource_manager().lock();

        let (_, material) = &self.selected_mesh;
        if let Some(material) = material {
            let mat_instance_props = &resource_manager
                .get(material)
                .expect("Material instance not registered")
                .properties;
            let mat_props = &resource_manager
                .get(&mat_instance_props.material)
                .expect("Material not registered")
                .properties;

            egui::CollapsingHeader::new("Material")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(format!("Material instance: {}", mat_instance_props.name()));
                    ui.separator();
                    ui.label(format!("Material: {}", mat_props.name()));
                    ui.separator();
                    ui.label(format!("Transparent: {}", mat_props.blending_enabled));
                    ui.separator();
                    if !mat_instance_props.textures.is_empty() {
                        ui.label("Textures:");
                    }
                    for texture in &mat_instance_props.textures {
                        let texture_props = &resource_manager
                            .stores()
                            .get(*texture)
                            .expect("Texture not registered")
                            .0;

                        ui.label(format!("  Name: {}", texture_props.name));
                        ui.label(format!("  Id: {:?}", texture.id));
                        if ui.button("").clicked() {
                            self.show_texture = !self.show_texture;
                            self.selected_texture = Some(*texture);
                            self.texture_view = None;
                        }
                    }
                });
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_model(&mut self, ui: &mut egui::Ui, node: &mut Node) {
        if let NodeValue::Model(model) = &node.base.value {
            egui::CollapsingHeader::new("Model")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(format!("Name: {}", model.name()));
                    ui.label(format!("Id: {}", model.id));
                    ui.label(format!("# Meshes: {}", model.meshes.len()));
                    for (mesh, material) in &model.meshes {
                        ui.selectable_value(
                            &mut self.selected_mesh,
                            (Some(*mesh), *material),
                            format!("{:?}", mesh.id),
                        );
                    }
                    ui.label("");

                    if self.selected_mesh.0.is_some() {
                        self.draw_mesh(ui);
                        ui.label("");
                        self.draw_material(ui);
                        ui.label("");
                    }
                });
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn draw_properties(&mut self, ui: &mut egui::Ui, graph: &mut SceneGraph) {
        graph.update(self.selected_node, |node| {
            let node_name = match &node.base.value {
                NodeValue::None => "None",
                NodeValue::Model(_model) => "Model",
                NodeValue::Camera(_camera) => "Camera",
                NodeValue::Light(_light) => "Light",
            };

            egui::CollapsingHeader::new("Properties")
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(format!("Type: {}", node_name));

                    self.draw_local_properties(ui, node);
                    self.draw_global_properties(ui, node);
                    self.draw_aabb(ui, node);
                    self.draw_model(ui, node);

                    ui.checkbox(&mut node.base.enabled, "enabled");
                    ui.checkbox(&mut node.base.selected, "selected");

                    if !node.base.selected {
                        self.selected_node = NodeId::default();
                    }
                });

            true
        });
    }
}

impl<C> Default for Ui<C>
where
    C: GobsContext,
{
    fn default() -> Self {
        Self::new()
    }
}
