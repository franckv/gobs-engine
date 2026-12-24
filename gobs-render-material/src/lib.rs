mod data;
mod material_system;
mod resources;

pub use data::{
    MaterialDataLayout, RenderFlags, SceneData, SceneDataLayout, SceneDataProp, TextureDataLayout,
};
pub use material_system::{MaterialRenderData, MaterialSystem};
pub use resources::{
    Material, MaterialData, MaterialInstance, MaterialInstanceLoader, MaterialInstanceProperties,
    MaterialLoader, MaterialProperties, MaterialsConfig, Pipeline, PipelineLoader,
    PipelineProperties, PipelinesConfig, Texture, TextureData, TextureLoader, TextureProperties,
    TextureUpdate,
};
