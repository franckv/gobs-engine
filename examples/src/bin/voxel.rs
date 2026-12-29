use std::{collections::HashMap, marker::PhantomData, sync::Arc};

use gobs::{
    core::{Color, Input, Key, Transform, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    graphics::{Camera, Light, Shapes},
    render::{MaterialInstance, Model, RenderFlags, Snapshot},
    resource::ResourceHandle,
    scene::voxel::{chunk::Chunks, map::VoxelFace, ray::RayCast as _},
};

use examples::InputManager;

#[expect(unused)]
#[derive(Clone, Copy, Debug)]
struct VoxelData {
    block_type: u32,
}

struct World<Context: GobsContext> {
    camera: Camera,
    camera_transform: Transform,
    light: Light,
    voxels: Chunks<VoxelData>,
    material: ResourceHandle<MaterialInstance>,
    meshes: HashMap<[i32; 3], Arc<Model>>,
    selection: Arc<Model>,
    marker: PhantomData<Context>,
}

impl<Context: GobsContext> World<Context> {
    async fn new(ctx: &mut Context) -> Result<Self, AppError> {
        let extent = ctx.extent();

        let yawn: f32 = 45.;
        let pitch: f32 = -25.;

        let camera = Camera::perspective(
            extent.width as f32 / extent.height as f32,
            60_f32.to_radians(),
            0.1,
            100.,
            yawn.to_radians(),
            pitch.to_radians(),
        );

        let light = Light::new(Color::WHITE);

        let material = Self::create_color_material(ctx).await?;

        let selection = Self::create_selection_model(ctx)?;

        Ok(Self {
            camera,
            camera_transform: Transform::from_translation([-17., 27., 48.].into()),
            light,
            voxels: Chunks::new(3),
            material,
            meshes: HashMap::new(),
            selection,
            marker: PhantomData,
        })
    }

    async fn create_color_material(
        ctx: &mut Context,
    ) -> Result<ResourceHandle<MaterialInstance>, AppError> {
        ctx.load_material("materials.ron").await?;

        let material_name = "color.light";
        Ok(ctx
            .new_material(material_name)
            .from_base(material_name)
            .build()?)
    }

    fn create_selection_model(ctx: &mut Context) -> Result<Arc<Model>, AppError> {
        let material_name = "color.light";
        let material = ctx
            .new_material(material_name)
            .from_base(material_name)
            .build()?;

        let mesh = ctx
            .new_mesh("selection")
            .with_geometry(Shapes::cube(&[Color::YELLOW], 1.01))
            .for_material(material)
            .build();

        Ok(ctx
            .new_model("selection")
            .with_mesh(mesh)
            .with_material(material)
            .build())
    }

    fn extract(&self, snapshot: &mut Snapshot) {
        for (pos, mesh) in &self.meshes {
            let chunk_size = self.voxels.chunk_size() as f32;

            let offset = [
                pos[0] as f32 * chunk_size,
                pos[1] as f32 * chunk_size,
                pos[2] as f32 * chunk_size,
            ];

            let id = Snapshot::get_id(pos);

            snapshot.add_model(
                id,
                mesh.clone(),
                Transform::from_translation(offset.into()),
                Some(mesh.bounding_box),
                RenderFlags::empty(),
            );
        }

        let origin = self.camera_transform.translation();
        let dir = self.camera.dir();

        if let Some(hit) = self.voxels.raycast(origin.into(), dir.into(), 50.) {
            let transform = Transform::from_translation(
                [hit.pos[0] as f32, hit.pos[1] as f32, hit.pos[2] as f32].into(),
            );

            snapshot.add_model(
                Snapshot::get_id(hit.pos),
                self.selection.clone(),
                transform,
                None,
                RenderFlags::empty(),
            );
        }

        let light_transform = Transform::from_translation(-self.camera.dir());

        snapshot.add_light(self.light.clone(), light_transform);
        snapshot.set_camera(self.camera.clone(), self.camera_transform);
    }
}

struct App<Context: GobsContext> {
    world: World<Context>,
    input: InputManager,
}

impl<Context: GobsContext> GobsGame for App<Context> {
    type Context = Context;

    async fn create(ctx: &mut Context) -> Result<Self, AppError> {
        Ok(App {
            world: World::new(ctx).await?,
            input: InputManager::new(),
        })
    }

    async fn start(&mut self, _ctx: &mut Context) {
        self.load_plane();
        self.load_sphere();
    }

    fn update(&mut self, ctx: &mut Context, delta: f32) {
        self.input.update(delta);

        if self.input.process_updates {
            self.input.controller.update_camera(
                &mut self.world.camera,
                &mut self.world.camera_transform,
                delta,
            );

            let camera_position = self.world.camera_transform.translation();
            self.world.voxels.reveal(camera_position.into());

            // ctx.lock_mouse(self.input.controller.lock_mouse());

            let chunk_positions: Vec<[i32; 3]> = self.world.voxels.chunks().collect();

            let mut count = 0;
            for pos in &chunk_positions {
                if let Some(chunk) = self.world.voxels.get_chunk_mut(*pos)
                    && chunk.is_dirty()
                {
                    let geometry =
                        chunk.meshify_solid(&[Color::RED, Color::BLUE], |_data, face| match face {
                            VoxelFace::Up => 0,
                            VoxelFace::Down => 0,
                            VoxelFace::Left => 1,
                            VoxelFace::Right => 1,
                            VoxelFace::Front => 1,
                            VoxelFace::Back => 1,
                        });

                    let mesh = ctx
                        .new_mesh("voxel")
                        .with_geometry(geometry)
                        .for_material(self.world.material)
                        .build();

                    let model = ctx
                        .new_model("voxel")
                        .with_mesh(mesh)
                        .with_material(self.world.material)
                        .build();

                    self.world.meshes.insert(*pos, model);
                    count += 1;
                }
            }

            if count > 0 {
                tracing::info!(target: logger::APP, "{} meshes added", count);
            }
        }
    }

    fn extract(&self, _ctx: &Self::Context, snapshot: &mut Snapshot) {
        self.world.extract(snapshot);
    }

    fn input(&mut self, ctx: &mut Context, input: Input) {
        self.input.input(ctx, input, false);

        if let Input::KeyPressed(key) = input
            && key == Key::I
        {
            tracing::info!(target: logger::APP, "Camera: {} ({:?})", self.world.camera, self.world.camera_transform)
        }
    }

    fn resize(&mut self, ctx: &mut Context) {
        let (width, height) = ctx.extent().into();
        self.world.camera.resize(width, height);
    }

    fn close(&mut self, _ctx: &mut Context) {
        tracing::info!(target: logger::APP, "Closed");
    }
}

impl<Context: GobsContext> App<Context> {
    fn load_plane(&mut self) {
        for z in 0..32 {
            for x in 0..32 {
                self.world
                    .voxels
                    .insert(VoxelData { block_type: 0 }, [x, 0, z]);
            }
        }
    }

    fn load_sphere(&mut self) {
        let radius: i64 = 8;
        let diameter = 2 * radius;

        for z in 0..diameter {
            for y in 0..diameter {
                for x in 0..diameter {
                    let d = (x - radius).pow(2) + (y - radius).pow(2) + (z - radius).pow(2);
                    if d.isqrt() < radius {
                        self.world
                            .voxels
                            .insert(VoxelData { block_type: 1 }, [x + radius, y + 5, z + radius]);
                    }
                }
            }
        }
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("Voxel", examples::WIDTH, examples::HEIGHT).run();
}
