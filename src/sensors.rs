//! Sensor collection.
//!
//! Temperatures, power and GPU data come from LibreHardwareMonitor's local web
//! server (Windows only exposes these through a kernel driver). CPU load, RAM
//! and disk throughput have a fallback through `sysinfo`, so they work without it.

use serde_json::Value;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use sysinfo::{Disks, Networks, System};

#[derive(Default, Clone, Debug)]
pub struct Sample {
    pub lhm_ok: bool,
    pub cpu_load: Option<f32>,
    pub cpu_temp: Option<f32>,
    pub cpu_power: Option<f32>,
    pub gpu_name: Option<String>,
    pub gpu_load: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub gpu_power: Option<f32>,
    /// MB
    pub vram_used: Option<f32>,
    /// MB
    pub vram_total: Option<f32>,
    pub nvme_temp: Option<f32>,
    pub nvme_name: Option<String>,
    /// bytes per second
    pub disk_read: Option<f32>,
    pub disk_write: Option<f32>,
    /// MHz
    pub cpu_clock: Option<f32>,
    /// MHz
    pub gpu_clock: Option<f32>,
    /// RPM, with the name the board reports
    pub cpu_fan: Option<(String, f32)>,
    pub gpu_fan: Option<f32>,
    pub other_fans: Vec<(String, f32)>,
    /// bytes per second, busiest adapter
    pub net_down: Option<f32>,
    pub net_up: Option<f32>,
    pub net_name: Option<String>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
}

pub struct Specs {
    pub cpu: String,
    pub cores: usize,
    pub threads: usize,
    pub ram_gb: f32,
    pub ram_mhz: Option<u16>,
    pub gpu: Option<String>,
    pub os: String,
}

struct Leaf<'a> {
    kind: &'a str,
    name: &'a str,
    value: f32,
}

struct Hardware<'a> {
    id: &'a str,
    name: &'a str,
    sensors: Vec<Leaf<'a>>,
}

impl Hardware<'_> {
    /// First match wins, in the order the names are listed.
    fn get(&self, kind: &str, names: &[&str]) -> Option<f32> {
        names.iter().find_map(|n| {
            self.sensors
                .iter()
                .find(|s| s.kind == kind && s.name == *n)
                .map(|s| s.value)
        })
    }
}

/// LHM sends strings such as "45.0 °C", or "45,0 °C" on systems with a decimal comma.
pub fn parse_number(s: &str) -> Option<f32> {
    let n: String = s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        .collect();
    n.replace(',', ".").parse().ok()
}

fn walk<'a>(node: &'a Value, current: Option<usize>, out: &mut Vec<Hardware<'a>>) {
    let text = node["Text"].as_str().unwrap_or("");
    let mut current = current;
    if let Some(id) = node["HardwareId"].as_str() {
        out.push(Hardware { id, name: text, sensors: Vec::new() });
        current = Some(out.len() - 1);
    }
    if let (Some(i), Some(kind)) = (current, node["Type"].as_str()) {
        // RawValue has fixed units (B/s, MB); Value may be rescaled for display.
        let raw = node["RawValue"].as_str().or_else(|| node["Value"].as_str());
        if let Some(value) = raw.and_then(parse_number) {
            out[i].sensors.push(Leaf { kind, name: text, value });
        }
    }
    if let Some(children) = node["Children"].as_array() {
        for c in children {
            walk(c, current, out);
        }
    }
}

/// Fill a sample from the contents of LHM's /data.json.
pub fn apply_lhm(root: &Value, s: &mut Sample) {
    let mut hw = Vec::new();
    walk(root, None, &mut hw);

    if let Some(c) = hw.iter().find(|h| h.id.starts_with("/amdcpu") || h.id.starts_with("/intelcpu")) {
        s.cpu_load = c.get("Load", &["CPU Total"]).or(s.cpu_load);
        s.cpu_temp = c.get("Temperature", &["Core (Tctl/Tdie)", "Core (Tctl)", "CPU Package", "Core (Tdie)", "Core Average"]);
        s.cpu_power = c.get("Power", &["Package", "CPU Package"]);
        s.cpu_clock = c.get("Clock", &["Cores (Average)"]).or_else(|| {
            // No average sensor: take the mean of the real (not "Effective") core clocks.
            let v: Vec<f32> = c
                .sensors
                .iter()
                .filter(|x| x.kind == "Clock" && x.name.contains("Core #") && !x.name.contains("Effective"))
                .map(|x| x.value)
                .collect();
            (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
        });
    }

    // With an integrated and a dedicated GPU, take the one with the most VRAM.
    let vram = |h: &Hardware| h.get("SmallData", &["GPU Memory Total", "D3D Dedicated Memory Total"]).unwrap_or(0.0);
    if let Some(g) = hw
        .iter()
        .filter(|h| h.id.starts_with("/gpu"))
        .max_by(|a, b| vram(a).total_cmp(&vram(b)))
    {
        s.gpu_name = Some(g.name.to_string());
        s.gpu_load = g.get("Load", &["GPU Core", "D3D 3D"]);
        s.gpu_temp = g.get("Temperature", &["GPU Core", "GPU Hot Spot"]);
        s.gpu_power = g.get("Power", &["GPU Package", "GPU PPT", "GPU Core", "GPU Power"]);
        s.vram_used = g.get("SmallData", &["GPU Memory Used", "D3D Dedicated Memory Used"]);
        s.vram_total = g.get("SmallData", &["GPU Memory Total", "D3D Dedicated Memory Total"]);
        s.gpu_clock = g.get("Clock", &["GPU Core"]);
        s.gpu_fan = g.sensors.iter().find(|x| x.kind == "Fan").map(|x| x.value);
    }

    // NVMe: show the hottest drive.
    let nvme = hw
        .iter()
        .filter_map(|h| {
            let t = h.get("Temperature", &["Composite Temperature"]).or_else(|| {
                if h.id.starts_with("/nvme") { h.get("Temperature", &["Temperature", "Temperature #1"]) } else { None }
            })?;
            Some((t, h.name))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((t, name)) = nvme {
        s.nvme_temp = Some(t);
        s.nvme_name = Some(name.to_string());
    }

    // Motherboard fans. Boards name them differently, so fall back to the fastest one.
    let mut fans: Vec<(String, f32)> = hw
        .iter()
        .filter(|h| !h.id.starts_with("/gpu"))
        .flat_map(|h| h.sensors.iter())
        .filter(|x| x.kind == "Fan" && x.value > 0.0)
        .map(|x| (x.name.to_string(), x.value))
        .collect();
    fans.sort_by(|a, b| b.1.total_cmp(&a.1));
    if !fans.is_empty() {
        let i = fans.iter().position(|f| f.0.starts_with("CPU")).unwrap_or(0);
        s.cpu_fan = Some(fans.remove(i));
    }
    s.other_fans = fans;

    // Virtual adapters mirror real traffic, so show the busiest one instead of a sum.
    if let Some((down, up, name)) = hw
        .iter()
        .filter(|h| h.id.starts_with("/nic"))
        .filter_map(|h| {
            Some((h.get("Throughput", &["Download Speed"])?, h.get("Throughput", &["Upload Speed"])?, h.name))
        })
        .max_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)))
    {
        s.net_down = Some(down);
        s.net_up = Some(up);
        s.net_name = Some(name.to_string());
    }

    let total = |sensor: &str| {
        let v: Vec<f32> = hw.iter().filter_map(|h| h.get("Throughput", &[sensor])).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f32>())
    };
    s.disk_read = total("Read Rate").or(s.disk_read);
    s.disk_write = total("Write Rate").or(s.disk_write);
}

/// Poll once a second on a background thread so the UI never blocks.
pub fn spawn(url: String, tx: Sender<Sample>, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_millis(900)))
            .proxy(None)
            .build()
            .into();
        let mut sys = System::new().ok();
        let mut disks = Disks::new_with_refreshed_list().ok();
        if let Some(sys) = &mut sys {
            sys.refresh_cpu_usage();
        }
        let mut nets = Networks::new_with_refreshed_list().ok();
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let secs = last.elapsed().as_secs_f32().max(0.1);
            last = Instant::now();
            let mut s = Sample::default();
            if let Some(sys) = &mut sys {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                let gib = (1u64 << 30) as f32;
                s.cpu_load = Some(sys.global_cpu_usage());
                s.ram_used_gb = sys.used_memory() as f32 / gib;
                s.ram_total_gb = sys.total_memory() as f32 / gib;
            }
            if let Some(disks) = &mut disks {
                disks.refresh(true);
                let (read, write) = disks.iter().fold((0u64, 0u64), |a, d| {
                    let u = d.usage();
                    (a.0 + u.read_bytes, a.1 + u.written_bytes)
                });
                s.disk_read = Some(read as f32 / secs);
                s.disk_write = Some(write as f32 / secs);
            }
            if let Some(nets) = &mut nets {
                nets.refresh(true);
                let busiest = nets
                    .iter()
                    .map(|(name, d)| (name.to_string_lossy().into_owned(), d))
                    .filter(|(name, _)| name != "lo" && !name.contains("Loopback"))
                    .max_by_key(|(_, d)| d.received() + d.transmitted());
                if let Some((name, d)) = busiest {
                    s.net_down = Some(d.received() as f32 / secs);
                    s.net_up = Some(d.transmitted() as f32 / secs);
                    s.net_name = Some(name);
                }
            }
            let json = agent
                .get(&url)
                .call()
                .ok()
                .and_then(|mut r| r.body_mut().read_to_string().ok())
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            if let Some(json) = json {
                s.lhm_ok = true;
                apply_lhm(&json, &mut s);
            }
            if tx.send(s).is_err() {
                break;
            }
            wake();
        }
    });
}

pub fn specs() -> Specs {
    let mut sys = System::new().ok();
    if let Some(sys) = &mut sys {
        sys.refresh_cpu_all();
        sys.refresh_memory();
    }
    let cpus = sys.as_ref().map(|s| s.cpus()).unwrap_or_default();
    let os_total = sys.as_ref().map_or(0, |s| s.total_memory());
    let cpu = cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
    // "AMD Ryzen 5 3600 6-Core Processor" -> "AMD Ryzen 5 3600"
    let cpu = match cpu.find("-Core Processor") {
        Some(i) => cpu[..i].rsplit_once(' ').map(|x| x.0.to_string()).unwrap_or(cpu),
        None => cpu,
    };
    let (ram_mhz, installed_mb) = platform::memory_info();
    Specs {
        cpu,
        cores: System::physical_core_count().unwrap_or(0),
        threads: cpus.len(),
        // Installed size; the OS total is lower because hardware reserves some.
        ram_gb: installed_mb
            .map(|mb| mb as f32 / 1024.0)
            .unwrap_or(os_total as f32 / (1u64 << 30) as f32),
        ram_mhz,
        gpu: platform::gpu_name(),
        os: System::long_os_version().unwrap_or_default(),
    }
}

/// True when Windows is set to write decimals as "3,5", as in Romanian.
pub fn decimal_comma() -> bool {
    platform::decimal_comma()
}

/// Parse SMBIOS "Memory Device" (type 17) records: (configured MT/s, installed MB).
pub fn parse_smbios(table: &[u8]) -> (Option<u16>, Option<u64>) {
    let word = |o: usize| table.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let (mut speed, mut total, mut i) = (None, 0u64, 0usize);
    while i + 4 <= table.len() {
        let (kind, len) = (table[i], table[i + 1] as usize);
        if len < 4 || i + len > table.len() {
            break;
        }
        if kind == 17 && len > 0x16 {
            let size = word(i + 0x0C).unwrap_or(0);
            let mb = match size {
                0 | 0xFFFF => 0,
                0x7FFF if len >= 0x20 => {
                    (word(i + 0x1C).unwrap_or(0) as u64) | ((word(i + 0x1E).unwrap_or(0) as u64) << 16)
                }
                s if s & 0x8000 != 0 => (s & 0x7FFF) as u64 / 1024,
                s => s as u64,
            };
            if mb > 0 {
                total += mb;
                let configured = if len >= 0x22 { word(i + 0x20) } else { None };
                speed = configured.filter(|v| *v != 0).or(word(i + 0x15).filter(|v| *v != 0)).or(speed);
            }
        }
        // Skip the formatted area, then the strings, which end in a double NUL.
        let mut j = i + len;
        while j + 1 < table.len() && !(table[j] == 0 && table[j + 1] == 0) {
            j += 1;
        }
        i = j + 2;
    }
    (speed, (total > 0).then_some(total))
}

#[cfg(windows)]
mod platform {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemFirmwareTable(provider: u32, id: u32, buf: *mut u8, size: u32) -> u32;
    }

    #[repr(C)]
    struct DisplayDeviceW {
        cb: u32,
        device_name: [u16; 32],
        device_string: [u16; 128],
        state_flags: u32,
        device_id: [u16; 128],
        device_key: [u16; 128],
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDeviceW, flags: u32) -> i32;
    }

    pub fn decimal_comma() -> bool {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocaleInfoEx(locale: *const u16, kind: u32, out: *mut u16, len: i32) -> i32;
        }
        const LOCALE_SDECIMAL: u32 = 0x0E;
        let mut buf = [0u16; 8];
        // SAFETY: a null locale name means the user's default; the length matches the buffer.
        let n = unsafe { GetLocaleInfoEx(std::ptr::null(), LOCALE_SDECIMAL, buf.as_mut_ptr(), 8) };
        n > 0 && buf[0] == u16::from(b',')
    }

    pub fn memory_info() -> (Option<u16>, Option<u64>) {
        const RSMB: u32 = 0x5253_4D42;
        // SAFETY: the first call asks for the size; the second writes at most that many bytes.
        unsafe {
            let size = GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0);
            let mut buf = vec![0u8; size as usize];
            let n = GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), size);
            if n <= 8 || n > size {
                return (None, None);
            }
            // 8-byte RawSMBIOSData header precedes the structures.
            super::parse_smbios(&buf[8..n as usize])
        }
    }

    /// Name of the primary display adapter.
    pub fn gpu_name() -> Option<String> {
        // SAFETY: plain C struct, zero is valid, and `cb` holds its size as the API requires.
        unsafe {
            let mut d: DisplayDeviceW = std::mem::zeroed();
            d.cb = std::mem::size_of::<DisplayDeviceW>() as u32;
            let mut i = 0;
            while EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) != 0 {
                const PRIMARY: u32 = 4;
                if d.state_flags & PRIMARY != 0 {
                    let len = d.device_string.iter().position(|c| *c == 0).unwrap_or(128);
                    return Some(String::from_utf16_lossy(&d.device_string[..len]));
                }
                i += 1;
            }
            None
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn decimal_comma() -> bool {
        false
    }
    pub fn memory_info() -> (Option<u16>, Option<u64>) {
        (None, None)
    }
    pub fn gpu_name() -> Option<String> {
        None
    }
}

/// Small helper so callers don't need the channel types.
pub fn channel() -> (Sender<Sample>, Receiver<Sample>) {
    std::sync::mpsc::channel()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sensor(name: &str, kind: &str, raw: &str) -> Value {
        json!({"Text": name, "Type": kind, "RawValue": raw, "Value": raw, "Children": []})
    }
    fn hardware(name: &str, id: &str, sensors: Vec<Value>) -> Value {
        json!({"Text": name, "HardwareId": id, "Children": [{"Text": "group", "Children": sensors}]})
    }

    #[test]
    fn numbers_with_dot_or_comma() {
        assert_eq!(parse_number("45.5 °C"), Some(45.5));
        assert_eq!(parse_number("45,5 °C"), Some(45.5));
        assert_eq!(parse_number("16896000,0 B/s"), Some(16_896_000.0));
        assert_eq!(parse_number("-"), None);
        assert_eq!(parse_number(""), None);
    }

    #[test]
    fn reads_lhm_tree_and_prefers_dedicated_gpu() {
        let root = json!({"Text": "Sensor", "Children": [{"Text": "PC", "Children": [
            hardware("Ryzen", "/amdcpu/0", vec![
                sensor("CPU Total", "Load", "12,0 %"),
                sensor("Core (Tctl/Tdie)", "Temperature", "48,5 °C"),
                sensor("Package", "Power", "30,0 W")]),
            hardware("iGPU", "/gpu-amd/1", vec![sensor("GPU Memory Total", "SmallData", "512,0 MB")]),
            hardware("RX", "/gpu-amd/0", vec![
                sensor("GPU Core", "Temperature", "43,0 °C"),
                sensor("GPU Core", "Load", "1,0 %"),
                sensor("GPU Package", "Power", "7,0 W"),
                sensor("GPU Memory Total", "SmallData", "16304,0 MB")]),
            hardware("Cool NVMe", "/nvme/0", vec![sensor("Composite Temperature", "Temperature", "39,0 °C"),
                sensor("Read Rate", "Throughput", "1000,0 B/s")]),
            hardware("Hot NVMe", "/nvme/1", vec![sensor("Composite Temperature", "Temperature", "55,0 °C"),
                sensor("Read Rate", "Throughput", "500,0 B/s")]),
        ]}]});
        let mut s = Sample::default();
        apply_lhm(&root, &mut s);
        assert_eq!(s.cpu_temp, Some(48.5));
        assert_eq!(s.cpu_load, Some(12.0));
        assert_eq!(s.cpu_power, Some(30.0));
        assert_eq!(s.gpu_name.as_deref(), Some("RX"));
        assert_eq!(s.gpu_temp, Some(43.0));
        assert_eq!(s.gpu_power, Some(7.0));
        assert_eq!(s.nvme_temp, Some(55.0));
        assert_eq!(s.disk_read, Some(1500.0));
    }

    #[test]
    fn clocks_fans_and_network() {
        let root = json!({"Text": "Sensor", "Children": [
            hardware("Ryzen", "/amdcpu/0", vec![
                sensor("Core #1", "Clock", "4000,0 MHz"),
                sensor("Core #2", "Clock", "4200,0 MHz"),
                sensor("Core #1 (Effective)", "Clock", "100,0 MHz")]),
            hardware("RX", "/gpu-amd/0", vec![
                sensor("GPU Core", "Clock", "2500,0 MHz"), sensor("GPU Fan", "Fan", "0 RPM")]),
            hardware("Nuvoton", "/lpc/nct6795d/0", vec![
                sensor("Fan #1", "Fan", "1500 RPM"), sensor("CPU Fan", "Fan", "1200 RPM"),
                sensor("Fan #3", "Fan", "0 RPM")]),
            hardware("Ethernet", "/nic/a", vec![
                sensor("Download Speed", "Throughput", "900,0 B/s"), sensor("Upload Speed", "Throughput", "100,0 B/s")]),
            hardware("VPN", "/nic/b", vec![
                sensor("Download Speed", "Throughput", "10,0 B/s"), sensor("Upload Speed", "Throughput", "0,0 B/s")]),
        ]});
        let mut s = Sample::default();
        apply_lhm(&root, &mut s);
        assert_eq!(s.cpu_clock, Some(4100.0));
        assert_eq!(s.gpu_clock, Some(2500.0));
        assert_eq!(s.gpu_fan, Some(0.0));
        assert_eq!(s.cpu_fan, Some(("CPU Fan".to_string(), 1200.0)));
        assert_eq!(s.other_fans, vec![("Fan #1".to_string(), 1500.0)]);
        assert_eq!(s.net_name.as_deref(), Some("Ethernet"));
        assert_eq!(s.net_down, Some(900.0));
    }

    #[test]
    fn smbios_speed_and_size() {
        let mut t = Vec::new();
        for _ in 0..2 {
            let mut r = vec![0u8; 0x22];
            r[0] = 17;
            r[1] = 0x22;
            r[0x0C..0x0E].copy_from_slice(&16384u16.to_le_bytes());
            r[0x15..0x17].copy_from_slice(&2133u16.to_le_bytes());
            r[0x20..0x22].copy_from_slice(&3200u16.to_le_bytes());
            t.extend(r);
            t.extend([0, 0]);
        }
        assert_eq!(parse_smbios(&t), (Some(3200), Some(32768)));
    }
}
