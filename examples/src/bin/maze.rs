use glam::{Quat, Vec3};

use gobs::{
    core::{Color, Input, Transform, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    graphics::Shapes,
    render::Snapshot,
    resource::{ResourceError, load},
    scene::{components::NodeValue, scene::Scene},
};

use examples::{InputManager, Ui};

struct App<Context>
where
    Context: GobsContext,
{
    scene: Scene,
    ui: Ui<Context>,
    input: InputManager,
}

impl<Context: GobsContext> GobsGame for App<Context> {
    type Context = Context;

    async fn create(ctx: &mut Context) -> Result<Self, AppError> {
        let scene = ctx
            .new_scene()
            .with_perspective_camera(ctx.extent(), 0., -50., [0., 25., 25.])
            .with_light(Color::WHITE, [0., 40., -40.])
            .build();

        Ok(App {
            scene,
            ui: Ui::new(),
            input: InputManager::new(),
        })
    }

    async fn start(&mut self, ctx: &mut Context) {
        self.init(ctx).await.expect("init");
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn update(&mut self, ctx: &mut Context, delta: f32) {
        self.input.update(delta);

        if self.input.process_updates {
            let angular_speed = 10.;

            self.scene.update_light(|transform, _| {
                let translation =
                    Quat::from_axis_angle(Vec3::Y, (angular_speed * delta).to_radians())
                        * transform.translation();

                transform.set_translation(translation);

                true
            });

            self.scene.update_camera(|transform, camera| {
                self.input
                    .controller
                    .update_camera(camera, transform, delta)
            });
        }

        self.ui
            .draw(ctx, &mut self.scene, delta, self.input.draw_ui);

        self.scene.update(delta);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn extract(&self, _ctx: &Self::Context, snapshot: &mut Snapshot) {
        self.scene.extract(snapshot);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn input(&mut self, ctx: &mut Context, input: Input) {
        self.input.input(ctx, input, self.ui.ui_hovered);
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    fn resize(&mut self, ctx: &mut Context) {
        let (width, height) = ctx.extent().into();
        self.scene.resize(width, height);
    }

    fn close(&mut self, _ctx: &mut Context) {
        tracing::info!(target: logger::APP, "Closed");
    }
}

impl<Context: GobsContext> App<Context> {
    async fn init(&mut self, ctx: &mut Context) -> Result<(), AppError> {
        self.load_scene(ctx).await
    }

    async fn load_scene(&mut self, ctx: &mut Context) -> Result<(), AppError> {
        tracing::info!(target: logger::APP, "Load scene");

        ctx.load_material("materials.ron").await?;

        let texture_name = "Atlas Diffuse";
        let diffuse_texture = ctx
            .new_texture(texture_name)
            .diffuse_atlas(
                examples::ATLAS,
                examples::DIFFUSE_FORMAT,
                examples::ATLAS_COLS,
            )
            .build()?;

        let texture_name = "Atlas Normal";
        let normal_texture = ctx
            .new_texture(texture_name)
            .normal_atlas(
                examples::ATLAS_N,
                examples::NORMAL_FORMAT,
                examples::ATLAS_COLS,
            )
            .build()?;

        let material_name = "normal.array";
        let material = ctx
            .new_material("atlas")
            .from_base(material_name)
            .with_textures(&[diffuse_texture, normal_texture])
            .build()?;

        let wall_mesh = ctx
            .new_mesh("wall")
            .with_geometry(Shapes::cubemap(
                examples::ATLAS_COLS,
                examples::ATLAS_ROWS,
                &[1],
                1.,
            ))
            .for_material(material)
            .build();

        let wall = ctx
            .new_model("wall")
            .with_mesh(wall_mesh)
            .with_material(material)
            .build();

        let floor_mesh = ctx
            .new_mesh("floor")
            .with_geometry(Shapes::cubemap(
                examples::ATLAS_COLS,
                examples::ATLAS_ROWS,
                &[2, 2, 2, 2, 3, 0],
                1.,
            ))
            .for_material(material)
            .build();

        let floor = ctx
            .new_model("floor")
            .with_mesh(floor_mesh)
            .with_material(material)
            .build();

        let offset = 16.;

        let (mut i, mut j) = (0., 0.);

        let rotation = Quat::from_axis_angle(Vec3::Z, 0.);

        let wall_node = self
            .scene
            .graph
            .insert(self.scene.graph.root, NodeValue::None, Transform::IDENTITY)
            .ok_or(ResourceError::InvalidData)?;

        let floor_node = self
            .scene
            .graph
            .insert(
                self.scene.graph.root,
                NodeValue::None,
                Transform::from_translation(-examples::TILE_SIZE * Vec3::Y),
            )
            .ok_or(ResourceError::InvalidData)?;

        let map = load::load_string(examples::MAP, load::AssetType::DATA).await?;

        for c in map.chars() {
            match c {
                'w' => {
                    i += examples::TILE_SIZE;
                    let position = Vec3 {
                        x: i - offset,
                        y: 0.,
                        z: j - offset,
                    };

                    let transform = Transform::new(position, rotation, Vec3::splat(1.));
                    self.scene
                        .graph
                        .insert(wall_node, NodeValue::Model(wall.clone()), transform);

                    self.scene
                        .graph
                        .insert(floor_node, NodeValue::Model(floor.clone()), transform);
                }
                '@' => {
                    i += examples::TILE_SIZE;
                    let position = Vec3 {
                        x: i - offset,
                        y: 0.,
                        z: j - offset,
                    };

                    let transform = Transform::new(position, rotation, Vec3::splat(1.));
                    self.scene
                        .graph
                        .insert(floor_node, NodeValue::Model(floor.clone()), transform);
                }
                '.' => {
                    i += examples::TILE_SIZE;
                    let position = Vec3 {
                        x: i - offset,
                        y: 0.,
                        z: j - offset,
                    };

                    let transform = Transform::new(position, rotation, Vec3::splat(1.));
                    self.scene
                        .graph
                        .insert(floor_node, NodeValue::Model(floor.clone()), transform);
                }
                '\n' => {
                    j += examples::TILE_SIZE;
                    i = 0.;
                }
                _ => (),
            }
        }

        Ok(())
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("Maze", examples::WIDTH, examples::HEIGHT).run();
}
