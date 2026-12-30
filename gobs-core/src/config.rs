use std::{collections::HashMap, sync::Arc};

use parking_lot::RwLock;
use thiserror::Error;

use crate::{ImageFormat, Service, logger};

const CONFIG_SEPARATOR: char = ';';

pub trait ConfigDefault {
    fn register_defaults(config: &GobsConfig);
}

#[derive(Clone, Debug)]
pub enum ConfigValue {
    StringValue(String),
    IntValue(u32),
    FloatValue(f32),
    BoolValue(bool),
    ImageFormatValue(ImageFormat),
}

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("config parsing error: {0}")]
    ParseError(String),
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    values: HashMap<String, ConfigValue>,
}

pub trait ConfigReader {
    fn get(&self, key: impl AsRef<str>) -> Option<ConfigValue>;
    fn get_string(&self, key: impl AsRef<str>) -> String;
    fn get_int(&self, key: impl AsRef<str>) -> u32;
    fn get_float(&self, key: impl AsRef<str>) -> f32;
    fn get_bool(&self, key: impl AsRef<str>) -> bool;
    fn get_image_format(&self, key: impl AsRef<str>) -> ImageFormat;
}

pub trait ConfigWriter {
    fn register<T: ConfigDefault>(&self);
    fn set_string(&self, key: impl AsRef<str>, value: &str);
    fn set_int(&self, key: impl AsRef<str>, value: u32);
    fn set_float(&self, key: impl AsRef<str>, value: f32);
    fn set_bool(&self, key: impl AsRef<str>, value: bool);
    fn set_image_format(&self, key: impl AsRef<str>, value: ImageFormat);
    fn parse_string(&self, values: &str) -> Result<(), ConfigError>;
}

impl ConfigReader for Config {
    fn get(&self, key: impl AsRef<str>) -> Option<ConfigValue> {
        self.values.get(key.as_ref()).cloned()
    }

    fn get_string(&self, key: impl AsRef<str>) -> String {
        match self.values.get(key.as_ref()) {
            Some(ConfigValue::StringValue(val)) => val.clone(),
            _ => {
                tracing::warn!(target: logger::CONFIG, "Invalid config option: {}", key.as_ref());
                "".to_string()
            }
        }
    }

    fn get_int(&self, key: impl AsRef<str>) -> u32 {
        match self.values.get(key.as_ref()) {
            Some(ConfigValue::IntValue(val)) => *val,
            _ => {
                tracing::warn!(target: logger::CONFIG, "Invalid config option: {}", key.as_ref());
                0
            }
        }
    }

    fn get_float(&self, key: impl AsRef<str>) -> f32 {
        match self.values.get(key.as_ref()) {
            Some(ConfigValue::FloatValue(val)) => *val,
            _ => {
                tracing::warn!(target: logger::CONFIG, "Invalid config option: {}", key.as_ref());
                0.
            }
        }
    }

    fn get_bool(&self, key: impl AsRef<str>) -> bool {
        match self.values.get(key.as_ref()) {
            Some(ConfigValue::BoolValue(val)) => *val,
            _ => {
                tracing::warn!(target: logger::CONFIG, "Invalid config option: {}", key.as_ref());
                false
            }
        }
    }

    fn get_image_format(&self, key: impl AsRef<str>) -> ImageFormat {
        match self.values.get(key.as_ref()) {
            Some(ConfigValue::ImageFormatValue(val)) => *val,
            _ => {
                tracing::warn!(target: logger::CONFIG, "Invalid config option: {}", key.as_ref());
                ImageFormat::R8g8b8a8Unorm
            }
        }
    }
}

impl Config {
    pub fn set_string(&mut self, key: impl AsRef<str>, value: &str) {
        self.values.insert(
            key.as_ref().to_string(),
            ConfigValue::StringValue(value.to_string()),
        );
    }

    pub fn set_int(&mut self, key: impl AsRef<str>, value: u32) {
        self.values
            .insert(key.as_ref().to_string(), ConfigValue::IntValue(value));
    }

    pub fn set_float(&mut self, key: impl AsRef<str>, value: f32) {
        self.values
            .insert(key.as_ref().to_string(), ConfigValue::FloatValue(value));
    }

    pub fn set_bool(&mut self, key: impl AsRef<str>, value: bool) {
        self.values
            .insert(key.as_ref().to_string(), ConfigValue::BoolValue(value));
    }

    pub fn set_image_format(&mut self, key: impl AsRef<str>, value: ImageFormat) {
        self.values.insert(
            key.as_ref().to_string(),
            ConfigValue::ImageFormatValue(value),
        );
    }

    fn parse_config_value(&mut self, key: &str, value: &str) -> Result<(), ConfigError> {
        match self.values.get_mut(key) {
            Some(val) => match val {
                ConfigValue::StringValue(v) => {
                    *v = value.to_string();
                    Ok(())
                }
                ConfigValue::IntValue(v) => {
                    *v = value
                        .parse()
                        .map_err(|_| ConfigError::ParseError(key.to_string()))?;
                    Ok(())
                }
                ConfigValue::FloatValue(v) => {
                    *v = value
                        .parse()
                        .map_err(|_| ConfigError::ParseError(key.to_string()))?;
                    Ok(())
                }
                ConfigValue::BoolValue(v) => {
                    *v = value
                        .parse()
                        .map_err(|_| ConfigError::ParseError(key.to_string()))?;
                    Ok(())
                }
                ConfigValue::ImageFormatValue(v) => {
                    *v = value
                        .parse()
                        .map_err(|_| ConfigError::ParseError(key.to_string()))?;
                    Ok(())
                }
            },
            None => {
                tracing::warn!(target: logger::CONFIG, "Config parameter not found: {}", key);
                Err(ConfigError::ParseError(key.to_string()))
            }
        }
    }

    pub fn parse_string(&mut self, params: &str) -> Result<(), ConfigError> {
        for param in params.split(CONFIG_SEPARATOR) {
            if let Some((key, value)) = param.trim().split_once('=') {
                self.parse_config_value(key.trim(), value.trim())?;
            } else {
                tracing::warn!(target: logger::CONFIG, "Invalid config parameter: {}", param)
            }
        }

        Ok(())
    }
}

pub type GobsConfig = Arc<RwLock<Config>>;

impl ConfigReader for GobsConfig {
    fn get(&self, key: impl AsRef<str>) -> Option<ConfigValue> {
        self.read().get(key)
    }

    fn get_string(&self, key: impl AsRef<str>) -> String {
        self.read().get_string(key)
    }

    fn get_int(&self, key: impl AsRef<str>) -> u32 {
        self.read().get_int(key)
    }

    fn get_float(&self, key: impl AsRef<str>) -> f32 {
        self.read().get_float(key)
    }

    fn get_bool(&self, key: impl AsRef<str>) -> bool {
        self.read().get_bool(key)
    }

    fn get_image_format(&self, key: impl AsRef<str>) -> ImageFormat {
        self.read().get_image_format(key)
    }
}

impl ConfigWriter for GobsConfig {
    fn register<T: ConfigDefault>(&self) {
        T::register_defaults(self);
    }

    fn set_string(&self, key: impl AsRef<str>, value: &str) {
        self.write().set_string(key, value);
    }

    fn set_int(&self, key: impl AsRef<str>, value: u32) {
        self.write().set_int(key, value);
    }

    fn set_float(&self, key: impl AsRef<str>, value: f32) {
        self.write().set_float(key, value);
    }

    fn set_bool(&self, key: impl AsRef<str>, value: bool) {
        self.write().set_bool(key, value);
    }

    fn set_image_format(&self, key: impl AsRef<str>, value: ImageFormat) {
        self.write().set_image_format(key, value);
    }

    fn parse_string(&self, values: &str) -> Result<(), ConfigError> {
        self.write().parse_string(values)
    }
}

static CONFIG: Service<GobsConfig> = Service::new("Config");

pub fn config() -> &'static GobsConfig {
    CONFIG.get()
}

pub fn config_service() -> &'static Service<GobsConfig> {
    &CONFIG
}

#[cfg(test)]
mod test {
    use crate::{ConfigReader as _, config::Config};

    #[test]
    fn test_parse_string() {
        let mut config = Config::default();
        config.set_int("a", 0);
        config.set_bool("b", false);

        assert!(config.parse_string("a = 1; b=true").is_ok());

        assert_eq!(config.get_int("a"), 1);
        assert!(config.get_bool("b"));
    }

    #[test]
    fn test_parse_string_invalid() {
        let mut config = Config::default();
        config.set_int("a", 1);

        assert!(config.parse_string("a=x").is_err());

        assert_eq!(config.get_int("a"), 1);
    }
}
