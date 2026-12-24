#[allow(clippy::module_inception)]
mod texture;
mod texture_loader;

pub use texture::{Texture, TextureData, TextureProperties, TextureUpdate};
pub use texture_loader::TextureLoader;
