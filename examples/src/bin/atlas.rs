use glam::{Quat, Vec3};

use gobs::{
    core::{Color, Input, Transform, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    graphics::Shapes,
    render::Snapshot,
    scene::{components::NodeValue, scene::Scene},
};

use examples::{InputManager, Ui};

struct App<Context: GobsContext> {
    scene: Scene,
    ui: Ui<Context>,
    input: InputManager,
}

impl<Context: GobsContext> GobsGame for App<Context> {
    type Context = Context;

    async fn create(ctx: &mut Context) -> Result<Self, AppError> {
        let scene = ctx
            .new_scene()
            .with_perspective_camera(ctx.extent(), 0., -25., [0., 1., 0.])
            .with_light(Color::WHITE, [-2., 2.5, 10.])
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

    fn update(&mut self, ctx: &mut Context, delta: f32) {
        self.input.update(delta);

        if self.input.process_updates {
            let angular_speed = 10.;

            self.scene
                .graph
                .visit_update(self.scene.graph.root, &mut |node| {
                    if let NodeValue::Model(_) = node.base.value {
                        node.update_transform(|transform| {
                            transform.rotate(Quat::from_axis_angle(
                                Vec3::Y,
                                (angular_speed * delta).to_radians(),
                            ));
                            true
                        });
                    }
                    false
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

    fn extract(&self, _ctx: &Self::Context, snapshot: &mut Snapshot) {
        self.scene.extract(snapshot);
    }

    fn input(&mut self, ctx: &mut Context, input: Input) {
        self.input.input(ctx, input, self.ui.ui_hovered);
    }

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

        let material_name = "normal";
        let material = ctx
            .new_material("atlas")
            .from_base(material_name)
            .with_textures(&[diffuse_texture, normal_texture])
            .build()?;

        let mesh = ctx
            .new_mesh("cube")
            .with_geometry(Shapes::cubemap(
                examples::ATLAS_COLS,
                examples::ATLAS_ROWS,
                &[2, 2, 2, 2, 3, 0],
                1.,
            ))
            .for_material(material)
            .build();

        let cube = ctx
            .new_model("cube")
            .with_mesh(mesh)
            .with_material(material)
            .build();

        let transform = Transform::new([0., 0., -2.].into(), Quat::IDENTITY, Vec3::splat(1.));
        self.scene
            .graph
            .insert(self.scene.graph.root, NodeValue::Model(cube), transform);

        Ok(())
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("Atlas", examples::WIDTH, examples::HEIGHT).run();
}
