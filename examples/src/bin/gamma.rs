use gobs::{
    core::{Color, ConfigWriter as _, Input, Transform, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    graphics::Shapes,
    render::{RenderConfig, Snapshot},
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
            .with_ortho_camera(ctx.extent(), [0., 0., 1.])
            .with_light(Color::WHITE, [0., 0., 10.])
            .build();

        Ok(App {
            scene,
            ui: Ui::new(),
            input: InputManager::new(),
        })
    }

    fn update(&mut self, ctx: &mut Context, delta: f32) {
        self.input.update(delta);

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

    async fn start(&mut self, ctx: &mut Context) {
        self.init(ctx).await.expect("init");
    }

    fn close(&mut self, _ctx: &mut Context) {
        tracing::info!(target: logger::APP, "Closed");
    }
}

impl<Context: GobsContext> App<Context> {
    async fn init(&mut self, ctx: &mut Context) -> Result<(), AppError> {
        let cube_size = 600.;

        ctx.load_material("materials.ron").await?;

        let material_name = "gamma";
        let checker_material = ctx
            .new_material(material_name)
            .from_base(material_name)
            .build()?;

        let checker_mesh = ctx
            .new_mesh("checker")
            .with_geometry(Shapes::rect(
                &[],
                cube_size / 2.,
                -cube_size / 2.,
                -cube_size,
                0.,
            ))
            .for_material(checker_material)
            .build();

        let checker = ctx
            .new_model("checker")
            .with_mesh(checker_mesh)
            .with_material(checker_material)
            .build();

        let material_name = "color";
        let grey_material = ctx.new_material("grey").from_base(material_name).build()?;

        let grey_mesh = ctx
            .new_mesh("greybox")
            .with_geometry(Shapes::rect(
                &[Color::new(0.5, 0.5, 0.5, 1.0)],
                cube_size / 2.,
                -cube_size / 2.,
                0.,
                cube_size,
            ))
            .for_material(grey_material)
            .build();

        let greybox = ctx
            .new_model("grey")
            .with_mesh(grey_mesh)
            .with_material(grey_material)
            .build();

        self.scene.graph.insert(
            self.scene.graph.root,
            NodeValue::Model(checker),
            Transform::IDENTITY,
        );

        self.scene.graph.insert(
            self.scene.graph.root,
            NodeValue::Model(greybox),
            Transform::IDENTITY,
        );

        Ok(())
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("Triangle", examples::WIDTH, examples::HEIGHT)
        .with_config(|config| config.set_string(RenderConfig::GraphName, "simple"))
        .run();
}
