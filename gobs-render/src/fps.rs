pub(crate) struct FpsTimer {
    fps: u32,
    fps_time: f32,
    fps_frames: u32,
}

impl FpsTimer {
    pub(crate) fn new() -> Self {
        Self {
            fps: 0,
            fps_time: 0.,
            fps_frames: 0,
        }
    }

    pub(crate) fn update(&mut self, delta: f32) {
        self.fps_time += delta;
        self.fps_frames += 1;
        if self.fps_time >= 1. {
            self.fps = (self.fps_frames as f32 / self.fps_time).round() as u32;
            self.fps_time = 0.;
            self.fps_frames = 0;
        }
    }

    pub(crate) fn fps(&self) -> u32 {
        self.fps
    }
}
