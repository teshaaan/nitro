// Temperatures, fan speeds, the performance mode and the fan mode.
// Everything here only reads.

use crate::sysfs::{find_hwmon, read_number, read_text};

const HWMON: &str = "/sys/class/hwmon";
const PROFILE: &str = "/sys/firmware/acpi/platform_profile";

/// The firmware's performance modes that work on the ANV15-51.
/// ("performance" is left out: the firmware rejects it.)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    LowPower,
    Quiet,
    Balanced,
    BalancedPerformance,
}

impl Mode {
    /// The name the kernel uses in platform_profile.
    pub fn kernel_name(self) -> &'static str {
        match self {
            Mode::LowPower => "low-power",
            Mode::Quiet => "quiet",
            Mode::Balanced => "balanced",
            Mode::BalancedPerformance => "balanced-performance",
        }
    }

    pub fn from_kernel_name(name: &str) -> Option<Mode> {
        match name {
            "low-power" => Some(Mode::LowPower),
            "quiet" => Some(Mode::Quiet),
            "balanced" => Some(Mode::Balanced),
            "balanced-performance" => Some(Mode::BalancedPerformance),
            _ => None,
        }
    }
}

/// What the fans are doing, from pwmN_enable (2 = auto, 1 = custom, 0 = max).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FanMode {
    Auto,
    Max,
    Custom,
}

impl FanMode {
    pub fn from_enable(value: u8) -> Option<FanMode> {
        match value {
            2 => Some(FanMode::Auto),
            1 => Some(FanMode::Custom),
            0 => Some(FanMode::Max),
            _ => None,
        }
    }
}

/// Everything here is an `Option`: `None` means "this laptop doesn't have it"
/// or "couldn't read it right now".
#[derive(Debug, Clone, Default)]
pub struct Sensors {
    pub cpu_temp: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub system_temp: Option<f32>,
    pub ram_temp: Option<f32>,
    pub ssd_temp: Option<f32>,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
    pub mode: Option<Mode>,
    /// `None` when the patched driver isn't loaded (no pwm files).
    pub fan_mode: Option<FanMode>,
    /// The fans' custom speed setting, in percent.
    pub cpu_fan_percent: Option<u8>,
    pub gpu_fan_percent: Option<u8>,
}

pub fn read() -> Sensors {
    // Temperatures are in millidegrees: 54000 means 54 °C.
    let temp = |hwmon: &str, file: &str| -> Option<f32> {
        let dir = find_hwmon(HWMON, hwmon)?;
        Some(read_number::<f32>(dir.join(file))? / 1000.0)
    };

    let mut sensors = Sensors {
        ram_temp: temp("spd5118", "temp1_input"),
        ssd_temp: temp("nvme", "temp1_input"),
        mode: read_text(PROFILE).and_then(|name| Mode::from_kernel_name(&name)),
        ..Default::default()
    };

    if let Some(acer) = find_hwmon(HWMON, "acer") {
        let milli = |file: &str| read_number::<f32>(acer.join(file)).map(|t| t / 1000.0);
        sensors.cpu_temp = milli("temp1_input");
        // Reads 0 while the NVIDIA GPU is asleep, which means "no reading".
        sensors.gpu_temp = milli("temp2_input").filter(|t| *t > 0.0);
        sensors.system_temp = milli("temp3_input");
        sensors.cpu_fan_rpm = read_number(acer.join("fan1_input"));
        sensors.gpu_fan_rpm = read_number(acer.join("fan2_input"));
        sensors.fan_mode = read_number(acer.join("pwm1_enable")).and_then(FanMode::from_enable);
        // The custom speed only means something in Custom mode, and each of
        // these reads is a slow firmware call (about 25 ms), so skip them otherwise.
        if sensors.fan_mode == Some(FanMode::Custom) {
            let percent = |file: &str| read_number::<u8>(acer.join(file)).map(crate::control::pwm_to_percent);
            sensors.cpu_fan_percent = percent("pwm1");
            sensors.gpu_fan_percent = percent("pwm2");
        }
    }
    sensors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_names_round_trip() {
        for mode in [Mode::LowPower, Mode::Quiet, Mode::Balanced, Mode::BalancedPerformance] {
            assert_eq!(Mode::from_kernel_name(mode.kernel_name()), Some(mode));
        }
        // The firmware rejects "performance", so we never offer it.
        assert_eq!(Mode::from_kernel_name("performance"), None);
    }

    #[test]
    fn fan_mode_from_enable() {
        assert_eq!(FanMode::from_enable(2), Some(FanMode::Auto));
        assert_eq!(FanMode::from_enable(1), Some(FanMode::Custom));
        assert_eq!(FanMode::from_enable(0), Some(FanMode::Max));
        assert_eq!(FanMode::from_enable(7), None);
    }
}
