<img src="docs/logo.png" width="96" alt="PC Monitor logo">

# PC Monitor

A desktop hardware monitor for Windows, written in Rust with egui. Version 1.4.0.

## What it shows
- CPU and GPU load and temperature
- CPU and GPU clock speed, fan speeds
- RAM and VRAM use
- NVMe temperature, disk and network speed
- CPU + GPU power, and energy used since the app started
- PC specs and a 90 second temperature history

## Install
1. Download `pc-monitor-windows.zip` from this repository's **Releases** page.
2. Unzip it into a normal folder such as `Documents\PC Monitor` (not Program Files).
3. Set up LibreHardwareMonitor (needed for temperatures):
   1. Download `LibreHardwareMonitor.zip` from
      https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/releases (version 0.9.6).
   2. Run it as administrator and accept the PawnIO driver install.
   3. Turn on **Options > Remote Web Server > Run** (port 8085).
      If Windows Firewall asks, do not allow it: the app only needs local access.
   4. Optional: turn on Start Minimized, Minimize To Tray and Run On Windows Startup.
4. Run `pc-monitor.exe`. It is not code-signed, so SmartScreen may warn you.

Without LibreHardwareMonitor you still get CPU load, RAM, disk and network speed
and PC specs, but no temperatures, fans, clocks, power or GPU readings.

## Using the app
| Button | What it does |
| --- | --- |
| Themes | 10 themes. The choice is remembered. |
| Log CSV / Stop log | Saves one row per second to `Documents\PC Monitor logs`. |
| Mini | Small always-on-top window. Drag to move; Full, double-click or Esc returns. |
| Overview / Detailed | Fewer or all cards. |
| Save snapshot | Saves a picture of the window to your Pictures folder. |
| Install update | At the bottom. Pick a newer exe or zip; the app replaces itself and restarts. |

![Themes, shown with simulated sensor values](docs/themes.jpg)

## Good to know
- Energy counts CPU package and GPU power only, not the whole PC. It resets on close.
- "Hot" appears at CPU/GPU 85 °C or NVMe 70 °C.
- Fan names come from your motherboard. NVMe shows the hottest drive.
- CSV files use ";" and decimal commas if Windows is set to decimal commas.
- Mini mode stays above borderless games, not exclusive fullscreen ones.
- The glass themes do not blur the desktop behind the window.
- Another LibreHardwareMonitor address can be given as an argument:
  `pc-monitor.exe http://127.0.0.1:9000/data.json`
- Old icon after an update: unpin from the taskbar and pin again, or restart.
- Only install updates from a source you trust. The app checks that a file is
  PC Monitor, not who made it.

## Build from source
1. Install Rust from https://rustup.rs (accept the Visual Studio Build Tools).
2. In this folder run `cargo build --release`.
3. The app is `target\release\pc-monitor.exe`.

Run the tests with `cargo test`.

## Release a new version
1. Change `version` in `Cargo.toml`.
2. `cargo test`, then `cargo build --release`.
3. Zip `pc-monitor.exe` as `pc-monitor-windows.zip`.
4. On GitHub: **Releases > Draft a new release**, create a tag such as `v1.4.1`,
   attach the zip and publish.
5. In the app: download the zip, then **Install update**.

## Credits
Font: Onest, SIL Open Font License (`assets/Onest-LICENSE.txt`).
Sensor data: LibreHardwareMonitor (separate program, not included).
