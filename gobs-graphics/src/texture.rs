use serde::{Deserialize, Serialize};

use gobs_core::{Color, ImageExtent2D, ImageFormat, SamplerFilter};

#[derive(Clone, Debug)]
pub enum TexturePath {
    Default,
    File(String),
    Atlas(Vec<String>, usize),
    Bytes(Vec<u8>),
    Color(Color),
    Colors(Vec<Color>),
    Checker(Color, Color),
}

#[derive(Clone, Debug)]
pub struct TextureFormat {
    pub ty: TextureType,
    pub format: ImageFormat,
    pub extent: ImageExtent2D,
    pub mag_filter: SamplerFilter,
    pub min_filter: SamplerFilter,
}

#[derive(Clone, Copy, Debug)]
pub enum TextureType {
    Diffuse,
    Normal,
    Emission,
    Specular,
    // TODO: Opacity, Glossiness, ...
}

// TODO: Emissive, Specular, Opacity, Glossiness, ...
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub enum TextureDataProp {
    Diffuse,
    Normal,
    Emission,
    Specular,
}
