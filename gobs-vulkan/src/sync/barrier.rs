use ash::vk;

use gobs_render_hal::{BarrierAccess, BarrierStage};

use crate::IntoVk;

impl IntoVk<vk::AccessFlags2> for BarrierAccess {
    fn into_vk(self) -> vk::AccessFlags2 {
        let mut access = vk::AccessFlags2::empty();

        self.iter().for_each(|a| match a {
            BarrierAccess::ShaderRead => access |= vk::AccessFlags2::SHADER_READ,
            BarrierAccess::ShaderWrite => access |= vk::AccessFlags2::SHADER_WRITE,
            BarrierAccess::ColorAttachmentRead => access |= vk::AccessFlags2::COLOR_ATTACHMENT_READ,
            BarrierAccess::ColorAttachmentWrite => {
                access |= vk::AccessFlags2::COLOR_ATTACHMENT_WRITE
            }
            BarrierAccess::DepthStencilAttachmentRead => {
                access |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ
            }
            BarrierAccess::DepthStencilAttachmentWrite => {
                access |= vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE
            }
            BarrierAccess::ShaderSampledRead => access |= vk::AccessFlags2::SHADER_SAMPLED_READ,
            BarrierAccess::ShaderStorageRead => access |= vk::AccessFlags2::SHADER_STORAGE_READ,
            BarrierAccess::ShaderStorageWrite => access |= vk::AccessFlags2::SHADER_STORAGE_WRITE,
            BarrierAccess::TransferRead => access |= vk::AccessFlags2::TRANSFER_READ,
            BarrierAccess::TransferWrite => access |= vk::AccessFlags2::TRANSFER_WRITE,
            _ => unimplemented!(),
        });

        access
    }
}

impl IntoVk<vk::PipelineStageFlags2> for BarrierStage {
    fn into_vk(self) -> vk::PipelineStageFlags2 {
        let mut stage = vk::PipelineStageFlags2::empty();

        self.iter().for_each(|s| match s {
            BarrierStage::TopOfPipe => stage |= vk::PipelineStageFlags2::TOP_OF_PIPE,
            BarrierStage::ComputeShader => stage |= vk::PipelineStageFlags2::COMPUTE_SHADER,
            BarrierStage::FragmentShader => stage |= vk::PipelineStageFlags2::FRAGMENT_SHADER,
            BarrierStage::FragmentTests => {
                stage |= vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS
                    | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS
            }
            BarrierStage::ColorAttachmentOutput => {
                stage |= vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT
            }
            BarrierStage::BottomOfPipe => stage |= vk::PipelineStageFlags2::BOTTOM_OF_PIPE,
            BarrierStage::Transfer => stage |= vk::PipelineStageFlags2::ALL_TRANSFER,
            _ => unimplemented!(),
        });

        stage
    }
}
