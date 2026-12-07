use std::{fmt::Debug, sync::Arc};

use gobs_assets::gltf_load;
use gobs_core::{GobsConfig, ImageExtent2D, logger};
use gobs_egui::UIRenderer;
use gobs_render::{
    MaterialInstance, MaterialsConfig, Mesh, RenderMaterialBuilder, RenderMeshBuilder,
    RenderModelBuilder, RenderTextureBuilder, Texture,
};
use gobs_resource::{ResourceHandle, SharedResourceManager, load};
use gobs_scene::{SceneBuilder, graph::scenegraph::SceneGraph};

#[derive(Clone, Debug)]
pub struct AppInfo {
    pub name: String,
}

#[allow(async_fn_in_trait)]
pub trait GobsContext {
    fn new(
        name: &str,
        config: GobsConfig,
        resource_manager: SharedResourceManager,
        ui: UIRenderer,
    ) -> Self;

    fn config(&self) -> GobsConfig;
    fn ui(&self) -> &UIRenderer;
    fn ui_mut(&mut self) -> &mut UIRenderer;
    fn info(&self) -> Arc<AppInfo>;
    fn resource_manager(&self) -> SharedResourceManager;

    fn extent(&self) -> ImageExtent2D;
    fn set_extent(&mut self, extent: ImageExtent2D);
    fn frame_number(&self) -> usize;
    fn set_frame_number(&mut self, frame_number: usize);
    fn tick(&self) -> usize;
    fn set_tick(&mut self, tick: usize);

    fn new_scene(&self) -> SceneBuilder;

    fn new_model<'a>(&'a mut self, name: &'a str) -> RenderModelBuilder<'a>;
    fn new_material<'a>(&'a mut self, name: &'a str) -> RenderMaterialBuilder<'a>;
    fn new_mesh<'a>(&'a mut self, name: &'a str) -> RenderMeshBuilder<'a>;
    fn new_texture<'a>(&'a mut self, name: &'a str) -> RenderTextureBuilder<'a>;
    fn free_material(&mut self, material: ResourceHandle<MaterialInstance>, delete_textures: bool);
    fn free_mesh(&mut self, mesh: ResourceHandle<Mesh>);
    fn free_texture(&mut self, mesh: ResourceHandle<Texture>);

    async fn load_material(&mut self, filename: &str);
    fn load_gltf(&mut self, filename: &str) -> SceneGraph;
}

pub struct GameContext {
    app_info: Arc<AppInfo>,
    config: GobsConfig,
    ui: UIRenderer,
    extent: ImageExtent2D,
    frame_number: usize,
    tick: usize,
    resource_manager: SharedResourceManager,
}

impl GobsContext for GameContext {
    fn new(
        name: &str,
        config: GobsConfig,
        resource_manager: SharedResourceManager,
        ui: UIRenderer,
    ) -> Self {
        Self {
            app_info: Arc::new(AppInfo {
                name: name.to_string(),
            }),
            config,
            ui,
            extent: ImageExtent2D::default(),
            frame_number: 0,
            tick: 0,
            resource_manager,
        }
    }

    // fn get_attachment(&self, label: &str) -> Option<Handle> {
    //     Some(self.renderer.graph.resource_manager.image(label))
    // }

    // fn draw_ui<F>(&mut self, delta: f32, mut callback: F)
    // where
    //     F: FnMut(&mut egui::Ui, &AppInfo, &mut ResourceManager, &mut Renderer),
    // {
    //     self.ui.draw_ui(delta, |ui| {
    //         callback(
    //             ui,
    //             &self.app_info,
    //             &mut self.resource_manager.lock(),
    //             &mut self.renderer,
    //         )
    //     });
    // }

    fn config(&self) -> GobsConfig {
        self.config.clone()
    }

    fn ui(&self) -> &UIRenderer {
        &self.ui
    }

    fn ui_mut(&mut self) -> &mut UIRenderer {
        &mut self.ui
    }

    fn info(&self) -> Arc<AppInfo> {
        self.app_info.clone()
    }

    fn resource_manager(&self) -> SharedResourceManager {
        self.resource_manager.clone()
    }

    fn extent(&self) -> ImageExtent2D {
        self.extent
    }

    fn set_extent(&mut self, extent: ImageExtent2D) {
        self.extent = extent;
    }

    fn frame_number(&self) -> usize {
        self.frame_number
    }

    fn set_frame_number(&mut self, frame_number: usize) {
        self.frame_number = frame_number
    }

    fn tick(&self) -> usize {
        self.tick
    }

    fn set_tick(&mut self, tick: usize) {
        self.tick = tick
    }

    fn new_scene(&self) -> SceneBuilder {
        SceneBuilder::new()
    }

    fn new_model<'a>(&'a mut self, name: &'a str) -> RenderModelBuilder<'a> {
        RenderModelBuilder::new(self.resource_manager.clone(), name)
    }

    fn new_material<'a>(&'a mut self, name: &'a str) -> RenderMaterialBuilder<'a> {
        RenderMaterialBuilder::new(self.resource_manager.clone(), name)
    }

    fn new_mesh<'a>(&'a mut self, name: &'a str) -> RenderMeshBuilder<'a> {
        RenderMeshBuilder::new(self.resource_manager.clone(), name)
    }

    fn new_texture<'a>(&'a mut self, name: &'a str) -> RenderTextureBuilder<'a> {
        RenderTextureBuilder::new(self.resource_manager.clone(), name)
    }

    fn free_material(
        &mut self,
        material_handle: ResourceHandle<MaterialInstance>,
        delete_textures: bool,
    ) {
        let resource_manager = &mut self.resource_manager.lock();

        if let Ok(material) = resource_manager.get(&material_handle) {
            if delete_textures {
                let textures = material.properties.textures.clone();

                for texture in textures {
                    resource_manager.schedule_removal(&texture);
                }
            }
            resource_manager.schedule_removal(&material_handle);
        }
    }

    fn free_mesh(&mut self, mesh: ResourceHandle<Mesh>) {
        self.resource_manager.lock().schedule_removal(&mesh);
    }

    fn free_texture(&mut self, texture: ResourceHandle<Texture>) {
        self.resource_manager.lock().schedule_removal(&texture);
    }

    async fn load_material(&mut self, filename: &str) {
        MaterialsConfig::load_resources(
            self.config.clone(),
            filename,
            &mut self.resource_manager.lock(),
        )
        .await;
    }

    fn load_gltf(&mut self, filename: &str) -> SceneGraph {
        let filename = load::get_asset_dir(filename, load::AssetType::MODEL).unwrap();
        let mut gltf_loader =
            gltf_load::GLTFLoader::new(self.config.clone(), self.resource_manager.clone()).unwrap();

        gltf_loader
            .load(self.config(), filename)
            .expect("Load gltf");

        gltf_loader.scene
    }
}

impl Drop for GameContext {
    fn drop(&mut self) {
        tracing::debug!(target: logger::MEMORY, "Drop context");
    }
}
