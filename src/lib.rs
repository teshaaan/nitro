// nitro: reads the laptop's sensors, battery, CPU, RAM and GPUs, and (in
// `control`) changes the mode and fans. Only `control` writes, and only the
// nitrod service (running as root) uses it. `service` is how the app and the
// command line talk to nitrod.

pub mod battery;
pub mod control;
pub mod cpu;
pub mod gpu;
pub mod memory;
pub mod sensors;
pub mod service;
mod sysfs;

/// One full reading of everything.
#[derive(Debug, Clone)]
pub struct Status {
    pub sensors: sensors::Sensors,
    pub cpu_usage: Option<f32>,
    pub cpu_mhz: Option<f32>,
    pub memory: Option<memory::Memory>,
    pub battery: Option<battery::Battery>,
    pub intel: Option<gpu::IntelGpu>,
    pub nvidia: gpu::Nvidia,
}

/// Takes readings one after another. It remembers the last one, because
/// CPU and Intel GPU usage are worked out from the difference.
#[derive(Default)]
pub struct Sampler {
    last_cpu: Option<cpu::CpuTimes>,
    intel: gpu::IntelSampler,
}

impl Sampler {
    pub fn sample(&mut self) -> Status {
        let cpu_now = cpu::read_times();
        let cpu_usage = match (self.last_cpu, cpu_now) {
            (Some(before), Some(after)) => Some(cpu::usage_percent(before, after)),
            _ => None,
        };
        self.last_cpu = cpu_now;

        // Ask nvidia-smi only if the GPU is already awake, so we don't wake it.
        let nvidia = match gpu::nvidia_state() {
            gpu::Nvidia::Awake(_) => gpu::Nvidia::Awake(gpu::nvidia_stats()),
            other => other,
        };

        Status {
            sensors: sensors::read(),
            cpu_usage,
            cpu_mhz: cpu::average_mhz(),
            memory: memory::read(),
            battery: battery::read(),
            intel: self.intel.read(),
            nvidia,
        }
    }
}
