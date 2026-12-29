#[expect(clippy::module_inception)]
mod material;
mod material_config;
mod material_loader;

pub use material::*;
pub use material_config::*;
pub use material_loader::*;
