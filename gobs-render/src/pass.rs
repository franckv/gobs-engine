use crate::pass::{compute::ComputePassData, material::MaterialPassData, present::PresentPassData};

mod compute;
mod material;
mod pass_loader;
mod present;

pub(crate) use compute::ComputePass;
pub(crate) use material::MaterialPass;
pub(crate) use pass_loader::PassConfig;
pub(crate) use present::PresentPass;

pub(crate) enum PassData {
    Material(MaterialPassData),
    Present(PresentPassData),
    Compute(ComputePassData),
}
