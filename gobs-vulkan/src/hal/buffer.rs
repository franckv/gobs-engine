use std::sync::Arc;

use crate::buffers::Buffer;

pub struct BufferView {
    pub buffer: Arc<Buffer>,
    pub offset: u64,
    pub len: usize,
}
