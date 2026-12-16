// Battery level, charging, power, time left and health.

use std::fs;
use std::path::Path;

use crate::sysfs::{read_number, read_text};

const POWER_SUPPLY: &str = "/sys/class/power_supply";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Charging {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    pub percent: f32,
    pub charging: Charging,
    pub plugged_in: bool,
    /// Power going in or out, in watts.
    pub watts: f32,
    /// Minutes until empty (on battery) or full (charging).
    pub minutes_left: Option<u32>,
    /// How much it holds now compared with when it was new, in percent.
    pub health_percent: Option<f32>,
    pub cycles: Option<u32>,
    /// Capacity now and when new, in mAh (or mWh on batteries that report energy).
    pub full: Option<u32>,
    pub design: Option<u32>,
    pub model: Option<String>,
}

pub fn read() -> Option<Battery> {
    read_from(Path::new(POWER_SUPPLY))
}

/// Reads the first battery in `dir`. Split out from `read()` so the tests can
/// point it at a fake folder.
pub fn read_from(dir: &Path) -> Option<Battery> {
    let mut battery_dir = None;
    let mut plugged_in = false;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        match read_text(path.join("type")).as_deref() {
            Some("Battery") if battery_dir.is_none() => battery_dir = Some(path),
            Some("Mains") => plugged_in |= read_number::<u8>(path.join("online")) == Some(1),
            _ => {}
        }
    }
    let bat = battery_dir?;
    let num = |file: &str| read_number::<f64>(bat.join(file));

    let charging = match read_text(bat.join("status")).as_deref() {
        Some("Charging") => Charging::Charging,
        Some("Discharging") => Charging::Discharging,
        Some("Full") => Charging::Full,
        Some("Not charging") => Charging::NotCharging,
        _ => Charging::Unknown,
    };

    // Batteries report either charge (µAh, µA) or energy (µWh, µW).
    // Both work the same way for "how long is left".
    let (now, full, design, rate, watts) = if let Some(now) = num("energy_now") {
        let power = num("power_now").unwrap_or(0.0);
        (now, num("energy_full"), num("energy_full_design"), power, power / 1e6)
    } else {
        let current = num("current_now").unwrap_or(0.0);
        let volts = num("voltage_now").unwrap_or(0.0) / 1e6;
        let watts = current / 1e6 * volts;
        (num("charge_now")?, num("charge_full"), num("charge_full_design"), current, watts)
    };

    let minutes_left = match (charging, full) {
        _ if rate <= 0.0 => None,
        (Charging::Discharging, _) => Some(now / rate * 60.0),
        (Charging::Charging, Some(full)) => Some((full - now).max(0.0) / rate * 60.0),
        _ => None,
    }
    .map(|m| m.round() as u32);

    let percent = num("capacity")
        .or_else(|| full.map(|full| now * 100.0 / full))
        .unwrap_or(0.0);

    Some(Battery {
        percent: percent as f32,
        charging,
        plugged_in,
        watts: watts as f32,
        minutes_left,
        health_percent: match (full, design) {
            (Some(full), Some(design)) if design > 0.0 => Some((full * 100.0 / design) as f32),
            _ => None,
        },
        cycles: read_number(bat.join("cycle_count")),
        // µAh to mAh (or µWh to mWh).
        full: full.map(|f| (f / 1000.0) as u32),
        design: design.map(|d| (d / 1000.0) as u32),
        model: read_text(bat.join("model_name")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Makes a fake /sys/class/power_supply with a charger and a battery.
    fn fake_supply(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nitro-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("ACAD")).unwrap();
        fs::write(dir.join("ACAD/type"), "Mains\n").unwrap();
        fs::write(dir.join("ACAD/online"), "1\n").unwrap();
        fs::create_dir_all(dir.join("BAT1")).unwrap();
        for (file, value) in files {
            fs::write(dir.join("BAT1").join(file), format!("{value}\n")).unwrap();
        }
        dir
    }

    #[test]
    fn reads_a_charging_battery() {
        // Numbers from the real ANV15-51 battery.
        let dir = fake_supply(
            "charging",
            &[
                ("type", "Battery"),
                ("status", "Charging"),
                ("capacity", "28"),
                ("charge_now", "878000"),
                ("charge_full", "3124000"),
                ("charge_full_design", "3733000"),
                ("current_now", "3585000"),
                ("voltage_now", "16766000"),
                ("cycle_count", "386"),
            ],
        );
        let battery = read_from(&dir).unwrap();
        assert_eq!(battery.charging, Charging::Charging);
        assert!(battery.plugged_in);
        assert_eq!(battery.percent, 28.0);
        assert_eq!(battery.watts.round(), 60.0);
        assert_eq!(battery.minutes_left, Some(38)); // (3124 - 878) / 3585 hours
        assert_eq!(battery.health_percent.map(f32::round), Some(84.0));
        assert_eq!(battery.cycles, Some(386));
        assert_eq!(battery.full, Some(3124));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn no_battery_gives_none() {
        let dir = fake_supply("nobattery", &[("type", "USB")]);
        assert_eq!(read_from(&dir), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
