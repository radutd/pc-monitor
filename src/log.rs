//! CSV history log, one row per reading.

use crate::sensors::Sample;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;

const COLUMNS: [&str; 18] = [
    "time", "cpu_load_pct", "cpu_temp_c", "cpu_clock_mhz", "cpu_power_w", "cpu_fan_rpm",
    "gpu_load_pct", "gpu_temp_c", "gpu_clock_mhz", "gpu_power_w", "gpu_fan_rpm", "vram_mb",
    "ram_gb", "nvme_temp_c", "disk_read_bps", "disk_write_bps", "net_down_bps", "net_up_bps",
];

/// Excel in comma-decimal locales expects ";" between columns.
pub fn row(time: &str, s: &Sample, decimal_comma: bool) -> String {
    let ram = (s.ram_total_gb > 0.0).then_some(s.ram_used_gb);
    let values = [
        s.cpu_load, s.cpu_temp, s.cpu_clock, s.cpu_power, s.cpu_fan.as_ref().map(|f| f.1),
        s.gpu_load, s.gpu_temp, s.gpu_clock, s.gpu_power, s.gpu_fan, s.vram_used,
        ram, s.nvme_temp, s.disk_read, s.disk_write, s.net_down, s.net_up,
    ];
    let mut out = time.to_string();
    for v in values {
        out.push(if decimal_comma { ';' } else { ',' });
        if let Some(v) = v {
            let text = format!("{v:.1}");
            out.push_str(&if decimal_comma { text.replace('.', ",") } else { text });
        }
    }
    out
}

pub struct CsvLog {
    file: File,
    pub path: PathBuf,
    decimal_comma: bool,
}

impl CsvLog {
    /// A new file for every logging session, so columns never get mixed.
    pub fn start(decimal_comma: bool) -> io::Result<Self> {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        let dir = home.map(PathBuf::from).unwrap_or_default().join("Documents").join("PC Monitor logs");
        std::fs::create_dir_all(&dir)?;
        let name = format!("log {}.csv", chrono::Local::now().format("%Y-%m-%d %H-%M-%S%.3f"));
        let path = dir.join(name);
        let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        writeln!(file, "{}", COLUMNS.join(if decimal_comma { ";" } else { "," }))?;
        Ok(Self { file, path, decimal_comma })
    }

    pub fn write(&mut self, s: &Sample) -> io::Result<()> {
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        writeln!(self.file, "{}", row(&time, s, self.decimal_comma))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_match_header_in_both_formats() {
        let s = Sample { cpu_temp: Some(48.5), ..Default::default() };
        let dot = row("t", &s, false);
        let comma = row("t", &s, true);
        assert_eq!(dot.split(',').count(), COLUMNS.len());
        assert_eq!(comma.split(';').count(), COLUMNS.len());
        assert!(dot.starts_with("t,,48.5,"));
        assert!(comma.starts_with("t;;48,5;"));
    }
}
