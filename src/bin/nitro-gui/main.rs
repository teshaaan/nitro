// The NitroSense window. It shows live readings from the laptop, and asks
// nitrod (the root service) to change the mode and fans.
//
// Run it with: cargo run --bin nitro-gui

mod screenshot;
mod view;

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use nitro::Sampler;
use nitro::control::FanSetting;
use nitro::service::{self, Request};
use slint::{ComponentHandle, Timer};

// Pulls in the Rust code that build.rs made from ui/app.slint
// (the `App` window, the `Live` and `Control` globals, and the structs).
slint::include_modules!();

/// How often to read the sensors.
const EVERY: Duration = Duration::from_secs(1);
/// How often (in readings) to check that nitrod is running.
const SERVICE_CHECK: u32 = 5;

fn main() -> Result<(), slint::PlatformError> {
    // `NITRO_SCREENSHOT=out.png` draws the window into a picture and quits,
    // so the design can be checked without opening a window.
    if let Ok(path) = std::env::var("NITRO_SCREENSHOT") {
        screenshot::save(&path);
        return Ok(());
    }

    let app = App::new()?;
    // The Wayland app id: it matches packaging/nitrosense.desktop, so the
    // desktop shows the right name and icon for the window. (It must be set
    // after App::new, which starts Slint, and before the window is shown.)
    slint::set_xdg_app_id("nitrosense")?;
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
        let mut running = service::is_running();
        for count in 1.. {
            let status = sampler.sample();
            let charts = history.push(&status);
            if count % SERVICE_CHECK == 0 {
                running = service::is_running();
            }
            // Runs the closure on the window's thread. It fails once the
            // window is closed, and then this thread stops.
            let sent = weak.upgrade_in_event_loop(move |app| {
                view::apply(&app, &status, &charts);
                app.global::<Control>().set_service_running(running);
            });
            if sent.is_err() {
                break;
            }
            thread::sleep(EVERY);
        }
    });
}

/// Sends the window's requests to nitrod.
fn connect_buttons(app: &App) {
    let requests = start_sending(app.as_weak());
    let control = app.global::<Control>();

    let send = requests.clone();
    control.on_set_mode(move |mode| {
        let _ = send.send(Request::Mode(view::kernel_mode(mode)));
    });

    control.on_set_fans(move |fans, cpu, gpu| {
        let setting = match fans {
            FanMode::Auto => FanSetting::Auto,
            FanMode::Max => FanSetting::Max,
            FanMode::Custom => FanSetting::Custom { cpu: cpu.round() as u8, gpu: gpu.round() as u8 },
        };
        let _ = requests.send(Request::Fans(setting));
    });
}

/// Starts a thread that sends requests to nitrod, so the window never waits
/// on it. Returns the sending end of a channel (a queue between threads).
fn start_sending(weak: slint::Weak<App>) -> mpsc::Sender<Request> {
    let (sender, receiver) = mpsc::channel::<Request>();
    thread::spawn(move || {
        // `recv` waits for the next request; it fails once the window is gone.
        while let Ok(first) = receiver.recv() {
            // Dragging a slider queues lots of requests. Only the newest
            // mode and the newest fan setting matter, so skip the rest.
            let (mut mode, mut fans) = (None, None);
            for request in std::iter::once(first).chain(receiver.try_iter()) {
                match request {
                    Request::Mode(_) => mode = Some(request),
                    Request::Fans(_) => fans = Some(request),
                }
            }
            for request in [mode, fans].into_iter().flatten() {
                let message = match service::send(request) {
                    Ok(()) => done_message(request),
                    Err(error) => error,
                };
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || notify(&weak, &message));
            }
        }
    });
    sender
}

fn done_message(request: Request) -> String {
    match request {
        Request::Mode(mode) => format!("Mode set to {}.", view::mode_label(mode)),
        Request::Fans(FanSetting::Auto) => "Fans set to automatic.".to_string(),
        Request::Fans(FanSetting::Max) => "Fans set to maximum.".to_string(),
        Request::Fans(FanSetting::Custom { cpu, gpu }) => {
            let floor = nitro::control::MIN_FAN_PERCENT;
            format!("Fans set to custom: CPU {}%, GPU {}%.", cpu.max(floor), gpu.max(floor))
        }
    }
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
