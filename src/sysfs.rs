// Small helpers for reading the text files in /sys and /proc.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

/// Reads a file and trims the newline at the end. `None` if it can't be read.
pub fn read_text(path: impl AsRef<Path>) -> Option<String> {
    Some(fs::read_to_string(path).ok()?.trim().to_string())
}

/// Reads a file that holds one number, like "54000".
/// `T` can be any number type (u32, i64, f32, ...): that's what `FromStr` means.
pub fn read_number<T: FromStr>(path: impl AsRef<Path>) -> Option<T> {
    read_text(path)?.parse().ok()
}

/// Finds the folder in `dir` (usually /sys/class/hwmon) whose `name` file
/// says `name`. The folder numbers change between boots, so we search by name.
pub fn find_hwmon(dir: impl AsRef<Path>, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| read_text(path.join("name")).as_deref() == Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hwmon_by_name() {
        let dir = std::env::temp_dir().join(format!("nitro-test-hwmon-{}", std::process::id()));
        for (folder, name) in [("hwmon0", "ACAD"), ("hwmon8", "acer")] {
            fs::create_dir_all(dir.join(folder)).unwrap();
            fs::write(dir.join(folder).join("name"), format!("{name}\n")).unwrap();
        }
        assert_eq!(find_hwmon(&dir, "acer"), Some(dir.join("hwmon8")));
        assert_eq!(find_hwmon(&dir, "missing"), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
