use serde::{Deserialize, Serialize};

use crate::TextureDataProp;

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

impl MaterialConstantData {
    pub fn texture_index(&self, prop: TextureDataProp) -> u32 {
        match prop {
            TextureDataProp::Diffuse => self.diffuse_index,
            TextureDataProp::Normal => self.normal_index,
            TextureDataProp::Emission => self.emission_index,
            TextureDataProp::Specular => self.specular_index,
        }
    }

    pub fn add_prop(&mut self, prop: MaterialDataPropData) {
        match prop {
            MaterialDataPropData::DiffuseColor(color) => {
                self.diffuse_color = color;
            }
            MaterialDataPropData::EmissionColor(color) => {
                self.emission_color = color;
            }
            MaterialDataPropData::SpecularColor(color) => {
                self.specular_color = color;
            }
            MaterialDataPropData::SpecularPower(power) => {
                self.specular_power = power;
            }
            MaterialDataPropData::DiffuseIndex(index) => {
                self.diffuse_index = index;
            }
            MaterialDataPropData::NormalIndex(index) => {
                self.normal_index = index;
            }
            MaterialDataPropData::EmissionIndex(index) => {
                self.emission_index = index;
            }
            MaterialDataPropData::SpecularIndex(index) => {
                self.specular_index = index;
            }
        }
    }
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

impl MaterialDataPropData {
    pub fn texture_index(prop: TextureDataProp, index: u32) -> Self {
        match prop {
            TextureDataProp::Diffuse => Self::DiffuseIndex(index),
            TextureDataProp::Normal => Self::NormalIndex(index),
            TextureDataProp::Emission => Self::EmissionIndex(index),
            TextureDataProp::Specular => Self::SpecularIndex(index),
        }
    }
}
