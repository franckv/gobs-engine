use gobs_core::logger;
use gobs_render_hal::{
    BufferPool, BufferType, CommandBuffer, CommandQueueType, GfxContext, Handle,
};

pub(crate) struct ResourceUploader {
    cmd: Box<dyn CommandBuffer>,
    buffer_pool: BufferPool,
    recording: bool,
}

impl ResourceUploader {
    pub fn new(ctx: &mut GfxContext) -> Self {
        Self {
            cmd: ctx.create_command_buffer("Data uploader", CommandQueueType::Transfer),
            buffer_pool: BufferPool::new(),
            recording: false,
        }
    }

    pub fn cmd(&mut self) -> &mut dyn CommandBuffer {
        self.cmd.as_mut()
    }

    pub fn begin(&mut self, ctx: &mut GfxContext, size: usize) -> Handle {
        if !self.recording {
            self.start_recording();
        }

        let staging = self
            .buffer_pool
            .allocate(ctx, "staging", size, BufferType::Staging);

        staging.buffer
    }

    pub fn flush(&mut self) {
        if self.recording {
            self.stop_recording();
        }
    }

    fn start_recording(&mut self) {
        tracing::debug!(target: logger::RENDER, "Record loading command");
        self.recording = true;

        self.cmd.reset();

        self.cmd.begin(0);
        self.cmd.begin_label("Upload buffer");
    }

    fn stop_recording(&mut self) {
        tracing::debug!(target: logger::RENDER, "Submit loading command");
        self.cmd.end_label();
        self.cmd.end();
        self.cmd.submit_transfer();

        self.cmd.wait();

        self.buffer_pool.recycle_all();

        self.recording = false;
    }
}
