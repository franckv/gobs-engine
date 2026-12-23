use std::{fmt::Debug, sync::Arc};

use ash::vk::{self, Handle};
use bytemuck::Pod;
use gpu_allocator::MemoryLocation;
use parking_lot::RwLock;

use gobs_core::logger;
use gobs_render_hal::BufferType;

use crate::{IntoVk, Wrap, alloc::Allocator, debug, device::Device, memory::Memory};

impl IntoVk<vk::MemoryPropertyFlags> for BufferType {
    fn into_vk(self) -> vk::MemoryPropertyFlags {
        match self {
            BufferType::Staging => {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            }
            BufferType::StagingDst => {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            }
            BufferType::Vertex => vk::MemoryPropertyFlags::DEVICE_LOCAL,
            BufferType::Instance => {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            }
            BufferType::Index => vk::MemoryPropertyFlags::DEVICE_LOCAL,
            BufferType::Uniform => {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            }
            BufferType::Storage => {
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
            }
        }
    }
}

impl IntoVk<MemoryLocation> for BufferType {
    fn into_vk(self) -> MemoryLocation {
        match self {
            BufferType::Staging => MemoryLocation::CpuToGpu,
            BufferType::StagingDst => MemoryLocation::GpuToCpu,
            BufferType::Vertex => MemoryLocation::GpuOnly,
            BufferType::Instance => MemoryLocation::CpuToGpu,
            BufferType::Index => MemoryLocation::GpuOnly,
            BufferType::Uniform => MemoryLocation::CpuToGpu,
            BufferType::Storage => MemoryLocation::CpuToGpu,
        }
    }
}

impl IntoVk<vk::BufferUsageFlags> for BufferType {
    fn into_vk(self) -> vk::BufferUsageFlags {
        match self {
            BufferType::Staging => vk::BufferUsageFlags::TRANSFER_SRC,
            BufferType::StagingDst => vk::BufferUsageFlags::TRANSFER_DST,
            BufferType::Vertex => {
                vk::BufferUsageFlags::TRANSFER_DST
                    | vk::BufferUsageFlags::VERTEX_BUFFER
                    | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS
            }
            BufferType::Instance => {
                vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS
            }
            BufferType::Index => {
                vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::INDEX_BUFFER
            }
            BufferType::Uniform => vk::BufferUsageFlags::UNIFORM_BUFFER,
            BufferType::Storage => {
                vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::STORAGE_BUFFER
            }
        }
    }
}

pub type BufferAddress = vk::DeviceAddress;

/// Data buffer allocated in memory
#[allow(unused)]
pub struct Buffer {
    label: String,
    device: Arc<Device>,
    buffer: vk::Buffer,
    memory: RwLock<Memory>,
    pub size: usize,
    pub usage: BufferType,
}

#[allow(unused)]
impl Buffer {
    pub fn new(
        label: &str,
        size: usize,
        usage: BufferType,
        device: Arc<Device>,
        allocator: Arc<Allocator>,
    ) -> Self {
        let usage_flags = usage.into_vk();

        let buffer_info = vk::BufferCreateInfo::default()
            .size(size as u64)
            .usage(usage_flags)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        let buffer = unsafe { device.raw().create_buffer(&buffer_info, None).unwrap() };

        let buffer_label = format!("[Buffer] {label}");

        debug::add_label(device.clone(), &buffer_label, buffer);

        let memory = allocator.allocate_buffer(usage, buffer, &buffer_label);

        tracing::trace!(target: logger::MEMORY, "Create buffer {} [{:x}]", buffer_label, buffer.as_raw());

        Buffer {
            label: buffer_label,
            device,
            buffer,
            memory: RwLock::new(memory),
            size,
            usage,
        }
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn device(&self) -> Arc<Device> {
        self.device.clone()
    }

    pub fn address(&self) -> BufferAddress {
        let address_info = vk::BufferDeviceAddressInfo::default().buffer(self.buffer);

        unsafe { self.device.raw().get_buffer_device_address(&address_info) }
    }

    pub fn copy<T: Copy>(&self, entries: &[T], offset: u64) {
        self.memory.write().upload(entries, offset as usize);
    }

    pub fn get_bytes<T: Pod>(&self, vec: &mut Vec<T>) {
        self.memory.read().download(vec);
    }

    fn is_host_writable(&self) -> bool {
        let flags: vk::MemoryPropertyFlags = self.usage.into_vk();

        flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE)
    }

    pub fn mapped_slice_mut<F>(&self, mut f: F)
    where
        F: FnMut(&mut [u8]),
    {
        if let Some(allocation) = &mut self.memory.write().allocation
            && let Some(bytes) = allocation.mapped_slice_mut()
            && self.is_host_writable()
        {
            f(bytes);
        } else {
            panic!("Cannot map GPU memory")
        }
    }
}

impl Debug for Buffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Buffer {}", self.label)
    }
}

impl Wrap<vk::Buffer> for Buffer {
    fn raw(&self) -> vk::Buffer {
        self.buffer
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        tracing::trace!(target: logger::MEMORY, "Drop buffer {}", self.label);
        unsafe {
            self.device.raw().destroy_buffer(self.buffer, None);
        }
    }
}
