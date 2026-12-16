use std::fs;
use std::path::PathBuf;

// Look through /sys/class/hwmon/ and find the folder whose "name" file says "acer"
fn find_acer_sensors() -> Option<PathBuf> {
    for entry in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let path = entry.path();
        let name = fs::read_to_string(path.join("name")).unwrap_or_default();
        if name.trim() == "acer" {
            return Some(path);
        }
    }
    None
}

// Read a file and turn its text into a number
fn read_number(path: PathBuf) -> Option<i64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn main() {
    let mode = fs::read_to_string("/sys/firmware/acpi/platform_profile")
        .unwrap_or_else(|_| "unknown".to_string());
    println!("Mode: {}", mode.trim());

    let Some(acer) = find_acer_sensors() else {
        println!("Acer sensors not found. Is predator_v4=1 turned on?");
        return;
    };

    for i in 1..=3 {
        if let Some(t) = read_number(acer.join(format!("temp{i}_input"))) {
            println!("Temp {i}: {} °C", t / 1000);
        }
    }
    for i in 1..=2 {
        if let Some(rpm) = read_number(acer.join(format!("fan{i}_input"))) {
            println!("Fan {i}: {rpm} RPM");
        }
    }
}
