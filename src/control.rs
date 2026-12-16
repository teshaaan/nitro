// Changing the performance mode and the fans. This is the only part of the
// library that writes, so the safety rules live here:
//   - a custom fan speed is never below 30%;
//   - if setting the fans fails half-way, they go back to automatic.
//
// Writing needs root. Only nitrod (the service) calls these.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::sensors::Mode;
use crate::sysfs::{find_hwmon, read_number};

pub const PROFILE: &str = "/sys/firmware/acpi/platform_profile";
/// The lowest custom fan speed we allow, in percent.
pub const MIN_FAN_PERCENT: u8 = 30;

/// What to tell the fans to do.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FanSetting {
    Auto,
    Max,
    /// Speeds in percent, for the CPU fan and the GPU fan.
    Custom { cpu: u8, gpu: u8 },
}

/// What can go wrong. `Display` (below) turns it into a sentence.
#[derive(Debug)]
pub enum Error {
    /// The patched driver isn't loaded, so there are no pwm files.
    NoFanControl,
    /// Writing a file failed.
    Write { file: PathBuf, source: io::Error },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Error::NoFanControl => write!(f, "fan control isn't available (the patched driver isn't loaded)"),
            Error::Write { file, source } => write!(f, "couldn't write {}: {source}", file.display()),
        }
    }
}

impl std::error::Error for Error {}

fn write(file: &Path, value: impl fmt::Display) -> Result<(), Error> {
    fs::write(file, value.to_string()).map_err(|source| Error::Write { file: file.to_path_buf(), source })
}

/// Percent (30-100) to the driver's 0-255 scale. Rounds up, because the
/// driver rounds down when it turns it back into percent: 30% -> 77 -> 30%.
pub fn percent_to_pwm(percent: u8) -> u8 {
    let percent = percent.clamp(MIN_FAN_PERCENT, 100) as u32;
    (percent * 255).div_ceil(100) as u8
}

/// The driver's 0-255 scale to the nearest percent.
pub fn pwm_to_percent(pwm: u8) -> u8 {
    ((pwm as u32 * 100 + 127) / 255) as u8
}

pub fn set_mode(mode: Mode) -> Result<(), Error> {
    set_mode_at(Path::new(PROFILE), mode)
}

pub fn set_mode_at(file: &Path, mode: Mode) -> Result<(), Error> {
    write(file, mode.kernel_name())
}

/// The fan files in the "acer" hwmon folder.
pub struct Fans {
    dir: PathBuf,
}

impl Fans {
    /// Finds the fans. Fails if the patched driver isn't loaded.
    pub fn find() -> Result<Fans, Error> {
        let dir = find_hwmon("/sys/class/hwmon", "acer").ok_or(Error::NoFanControl)?;
        Fans::at(dir)
    }

    /// Uses the fan files in `dir` (the tests use a fake folder).
    pub fn at(dir: impl Into<PathBuf>) -> Result<Fans, Error> {
        let dir = dir.into();
        if !dir.join("pwm1_enable").exists() {
            return Err(Error::NoFanControl);
        }
        Ok(Fans { dir })
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Puts both fans back to automatic. Tries both even if one fails.
    pub fn auto(&self) -> Result<(), Error> {
        let first = write(&self.file("pwm1_enable"), 2);
        let second = write(&self.file("pwm2_enable"), 2);
        first.and(second)
    }

    pub fn set(&self, setting: FanSetting) -> Result<(), Error> {
        match setting {
            FanSetting::Auto => self.auto(),
            FanSetting::Max => self.all_or_auto(|| {
                write(&self.file("pwm1_enable"), 0)?;
                write(&self.file("pwm2_enable"), 0)
            }),
            FanSetting::Custom { cpu, gpu } => {
                let speeds = [("pwm1", percent_to_pwm(cpu)), ("pwm2", percent_to_pwm(gpu))];
                // In auto mode the firmware's stored custom speed is 0, so we
                // set the speed *before* switching to custom. Otherwise the
                // fans would get 0% for a moment. The firmware may ignore this
                // first write while in auto, so it's allowed to fail...
                for (file, pwm) in speeds {
                    let _ = write(&self.file(file), pwm);
                }
                self.all_or_auto(|| {
                    write(&self.file("pwm1_enable"), 1)?;
                    write(&self.file("pwm2_enable"), 1)?;
                    // ...and we set it again once we're in custom mode.
                    for (file, pwm) in speeds {
                        write(&self.file(file), pwm)?;
                    }
                    Ok(())
                })
            }
        }
    }

    /// Runs `steps`. If any step fails, puts the fans back to auto.
    /// `impl Fn() -> ...` means "any function or closure that returns this".
    fn all_or_auto(&self, steps: impl Fn() -> Result<(), Error>) -> Result<(), Error> {
        steps().inspect_err(|_| {
            let _ = self.auto();
        })
    }

    /// The custom speed setting of each fan, in percent.
    pub fn custom_percent(&self) -> (Option<u8>, Option<u8>) {
        let read = |file: &str| read_number::<u8>(self.file(file)).map(pwm_to_percent);
        (read("pwm1"), read("pwm2"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_fans(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nitro-test-fans-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        for (file, value) in [("pwm1_enable", "2"), ("pwm2_enable", "2"), ("pwm1", "0"), ("pwm2", "0")] {
            fs::write(dir.join(file), value).unwrap();
        }
        dir
    }

    fn read(dir: &Path, file: &str) -> String {
        fs::read_to_string(dir.join(file)).unwrap()
    }

    #[test]
    fn percent_round_trips_through_the_driver_scale() {
        assert_eq!(percent_to_pwm(30), 77);
        assert_eq!(percent_to_pwm(50), 128);
        assert_eq!(percent_to_pwm(100), 255);
        // The driver turns pwm back into percent by rounding down.
        for percent in MIN_FAN_PERCENT..=100 {
            let pwm = percent_to_pwm(percent) as u32;
            assert_eq!(pwm * 100 / 255, percent as u32, "{percent}%");
        }
    }

    #[test]
    fn never_below_thirty_percent() {
        assert_eq!(percent_to_pwm(0), 77);
        assert_eq!(percent_to_pwm(29), 77);
        assert_eq!(percent_to_pwm(200), 255);
    }

    #[test]
    fn custom_sets_speed_and_mode() {
        let dir = fake_fans("custom");
        let fans = Fans::at(&dir).unwrap();
        fans.set(FanSetting::Custom { cpu: 10, gpu: 70 }).unwrap();
        assert_eq!(read(&dir, "pwm1_enable"), "1");
        assert_eq!(read(&dir, "pwm2_enable"), "1");
        assert_eq!(read(&dir, "pwm1"), "77"); // 10% was raised to 30%
        assert_eq!(read(&dir, "pwm2"), "179");
        assert_eq!(fans.custom_percent(), (Some(30), Some(70)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn max_and_auto() {
        let dir = fake_fans("max");
        let fans = Fans::at(&dir).unwrap();
        fans.set(FanSetting::Max).unwrap();
        assert_eq!(read(&dir, "pwm1_enable"), "0");
        fans.set(FanSetting::Auto).unwrap();
        assert_eq!(read(&dir, "pwm1_enable"), "2");
        assert_eq!(read(&dir, "pwm2_enable"), "2");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failure_goes_back_to_auto() {
        let dir = fake_fans("fail");
        let fans = Fans::at(&dir).unwrap();
        // Make the GPU fan's speed file impossible to write (a folder, not a file).
        fs::remove_file(dir.join("pwm2")).unwrap();
        fs::create_dir(dir.join("pwm2")).unwrap();
        assert!(fans.set(FanSetting::Custom { cpu: 50, gpu: 50 }).is_err());
        assert_eq!(read(&dir, "pwm1_enable"), "2");
        assert_eq!(read(&dir, "pwm2_enable"), "2");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn no_pwm_files_means_no_fan_control() {
        let dir = std::env::temp_dir().join(format!("nitro-test-nofans-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert!(matches!(Fans::at(&dir), Err(Error::NoFanControl)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn writes_the_mode_name() {
        let file = std::env::temp_dir().join(format!("nitro-test-profile-{}", std::process::id()));
        set_mode_at(&file, Mode::Quiet).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "quiet");
        fs::remove_file(file).unwrap();
    }
}
