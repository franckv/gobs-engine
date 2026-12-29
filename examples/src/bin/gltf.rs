use glam::{Quat, Vec3};

use gobs::{
    core::{Color, Input, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    render::Snapshot,
    resource::ResourceError,
    scene::scene::Scene,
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
            .with_perspective_camera(ctx.extent(), 0., 0., [10., 5., 10.])
            .with_light(Color::WHITE, [0., 0., 10.])
            .build();

        Ok(App {
            scene,
            ui: Ui::new(),
            input: InputManager::new(),
        })
    }

    async fn start(&mut self, ctx: &mut Context) {
        self.init(ctx).expect("init");
    }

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
    fn init(&mut self, ctx: &mut Context) -> Result<(), AppError> {
        tracing::info!(target: logger::APP, "Load scene");
        let graph = ctx.load_gltf(examples::GLTF_MODEL)?;

        self.scene
            .graph
            .insert_subgraph(self.scene.graph.root, graph.root, &graph)
            .ok_or(ResourceError::InvalidData)?;

        Ok(())
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("glTF", examples::WIDTH, examples::HEIGHT).run();
}
