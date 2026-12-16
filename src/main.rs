// `cargo run`: prints everything the nitro library can read, once.

use std::thread::sleep;
use std::time::Duration;

use nitro::gpu::Nvidia;
use nitro::memory::kb_to_gb;
use nitro::Sampler;

// Shows an optional number, or "--" when it's missing.
fn show(value: Option<f32>, unit: &str) -> String {
    match value {
        Some(v) => format!("{v:.0}{unit}"),
        None => "--".to_string(),
    }
}

fn main() {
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
