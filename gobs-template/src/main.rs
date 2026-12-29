use std::marker::PhantomData;

use gobs::{
    core::{Color, Input, Transform},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    glam::Quat,
    graphics::Shapes,
    render::Snapshot,
    scene::{Scene, components::NodeValue},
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
        ctx.load_material("materials.ron")
            .await
            .expect("Load materials.ron");

        let material_name = "color";
        let material = ctx
            .new_material(material_name)
            .from_base(material_name)
            .build()
            .unwrap_or_else(|_| panic!("Loading material {}", material_name));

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
    }

    fn close(&mut self, _ctx: &mut Context) {}
}

fn main() {
    Application::<App<GameContext>>::new("template", 800, 600).run();
}
