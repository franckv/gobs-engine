mod alloc;
mod buffers;
mod command;
mod debug;
mod descriptor;
mod device;
mod error;
mod feature;
mod framebuffer;
mod images;
mod instance;
mod memory;
mod physical;
mod pipelines;
mod query;
mod queue;
mod renderpass;
mod surface;
mod swapchain;
mod sync;

pub mod hal;

#[cfg(test)]
mod headless;

pub(crate) trait Wrap<T> {
    fn raw(&self) -> T;
}

pub(crate) trait IntoVk<T> {
    fn into_vk(self) -> T;
}
