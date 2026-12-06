use std::marker::PhantomData;

use gobs::{
    core::{ConfigWriter as _, Input, logger},
    game::{AppError, Application, GameContext, GobsContext, GobsGame},
    render::{RenderConfig, Renderable},
};

struct App<Context: GobsContext> {
    context: PhantomData<Context>,
}

impl<Context: GobsContext> GobsGame for App<Context> {
    type Context = Context;

    async fn create(_ctx: &mut Context) -> Result<Self, AppError> {
        Ok(App {
            context: PhantomData,
        })
    }

    fn update(&mut self, _ctx: &mut Context, _delta: f32) {}

    fn extract(&mut self, _ctx: &mut Self::Context, _draw: &mut dyn FnMut(&dyn Renderable)) {}

    fn input(&mut self, _ctx: &mut Context, _input: Input) {}

    fn resize(&mut self, _ctx: &mut Context) {}

    async fn start(&mut self, _ctx: &mut Context) {}

    fn should_update(&mut self, _ctx: &mut Context) -> bool {
        true
    }

    fn close(&mut self, _ctx: &mut Context) {
        tracing::info!(target: logger::APP, "Closed");
    }
}

fn main() {
    examples::init_logger();

    tracing::info!(target: logger::APP, "Engine start");

    Application::<App<GameContext>>::new("Compute", examples::WIDTH, examples::HEIGHT)
        .with_config(|config| config.set_string(RenderConfig::GraphName, "compute"))
        .run();
}
