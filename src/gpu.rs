// The two graphics chips: Intel (built into the CPU) and NVIDIA.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use crate::sysfs::{read_number, read_text};

// ---------- Intel ----------

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct IntelGpu {
    pub mhz: f32,
    pub max_mhz: f32,
    /// How busy it is, in percent. `None` on the first reading.
    pub busy_percent: Option<f32>,
}

/// The Intel GPU's folder in /sys/class/drm, like /sys/class/drm/card2.
fn intel_card() -> Option<PathBuf> {
    fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|card| {
            read_text(card.join("device/vendor")).as_deref() == Some("0x8086")
                && card.join("gt_act_freq_mhz").exists()
        })
}

/// Remembers the last reading, because "how busy" needs two readings.
#[derive(Default)]
pub struct IntelSampler {
    last: Option<(u64, Instant)>,
}

impl IntelSampler {
    pub fn read(&mut self) -> Option<IntelGpu> {
        let card = intel_card()?;
        let mut gpu = IntelGpu {
            // The clock it runs at when awake. (gt_act_freq_mhz reads 0 while
            // it rests between frames, which looks broken on screen.)
            mhz: read_number(card.join("gt_cur_freq_mhz"))?,
            max_mhz: read_number(card.join("gt_max_freq_mhz")).unwrap_or(0.0),
            busy_percent: None,
        };
        // "rc6" is the GPU's sleep state. This file counts how many milliseconds
        // it has slept in total. Time not spent sleeping is time spent busy.
        if let Some(slept_ms) = read_number::<u64>(card.join("gt/gt0/rc6_residency_ms")) {
            let now = Instant::now();
            if let Some((last_ms, last_time)) = self.last {
                let passed_ms = now.duration_since(last_time).as_secs_f32() * 1000.0;
                gpu.busy_percent = Some(busy_from_rc6(slept_ms - last_ms.min(slept_ms), passed_ms));
            }
            self.last = Some((slept_ms, now));
        }
        Some(gpu)
    }
}

pub fn busy_from_rc6(slept_ms: u64, passed_ms: f32) -> f32 {
    if passed_ms <= 0.0 {
        return 0.0;
    }
    (100.0 - slept_ms as f32 * 100.0 / passed_ms).clamp(0.0, 100.0)
}

// ---------- NVIDIA ----------

#[derive(Debug, Clone, PartialEq)]
pub struct NvidiaStats {
    pub name: String,
    pub load_percent: f32,
    pub mhz: f32,
    pub max_mhz: f32,
    pub vram_used_mb: f32,
    pub vram_total_mb: f32,
    /// Some cards don't report power ("[N/A]").
    pub watts: Option<f32>,
    /// P0 = full speed ... P8 = idle.
    pub pstate: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Nvidia {
    /// No NVIDIA GPU found.
    Missing,
    /// It's powered down to save battery. We don't wake it up.
    Sleeping,
    /// Awake. `None` if nvidia-smi didn't answer.
    Awake(Option<NvidiaStats>),
}

/// The NVIDIA GPU's PCI folder, like /sys/bus/pci/devices/0000:01:00.0.
fn nvidia_device() -> Option<PathBuf> {
    fs::read_dir("/sys/bus/pci/devices")
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|dev| {
            read_text(dev.join("vendor")).as_deref() == Some("0x10de")
                && read_text(dev.join("class")).is_some_and(|c| c.starts_with("0x03"))
        })
}

/// Only checks whether the GPU is awake. This never wakes it.
pub fn nvidia_state() -> Nvidia {
    let Some(dev) = nvidia_device() else {
        return Nvidia::Missing;
    };
    match read_text(dev.join("power/runtime_status")).as_deref() {
        Some("suspended") | Some("suspending") => Nvidia::Sleeping,
        _ => Nvidia::Awake(None),
    }
}

const QUERY: &str = "name,utilization.gpu,clocks.gr,clocks.max.gr,memory.used,memory.total,power.draw,pstate";

/// Asks nvidia-smi for details. Only call this when the GPU is awake.
pub fn nvidia_stats() -> Option<NvidiaStats> {
    let output = Command::new("nvidia-smi")
        .args([format!("--query-gpu={QUERY}"), "--format=csv,noheader,nounits".into()])
        .output()
        .ok()?;
    parse_nvidia_smi(String::from_utf8_lossy(&output.stdout).lines().next()?)
}

/// Reads one line like
/// `NVIDIA GeForce RTX 2050, 13, 1087, 2100, 48, 4096, 7.89, P3`.
pub fn parse_nvidia_smi(line: &str) -> Option<NvidiaStats> {
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    let [name, load, mhz, max_mhz, used, total, watts, pstate] = parts[..] else {
        return None;
    };
    Some(NvidiaStats {
        name: name.to_string(),
        load_percent: load.parse().ok()?,
        mhz: mhz.parse().ok()?,
        max_mhz: max_mhz.parse().ok()?,
        vram_used_mb: used.parse().ok()?,
        vram_total_mb: total.parse().ok()?,
        watts: watts.parse().ok(),
        pstate: pstate.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nvidia_smi() {
        let stats = parse_nvidia_smi("NVIDIA GeForce RTX 2050, 13, 1087, 2100, 48, 4096, 7.89, P3").unwrap();
        assert_eq!(stats.name, "NVIDIA GeForce RTX 2050");
        assert_eq!(stats.load_percent, 13.0);
        assert_eq!(stats.max_mhz, 2100.0);
        assert_eq!(stats.watts, Some(7.89));
        assert_eq!(stats.pstate, "P3");
    }

    #[test]
    fn nvidia_smi_without_power() {
        let stats = parse_nvidia_smi("RTX, 0, 210, 2100, 1, 4096, [N/A], P8").unwrap();
        assert_eq!(stats.watts, None);
        assert_eq!(parse_nvidia_smi("garbage"), None);
    }

    #[test]
    fn intel_busy_from_sleep_time() {
        assert_eq!(busy_from_rc6(750, 1000.0), 25.0);
        assert_eq!(busy_from_rc6(1000, 1000.0), 0.0);
        assert_eq!(busy_from_rc6(1200, 1000.0), 0.0); // clocks don't line up exactly
    }
}
