use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default)]
pub struct MaterialConstantData {
    pub diffuse_color: [f32; 4],
    pub emission_color: [f32; 4],
    pub specular_color: [f32; 4],
    pub specular_power: f32,
    pub diffuse_index: u32,
    pub normal_index: u32,
    pub emission_index: u32,
    pub specular_index: u32,
}

// TODO: Opacity, Glossiness, ...
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub enum MaterialDataProp {
    DiffuseColor,
    EmissionColor,
    SpecularColor,
    SpecularPower,
    DiffuseIndex,
    NormalIndex,
    EmissionIndex,
    SpecularIndex,
}

// TODO: Opacity, Glossiness, ...
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum MaterialDataPropData {
    DiffuseColor([f32; 4]),
    EmissionColor([f32; 4]),
    SpecularColor([f32; 4]),
    SpecularPower(f32),
    DiffuseIndex(u32),
    NormalIndex(u32),
    EmissionIndex(u32),
    SpecularIndex(u32),
}
