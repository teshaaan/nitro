// The Nitro window. It shows real readings from the laptop.
// Changing modes and fans isn't wired up yet: that needs the nitrod service,
// so for now the buttons only say what they would do.
//
// Run it with: cargo run --bin nitro-gui

mod screenshot;
mod view;

use std::thread;
use std::time::Duration;

use nitro::Sampler;
use slint::{ComponentHandle, Timer};

// Pulls in the Rust code that build.rs made from ui/app.slint
// (the `App` window, the `Live` and `Control` globals, and the structs).
slint::include_modules!();

/// How often to read the sensors.
const EVERY: Duration = Duration::from_secs(1);

fn main() -> Result<(), slint::PlatformError> {
    // `NITRO_SCREENSHOT=out.png` draws the window into a picture and quits,
    // so the design can be checked without opening a window.
    if let Ok(path) = std::env::var("NITRO_SCREENSHOT") {
        screenshot::save(&path);
        return Ok(());
    }

    let app = App::new()?;
    connect_buttons(&app);
    start_reading(&app);
    app.run()
}

/// Reads the sensors on a background thread, so slow reads (like nvidia-smi)
/// never freeze the window. Each reading is sent over to the window's thread.
fn start_reading(app: &App) {
    let weak = app.as_weak();
    thread::spawn(move || {
        let mut sampler = Sampler::default();
        let mut history = view::History::default();
        loop {
            let status = sampler.sample();
            let charts = history.push(&status);
            // Runs the closure on the window's thread. It fails once the
            // window is closed, and then this thread stops.
            let sent = weak.upgrade_in_event_loop(move |app| view::apply(&app, &status, &charts));
            if sent.is_err() {
                break;
            }
            thread::sleep(EVERY);
        }
    });
}

/// For now, buttons only print and show a message. Nothing is changed.
fn connect_buttons(app: &App) {
    let control = app.global::<Control>();

    let weak = app.as_weak();
    control.on_set_mode(move |mode| {
        println!("Would set performance mode: {mode:?}");
        notify(&weak, "Changing modes needs the nitro service (next step). Nothing was changed.");
    });

    let weak = app.as_weak();
    control.on_set_fan_mode(move |fans| {
        println!("Would set fans to: {fans:?}");
        notify(&weak, "Fan control needs the nitro service (next step). Nothing was changed.");
    });

    control.on_set_fan_speed(|cpu, gpu| println!("Would set fan speed: CPU {cpu}%, GPU {gpu}%"));
}

/// Shows a message at the bottom of the window for a few seconds.
fn notify(weak: &slint::Weak<App>, text: &str) {
    let Some(app) = weak.upgrade() else { return };
    app.global::<Control>().set_notice(text.into());
    let weak = weak.clone();
    Timer::single_shot(Duration::from_secs(4), move || {
        if let Some(app) = weak.upgrade() {
            app.global::<Control>().set_notice("".into());
        }
    });
}
