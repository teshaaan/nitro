// RAM and swap usage, from /proc/meminfo.

use std::fs;

/// All sizes in kB, as /proc/meminfo gives them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Memory {
    pub total_kb: u64,
    pub available_kb: u64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
}

impl Memory {
    pub fn used_kb(&self) -> u64 {
        self.total_kb.saturating_sub(self.available_kb)
    }

    pub fn used_percent(&self) -> f32 {
        if self.total_kb == 0 {
            return 0.0;
        }
        self.used_kb() as f32 * 100.0 / self.total_kb as f32
    }

    pub fn swap_used_kb(&self) -> u64 {
        self.swap_total_kb.saturating_sub(self.swap_free_kb)
    }
}

/// Lines look like `MemTotal:       16058756 kB`.
pub fn parse_meminfo(text: &str) -> Memory {
    let mut memory = Memory::default();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(key), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let value: u64 = value.parse().unwrap_or(0);
        match key {
            "MemTotal:" => memory.total_kb = value,
            "MemAvailable:" => memory.available_kb = value,
            "SwapTotal:" => memory.swap_total_kb = value,
            "SwapFree:" => memory.swap_free_kb = value,
            _ => {}
        }
    }
    memory
}

pub fn read() -> Option<Memory> {
    Some(parse_meminfo(&fs::read_to_string("/proc/meminfo").ok()?))
}

/// Turns kB into GB (1 GB = 1024 × 1024 kB), for showing on screen.
pub fn kb_to_gb(kb: u64) -> f32 {
    kb as f32 / (1024.0 * 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meminfo() {
        let text = "MemTotal: 1000 kB\nMemFree: 100 kB\nMemAvailable: 250 kB\n\
                    SwapTotal: 400 kB\nSwapFree: 300 kB\n";
        let memory = parse_meminfo(text);
        assert_eq!(memory.used_kb(), 750);
        assert_eq!(memory.used_percent(), 75.0);
        assert_eq!(memory.swap_used_kb(), 100);
    }
}
