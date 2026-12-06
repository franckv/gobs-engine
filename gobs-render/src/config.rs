use gobs_core::{ConfigDefault, ConfigWriter as _, GobsConfig};

pub enum RenderConfig {
    GraphFileName,
    GraphName,
    PipelineFileName,
    PassConfigFileName,
    LoadGraph,
    DrawBounds,
    DrawWire,
}

impl AsRef<str> for RenderConfig {
    fn as_ref(&self) -> &str {
        match self {
            RenderConfig::GraphFileName => "config.render.graph.filename",
            RenderConfig::GraphName => "config.render.graph.name",
            RenderConfig::PipelineFileName => "config.render.pipeline.filename",
            RenderConfig::LoadGraph => "config.render.graph.load",
            RenderConfig::PassConfigFileName => "config.render.passconfig.filename",
            RenderConfig::DrawBounds => "config.render.draw_bounds",
            RenderConfig::DrawWire => "config.render.draw_wire",
        }
    }
}

impl ConfigDefault for RenderConfig {
    fn register_defaults(config: &mut GobsConfig) {
        config.set_string(RenderConfig::GraphFileName, "graph.ron");
        config.set_string(RenderConfig::GraphName, "scene");
        config.set_string(RenderConfig::PipelineFileName, "pipelines.ron");
        config.set_string(RenderConfig::PassConfigFileName, "pass_config.ron");
        config.set_bool(RenderConfig::LoadGraph, true);
        config.set_bool(RenderConfig::DrawBounds, false);
        config.set_bool(RenderConfig::DrawWire, false);
    }
}
