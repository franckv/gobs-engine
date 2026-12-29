use std::marker::PhantomData;

use glam::Quat;
use pollster::FutureExt;

use gobs::{
    core::{Color, ConfigWriter as _, Input, Transform, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    graphics::Shapes,
    render::{RenderConfig, Snapshot},
    scene::{components::NodeValue, scene::Scene},
};

struct App<Context: GobsContext> {
    scene: Scene,
    context: PhantomData<Context>,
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
            context: PhantomData,
        })
    }

    fn update(&mut self, _ctx: &mut Context, delta: f32) {
        self.scene.update(delta);
    }

    fn extract(&self, _ctx: &Self::Context, snapshot: &mut Snapshot) {
        self.scene.extract(snapshot);
    }

    fn input(&mut self, _ctx: &mut Context, _input: Input) {}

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
        ctx.load_material("materials.ron").await?;

        let material_name = "color";
        let material = ctx
            .new_material(material_name)
            .from_base(material_name)
            .build()?;

        let mesh = ctx
            .new_mesh("triangle")
            .with_geometry(Shapes::triangle(
                &[Color::RED, Color::GREEN, Color::BLUE],
                1.,
            ))
            .for_material(material)
            .build();

        let triangle = ctx
            .new_model("triangle")
            .with_mesh(mesh)
            .with_material(material)
            .build();

        let transform =
            Transform::new([0., 0., 0.].into(), Quat::IDENTITY, [300., 300., 1.].into());

        self.scene
            .graph
            .insert(self.scene.graph.root, NodeValue::Model(triangle), transform);

        Ok(())
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    let mut application =
        Application::<App<GameContext>>::new("Headless", examples::WIDTH, examples::HEIGHT)
            .with_config(|config| config.set_string(RenderConfig::GraphName, "headless"));

    application.build(None).block_on();

    application.run_once(|app, ctx| {
        app.update(ctx, 0.);

        app.resize(ctx);

        // app.render(ctx).unwrap();

        app.close(ctx);
    });
}
