// Turns a `nitro::Status` reading into the values the window shows.

use std::collections::VecDeque;

use nitro::battery::{Battery, Charging};
use nitro::gpu::Nvidia;
use nitro::memory::kb_to_gb;
use nitro::sensors::{self, Mode};
use nitro::Status;
use slint::ComponentHandle;

use crate::{App, BatInfo, Control, CpuInfo, Fans, FanMode, IntelInfo, Live, MemInfo, NvInfo, PerfMode, Temps};

/// How many readings the charts show (one per second, so one minute).
const HISTORY: usize = 60;

/// A chart as two Slint path strings (the line, and the filled area under
/// it), plus the highest value in it.
#[derive(Default, Clone)]
pub struct ChartPaths {
    pub line: String,
    pub area: String,
    pub peak: f32,
}

/// The last minute of readings, for the charts.
#[derive(Default)]
pub struct History {
    cpu: VecDeque<f32>,
    gpu: VecDeque<f32>,
    mem: VecDeque<f32>,
}

pub struct Charts {
    pub cpu: ChartPaths,
    pub gpu: ChartPaths,
    pub mem: ChartPaths,
}

impl History {
    /// Adds the newest reading and returns the charts to draw.
    pub fn push(&mut self, status: &Status) -> Charts {
        fn add(list: &mut VecDeque<f32>, value: f32) {
            if list.len() == HISTORY {
                list.pop_front();
            }
            list.push_back(value);
        }
        add(&mut self.cpu, status.cpu_usage.unwrap_or(0.0));
        add(&mut self.gpu, gpu_usage(status).unwrap_or(0.0));
        add(&mut self.mem, status.memory.map_or(0.0, |m| m.used_percent()));
        Charts {
            cpu: chart(&self.cpu),
            gpu: chart(&self.gpu),
            mem: chart(&self.mem),
        }
    }
}

/// Makes path commands like "M 0 40 L 1.7 32 L 3.4 30 ..." for values 0-100.
/// The chart is 100 wide and 40 high, and y goes down, so 100% is y = 0.
pub fn chart(values: &VecDeque<f32>) -> ChartPaths {
    if values.len() < 2 {
        return ChartPaths::default();
    }
    let step = 100.0 / (HISTORY - 1) as f32;
    // Newest reading on the right edge.
    let start = 100.0 - step * (values.len() - 1) as f32;
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(i, v)| format!("{:.1} {:.1}", start + step * i as f32, 40.0 - v.clamp(0.0, 100.0) * 0.38))
        .collect();
    let line = format!("M {}", points.join(" L "));
    let area = format!("{line} L 100 40 L {start:.1} 40 Z");
    let peak = values.iter().copied().fold(0.0, f32::max);
    ChartPaths { line, area, peak }
}

/// Usage of whichever GPU is working: NVIDIA if it's awake, else Intel.
fn gpu_usage(status: &Status) -> Option<f32> {
    match &status.nvidia {
        Nvidia::Awake(Some(nv)) => Some(nv.load_percent),
        _ => status.intel.and_then(|i| i.busy_percent),
    }
}

// Missing readings become -1, which the window shows as "--".
fn or_missing(value: Option<f32>) -> f32 {
    value.unwrap_or(-1.0)
}

/// The window's mode buttons to the kernel's mode names (the reverse of `perf_mode`).
pub fn kernel_mode(mode: PerfMode) -> Mode {
    match mode {
        PerfMode::Eco => Mode::LowPower,
        PerfMode::Quiet => Mode::Quiet,
        PerfMode::Balanced => Mode::Balanced,
        PerfMode::Performance => Mode::BalancedPerformance,
    }
}

/// The name the window shows for a mode.
pub fn mode_label(mode: Mode) -> &'static str {
    match perf_mode(mode) {
        PerfMode::Eco => "Eco",
        PerfMode::Quiet => "Quiet",
        PerfMode::Balanced => "Balanced",
        PerfMode::Performance => "Performance",
    }
}

pub fn perf_mode(mode: Mode) -> PerfMode {
    match mode {
        Mode::LowPower => PerfMode::Eco,
        Mode::Quiet => PerfMode::Quiet,
        Mode::Balanced => PerfMode::Balanced,
        Mode::BalancedPerformance => PerfMode::Performance,
    }
}

fn fan_mode(mode: sensors::FanMode) -> FanMode {
    match mode {
        sensors::FanMode::Auto => FanMode::Auto,
        sensors::FanMode::Max => FanMode::Max,
        sensors::FanMode::Custom => FanMode::Custom,
    }
}

fn hours_and_minutes(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m} min"),
    }
}

fn battery_info(battery: &Battery) -> BatInfo {
    let status = match battery.charging {
        Charging::Charging => "Charging",
        Charging::Discharging => "On battery",
        Charging::Full => "Fully charged",
        Charging::NotCharging => "Plugged in, not charging",
        Charging::Unknown => "Unknown",
    };
    let time_text = match (battery.charging, battery.minutes_left) {
        (Charging::Charging, Some(m)) => format!("{} to full", hours_and_minutes(m)),
        (Charging::Discharging, Some(m)) => format!("{} left", hours_and_minutes(m)),
        _ => String::new(),
    };
    BatInfo {
        present: true,
        percent: battery.percent,
        status: status.into(),
        plugged: battery.plugged_in,
        watts: battery.watts.abs(),
        time_text: time_text.into(),
        health: or_missing(battery.health_percent),
        cycles: battery.cycles.map_or(-1, |c| c as i32),
        full_mah: battery.full.map_or(0, |f| f as i32),
        design_mah: battery.design.map_or(0, |d| d as i32),
        model: battery.model.clone().unwrap_or_default().into(),
    }
}

/// Copies one reading into the window.
pub fn apply(app: &App, status: &Status, charts: &Charts) {
    let s = &status.sensors;
    let live = app.global::<Live>();

    live.set_temps(Temps {
        cpu: or_missing(s.cpu_temp),
        gpu: or_missing(s.gpu_temp),
        system: or_missing(s.system_temp),
        ram: or_missing(s.ram_temp),
        ssd: or_missing(s.ssd_temp),
    });
    live.set_fans(Fans {
        cpu_rpm: s.cpu_fan_rpm.unwrap_or(0) as i32,
        gpu_rpm: s.gpu_fan_rpm.unwrap_or(0) as i32,
        available: s.fan_mode.is_some(),
    });

    live.set_cpu(CpuInfo {
        usage: or_missing(status.cpu_usage),
        mhz: or_missing(status.cpu_mhz),
        model: nitro::cpu::model_name().unwrap_or_default().into(),
        threads: nitro::cpu::thread_count() as i32,
        chart_line: charts.cpu.line.clone().into(),
        chart_area: charts.cpu.area.clone().into(),
        peak: charts.cpu.peak,
    });

    if let Some(m) = status.memory {
        live.set_mem(MemInfo {
            percent: m.used_percent(),
            used_gb: kb_to_gb(m.used_kb()),
            total_gb: kb_to_gb(m.total_kb),
            available_gb: kb_to_gb(m.available_kb),
            swap_used_gb: kb_to_gb(m.swap_used_kb()),
            swap_total_gb: kb_to_gb(m.swap_total_kb),
            chart_line: charts.mem.line.clone().into(),
            chart_area: charts.mem.area.clone().into(),
            peak: charts.mem.peak,
        });
    }

    live.set_battery(match &status.battery {
        Some(battery) => battery_info(battery),
        None => BatInfo { status: "No battery".into(), ..Default::default() },
    });

    live.set_intel(match status.intel {
        Some(i) => IntelInfo {
            present: true,
            mhz: i.mhz,
            max_mhz: i.max_mhz,
            busy: or_missing(i.busy_percent),
        },
        None => IntelInfo::default(),
    });

    live.set_nvidia(match &status.nvidia {
        Nvidia::Missing => NvInfo::default(),
        Nvidia::Sleeping => NvInfo { present: true, ..Default::default() },
        Nvidia::Awake(None) => NvInfo { present: true, awake: true, ..Default::default() },
        Nvidia::Awake(Some(nv)) => NvInfo {
            present: true,
            awake: true,
            has_stats: true,
            name: nv.name.clone().into(),
            load: nv.load_percent,
            mhz: nv.mhz,
            max_mhz: nv.max_mhz,
            vram_used: nv.vram_used_mb,
            vram_total: nv.vram_total_mb,
            watts: or_missing(nv.watts),
            pstate: nv.pstate.clone().into(),
        },
    });

    live.set_gpu_usage(or_missing(gpu_usage(status)));
    live.set_gpu_chart_line(charts.gpu.line.clone().into());
    live.set_gpu_chart_area(charts.gpu.area.clone().into());
    live.set_gpu_peak(charts.gpu.peak);

    let control = app.global::<Control>();
    control.set_mode_known(s.mode.is_some());
    if let Some(mode) = s.mode {
        control.set_mode(perf_mode(mode));
    }
    if let Some(fans) = s.fan_mode {
        control.set_fan_mode(fan_mode(fans));
        // The custom speed only means something in Custom mode (it reads 0 in Auto).
        if fans == sensors::FanMode::Custom
            && let (Some(cpu), Some(gpu)) = (s.cpu_fan_percent, s.gpu_fan_percent)
        {
            control.set_cpu_fan_setting(cpu.into());
            control.set_gpu_fan_setting(gpu.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_puts_newest_value_on_the_right() {
        let values: VecDeque<f32> = [0.0, 100.0].into_iter().collect();
        let paths = chart(&values);
        assert!(paths.line.ends_with("L 100.0 2.0"), "{}", paths.line);
        assert!(paths.area.ends_with(" Z"));
        assert_eq!(chart(&VecDeque::new()).line, "");
    }

    #[test]
    fn formats_time() {
        assert_eq!(hours_and_minutes(38), "38 min");
        assert_eq!(hours_and_minutes(125), "2 h 5 min");
    }
}
