use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub enum ImageLayout {
    #[default]
    Undefined,
    General,
    TransferSrc,
    TransferDst,
    Shader,
    Depth,
    DepthRead,
    Color,
    Present,
}

#[derive(Copy, Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub enum ImageUsage {
    Swapchain,
    Texture,
    #[default]
    Color,
    Depth,
    File,
}
