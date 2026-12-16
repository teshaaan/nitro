// nitrod: the NitroSense service. It runs as root (started by systemd) and is
// the only program that changes the performance mode and the fans. The app
// and the `nitro` command ask it over D-Bus (see src/service.rs).
//
// Safety: the fans go back to automatic when nitrod starts, when it stops,
// and if it panics. If it's killed or crashes hard, systemd runs
// `nitrod --fans-auto` afterwards (ExecStopPost in packaging/nitrod.service).

use std::future::pending;
use std::thread;
use std::time::Duration;

use nitro::control::{self, FanSetting, Fans};
use nitro::sensors::{self, FanMode, Mode};
use nitro::service::{BUS_NAME, PATH};
use zbus::fdo;

/// In Custom mode the firmware stops speeding the fans up when it gets hot.
/// If the CPU or GPU reaches this, nitrod gives control back to the firmware.
const TOO_HOT: f32 = 90.0;

/// Watches the temperatures while the fans are in Custom mode.
fn start_heat_guard() {
    thread::spawn(|| {
        loop {
            thread::sleep(Duration::from_secs(2));
            let s = sensors::read();
            let hottest = s.cpu_temp.into_iter().chain(s.gpu_temp).fold(0.0, f32::max);
            if s.fan_mode == Some(FanMode::Custom) && hottest >= TOO_HOT {
                eprintln!("{hottest:.0} °C with custom fan speed: switching the fans back to automatic.");
                fans_auto();
            }
        }
    });
}

/// Puts the fans back to automatic, if there's fan control at all.
fn fans_auto() {
    match Fans::find() {
        Ok(fans) => match fans.auto() {
            Ok(()) => eprintln!("Fans set to automatic."),
            Err(error) => eprintln!("Couldn't set the fans to automatic: {error}"),
        },
        Err(control::Error::NoFanControl) => {}
        Err(error) => eprintln!("{error}"),
    }
}

/// Turns a control error into a D-Bus error the caller sees.
fn failed(error: control::Error) -> fdo::Error {
    eprintln!("{error}");
    fdo::Error::Failed(error.to_string())
}

struct Service;

// The `interface` macro turns these methods into D-Bus methods
// (set_mode becomes SetMode, and so on).
#[zbus::interface(name = "io.github.teshaaan.Nitro1")]
impl Service {
    fn set_mode(&self, mode: &str) -> fdo::Result<()> {
        let mode = Mode::from_kernel_name(mode)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("Unknown mode: {mode}")))?;
        control::set_mode(mode).map_err(failed)?;
        eprintln!("Mode set to {}.", mode.kernel_name());
        Ok(())
    }

    fn set_fans_auto(&self) -> fdo::Result<()> {
        set_fans(FanSetting::Auto)
    }

    fn set_fans_max(&self) -> fdo::Result<()> {
        set_fans(FanSetting::Max)
    }

    fn set_fans_custom(&self, cpu: u8, gpu: u8) -> fdo::Result<()> {
        set_fans(FanSetting::Custom { cpu, gpu })
    }
}

fn set_fans(setting: FanSetting) -> fdo::Result<()> {
    Fans::find().and_then(|fans| fans.set(setting)).map_err(failed)?;
    eprintln!("Fans set to {setting:?}.");
    Ok(())
}

/// True when running as root. /proc/self belongs to whoever runs this program.
fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

fn main() {
    if !is_root() {
        eprintln!("nitrod must run as root. It's started by systemd: sudo systemctl start nitrod");
        std::process::exit(1);
    }

    // `nitrod --fans-auto`: just put the fans back and stop (for systemd).
    if std::env::args().any(|arg| arg == "--fans-auto") {
        fans_auto();
        return;
    }

    // If anything panics, put the fans back before the program dies.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        fans_auto();
        default_hook(info);
    }));

    // When systemd stops us (SIGTERM) or Ctrl+C is pressed: fans back, then exit.
    ctrlc::set_handler(|| {
        fans_auto();
        std::process::exit(0);
    })
    .expect("couldn't set up the stop handler");

    // Start from a known state.
    fans_auto();
    start_heat_guard();

    let result = zbus::block_on(async {
        let _connection = zbus::connection::Builder::system()
            .name(BUS_NAME)
            .serve_at(PATH, Service)
            .build()
            .await?;
        eprintln!("nitrod is running.");
        // Wait forever; zbus answers requests in the background.
        pending::<()>().await;
        Ok::<(), zbus::Error>(())
    });

    if let Err(error) = result {
        eprintln!("nitrod couldn't start: {error}");
        fans_auto();
        std::process::exit(1);
    }
}
