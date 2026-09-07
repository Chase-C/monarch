use std::time::{Duration, Instant};

use monarch_gpu::GpuTiming;
use winit::window::Window;

pub struct FrameStats {
    since: Instant,
    frames: u32,
    cpu: Duration,
    gpu: Duration,
    gpu_samples: u32,
}

impl FrameStats {
    pub fn new() -> Self {
        Self {
            since: Instant::now(),
            frames: 0,
            cpu: Duration::ZERO,
            gpu: Duration::ZERO,
            gpu_samples: 0,
        }
    }

    pub fn record(
        &mut self,
        window: &Window,
        name: &str,
        cpu: Duration,
        gpu: Option<GpuTiming>,
    ) {
        self.frames += 1;
        self.cpu += cpu;
        if let Some(sample) = gpu {
            self.gpu += sample.duration;
            self.gpu_samples += 1;
        }
        let elapsed = self.since.elapsed().as_secs_f64();
        if elapsed < 1.0 {
            return;
        }
        let gpu = if self.gpu_samples == 0 {
            "n/a".to_string()
        } else {
            format!(
                "{:.2} ms",
                self.gpu.as_secs_f64() * 1000.0 / f64::from(self.gpu_samples)
            )
        };
        let stats = format!(
            "{name} | CPU {:.2} ms (incl. waits) | GPU scene {gpu} | {:.1} FPS",
            self.cpu.as_secs_f64() * 1000.0 / f64::from(self.frames),
            f64::from(self.frames) / elapsed,
        );
        window.set_title(&stats);
        log::info!("{stats}");
        *self = Self::new();
    }
}
