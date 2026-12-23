use gobs_core::{ConfigDefault, ConfigWriter as _, GobsConfig};

pub enum GameConfig {
    TickRate,
}

impl AsRef<str> for GameConfig {
    fn as_ref(&self) -> &str {
        match self {
            GameConfig::TickRate => "config.game.tick_rate",
        }
    }
}

impl ConfigDefault for GameConfig {
    fn register_defaults(config: &GobsConfig) {
        config.set_float(GameConfig::TickRate, 60.);
    }
}
