use gobs_core::{ConfigDefault, ConfigWriter as _, GobsConfig};

pub enum GameConfig {
    TickRate,
    MaxTicks,
}

impl AsRef<str> for GameConfig {
    fn as_ref(&self) -> &str {
        match self {
            GameConfig::TickRate => "game.tick_rate",
            GameConfig::MaxTicks => "game.max_ticks",
        }
    }
}

impl ConfigDefault for GameConfig {
    fn register_defaults(config: &GobsConfig) {
        config.set_float(GameConfig::TickRate, 60.);
        config.set_int(GameConfig::MaxTicks, 0);
    }
}
