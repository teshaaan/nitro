// The Nitro window, as a mockup: the numbers are fake and clicks only
// print what they would do. Nothing here reads or writes /sys.
//
// Run it with: cargo run --bin nitro-gui

mod screenshot;

use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

// Pulls in the Rust code that build.rs made from ui/app.slint
// (the `App` window and the `PerfMode` and `FanMode` enums).
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    // `NITRO_SCREENSHOT=out.png` draws the window into a picture and quits,
    // so the design can be checked without opening a window.
    if let Ok(path) = std::env::var("NITRO_SCREENSHOT") {
        screenshot::save(&path);
        return Ok(());
    }

    let app = App::new()?;

    // Print what each click would do. Later these will ask nitrod instead.
    app.on_mode_picked(|mode| println!("Would set performance mode: {mode:?}"));
    app.on_fan_mode_picked(|fan| println!("Would set fans to: {fan:?}"));
    app.on_fan_speed_changed(|cpu, gpu| println!("Would set fan speed: CPU {cpu}%, GPU {gpu}%"));

    // Every half second, make up new numbers so the gauges move.
    // `as_weak()` gives a handle that doesn't keep the window alive by itself.
    let weak = app.as_weak();
    let mut t: f32 = 0.0;
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(500), move || {
        t += 0.5;
        if let Some(app) = weak.upgrade() {
            fake_update(&app, t);
        }
    });

    app.run()
}

// Fake temperatures and fan speeds that react to the mode you pick.
fn fake_update(app: &App, t: f32) {
    let extra_heat = match app.get_mode() {
        PerfMode::Eco => -8.0,
        PerfMode::Quiet => -4.0,
        PerfMode::Balanced => 0.0,
        PerfMode::Performance => 12.0,
    };
    let cpu = 55.0 + extra_heat + 6.0 * (t * 0.4).sin();
    let gpu = 52.0 + extra_heat + 5.0 * (t * 0.3).cos();
    app.set_cpu_temp(cpu);
    app.set_gpu_temp(gpu);
    app.set_sys_temp(46.0 + (t * 0.1).sin());

    // Roughly what the real test showed: 30% ≈ 2700 RPM, max ≈ 7900 RPM.
    let (cpu_rpm, gpu_rpm) = match app.get_fan_mode() {
        FanMode::Auto => (cpu * 50.0, gpu * 49.0),
        FanMode::Max => (7898.0, 7384.0),
        FanMode::Custom => (app.get_cpu_fan() * 79.0, app.get_gpu_fan() * 74.0),
    };
    app.set_cpu_rpm(cpu_rpm as i32);
    app.set_gpu_rpm(gpu_rpm as i32);
}
