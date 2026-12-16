// The `nitro` command.
//   nitro                    print every reading once
//   nitro mode quiet         change the performance mode
//   nitro fans auto|max      let the laptop control the fans, or run them flat out
//   nitro fans 60 [70]       custom speed in percent for the CPU [and GPU] fan
// Changes go through nitrod, the service that runs as root.

use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use nitro::Sampler;
use nitro::control::{FanSetting, MIN_FAN_PERCENT};
use nitro::gpu::Nvidia;
use nitro::memory::kb_to_gb;
use nitro::sensors::Mode;
use nitro::service::{self, Request};

const USAGE: &str = "Usage:
  nitro                    print every reading
  nitro mode <name>        eco, quiet, balanced or performance
  nitro fans auto          the laptop controls the fans
  nitro fans max           both fans at full speed
  nitro fans <cpu> [gpu]   custom speed in percent (30-100)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A Vec<String> can't be matched against "text" directly, so make a
    // list of &str first.
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let request = match args.as_slice() {
        [] => {
            print_status();
            return ExitCode::SUCCESS;
        }
        ["mode", name] => parse_mode(name).map(Request::Mode),
        ["fans", "auto"] => Ok(Request::Fans(FanSetting::Auto)),
        ["fans", "max"] => Ok(Request::Fans(FanSetting::Max)),
        ["fans", cpu] => parse_percent(cpu).map(|cpu| Request::Fans(FanSetting::Custom { cpu, gpu: cpu })),
        ["fans", cpu, gpu] => parse_percent(cpu)
            .and_then(|cpu| Ok(Request::Fans(FanSetting::Custom { cpu, gpu: parse_percent(gpu)? }))),
        ["help" | "-h" | "--help"] => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => Err(USAGE.to_string()),
    };

    match request.and_then(service::send) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Takes the names the app shows (eco, performance) and the kernel's names.
fn parse_mode(name: &str) -> Result<Mode, String> {
    match name {
        "eco" => Ok(Mode::LowPower),
        "performance" => Ok(Mode::BalancedPerformance),
        other => Mode::from_kernel_name(other)
            .ok_or_else(|| format!("Unknown mode: {other}. Use eco, quiet, balanced or performance.")),
    }
}

fn parse_percent(text: &str) -> Result<u8, String> {
    let percent: u8 = text.trim_end_matches('%').parse().map_err(|_| format!("Not a percent: {text}"))?;
    if !(MIN_FAN_PERCENT..=100).contains(&percent) {
        return Err(format!("Fan speed must be {MIN_FAN_PERCENT}-100%, not {percent}%."));
    }
    Ok(percent)
}

// Shows an optional number, or "--" when it's missing.
fn show(value: Option<f32>, unit: &str) -> String {
    match value {
        Some(v) => format!("{v:.0}{unit}"),
        None => "--".to_string(),
    }
}

fn print_status() {
    let mut sampler = Sampler::default();
    sampler.sample(); // CPU and Intel GPU usage need two readings...
    sleep(Duration::from_millis(500)); // ...taken a moment apart.
    let status = sampler.sample();
    let s = &status.sensors;

    println!("Mode:    {:?}", s.mode);
    println!("Fans:    {:?} (None = patched driver not loaded)", s.fan_mode);
    println!(
        "Temps:   CPU {}  GPU {}  System {}  RAM {}  SSD {}",
        show(s.cpu_temp, "°C"),
        show(s.gpu_temp, "°C"),
        show(s.system_temp, "°C"),
        show(s.ram_temp, "°C"),
        show(s.ssd_temp, "°C"),
    );
    println!(
        "Fan RPM: CPU {}  GPU {}",
        show(s.cpu_fan_rpm.map(|r| r as f32), ""),
        show(s.gpu_fan_rpm.map(|r| r as f32), ""),
    );
    println!("CPU:     {} used, {}", show(status.cpu_usage, "%"), show(status.cpu_mhz, " MHz"));

    if let Some(m) = status.memory {
        println!(
            "RAM:     {:.1} / {:.1} GB ({:.0}%), swap {:.1} GB",
            kb_to_gb(m.used_kb()),
            kb_to_gb(m.total_kb),
            m.used_percent(),
            kb_to_gb(m.swap_used_kb()),
        );
    }
    if let Some(b) = &status.battery {
        println!(
            "Battery: {:.0}% {:?}, {:.1} W, {} min left, health {}, {} cycles",
            b.percent,
            b.charging,
            b.watts,
            b.minutes_left.map_or("--".into(), |m| m.to_string()),
            show(b.health_percent, "%"),
            b.cycles.map_or("--".into(), |c| c.to_string()),
        );
    }
    if let Some(i) = status.intel {
        println!("Intel:   {} / {} MHz, {} busy", i.mhz, i.max_mhz, show(i.busy_percent, "%"));
    }
    match &status.nvidia {
        Nvidia::Missing => println!("NVIDIA:  not found"),
        Nvidia::Sleeping => println!("NVIDIA:  sleeping (saving power)"),
        Nvidia::Awake(None) => println!("NVIDIA:  awake, but nvidia-smi didn't answer"),
        Nvidia::Awake(Some(n)) => println!(
            "NVIDIA:  {} {:.0}% load, {} / {} MHz, {} / {} MB VRAM, {} {}",
            n.name,
            n.load_percent,
            n.mhz,
            n.max_mhz,
            n.vram_used_mb,
            n.vram_total_mb,
            show(n.watts, " W"),
            n.pstate,
        ),
    }
}
