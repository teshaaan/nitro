// CPU usage, clock speed and name.

use std::fs;

use crate::sysfs::read_number;

/// How much time the CPU has spent busy and in total, from /proc/stat.
/// Usage is worked out from two of these taken a moment apart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuTimes {
    pub busy: u64,
    pub total: u64,
}

/// Reads the first line of /proc/stat, which looks like:
/// `cpu  user nice system idle iowait irq softirq steal ...`
pub fn parse_stat(text: &str) -> Option<CpuTimes> {
    let line = text.lines().next()?;
    let numbers: Vec<u64> = line
        .split_whitespace()
        .skip(1) // skip the word "cpu"
        .filter_map(|n| n.parse().ok())
        .collect();
    if numbers.len() < 5 {
        return None;
    }
    let total: u64 = numbers.iter().take(8).sum();
    let idle = numbers[3] + numbers[4]; // idle + iowait
    Some(CpuTimes { busy: total - idle, total })
}

/// Percent of time the CPU was busy between two readings.
pub fn usage_percent(before: CpuTimes, after: CpuTimes) -> f32 {
    let total = after.total.saturating_sub(before.total);
    if total == 0 {
        return 0.0;
    }
    let busy = after.busy.saturating_sub(before.busy);
    busy as f32 * 100.0 / total as f32
}

pub fn read_times() -> Option<CpuTimes> {
    parse_stat(&fs::read_to_string("/proc/stat").ok()?)
}

/// Average clock speed over all cores, in MHz.
pub fn average_mhz() -> Option<f32> {
    let speeds: Vec<f32> = fs::read_dir("/sys/devices/system/cpu")
        .ok()?
        .flatten()
        .filter_map(|entry| read_number::<f32>(entry.path().join("cpufreq/scaling_cur_freq")))
        .collect();
    if speeds.is_empty() {
        return None;
    }
    // The files are in kHz.
    Some(speeds.iter().sum::<f32>() / speeds.len() as f32 / 1000.0)
}

/// The CPU's name, like "13th Gen Intel(R) Core(TM) i5-13420H".
pub fn model_name() -> Option<String> {
    let info = fs::read_to_string("/proc/cpuinfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("model name"))?;
    Some(line.split(':').nth(1)?.trim().to_string())
}

pub fn thread_count() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_stat() {
        let text = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 1 2 3 4 5 6 7 8\n";
        let times = parse_stat(text).unwrap();
        assert_eq!(times, CpuTimes { busy: 150, total: 1000 });
    }

    #[test]
    fn usage_between_two_readings() {
        let before = CpuTimes { busy: 150, total: 1000 };
        let after = CpuTimes { busy: 400, total: 2000 };
        assert_eq!(usage_percent(before, after), 25.0);
        assert_eq!(usage_percent(after, after), 0.0);
    }
}
