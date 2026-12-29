use serde::{Deserialize, Serialize};

// TODO: Emissive, Specular, Opacity, Glossiness, ...
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub enum TextureDataProp {
    Diffuse,
    Normal,
    Emission,
    Specular,
}
