//! Version information and replacing the running exe with a newer one.
//!
//! Every build carries a text marker with its version, so a file can be
//! identified before it is installed. This is a sanity check, not a signature:
//! only install files from a source you trust.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASED: &str = env!("BUILD_DATE");

#[used]
static MARKER: &str = concat!("PCMONITOR-VERSION:", env!("CARGO_PKG_VERSION"), ";");
const PREFIX: &[u8] = b"PCMONITOR-VERSION:";
const MAX_SIZE: u64 = 100 * 1024 * 1024;

pub type Version = (u32, u32, u32);

pub fn parse_version(s: &str) -> Option<Version> {
    let mut p = s.split('.').map(|x| x.parse().ok());
    let v = (p.next()??, p.next()??, p.next()??);
    p.next().is_none().then_some(v)
}

/// The version stamped inside an exe, if it is a PC Monitor build.
pub fn version_of(exe: &[u8]) -> Option<String> {
    if !exe.starts_with(b"MZ") {
        return None;
    }
    exe.windows(PREFIX.len())
        .enumerate()
        .filter(|(_, w)| *w == PREFIX)
        .find_map(|(i, _)| {
            let rest = &exe[i + PREFIX.len()..];
            let end = rest.iter().take(20).position(|b| *b == b';')?;
            let text = std::str::from_utf8(&rest[..end]).ok()?;
            parse_version(text).map(|_| text.to_string())
        })
}

pub struct Update {
    pub version: String,
    bytes: Vec<u8>,
}

impl Update {
    /// "newer", "older" or "the same version" compared with the running app.
    pub fn compared(&self) -> &'static str {
        match parse_version(&self.version).cmp(&parse_version(VERSION)) {
            std::cmp::Ordering::Greater => "newer",
            std::cmp::Ordering::Less => "older",
            std::cmp::Ordering::Equal => "the same version",
        }
    }
}

fn read_limited(r: impl Read) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    r.take(MAX_SIZE + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() as u64 > MAX_SIZE {
        return Err("The file is too large to be PC Monitor".into());
    }
    Ok(out)
}

/// Read a new pc-monitor.exe, either directly or from the release zip.
pub fn load(path: &Path) -> Result<Update, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Cannot open the file: {e}"))?;
    let is_zip = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let bytes = if is_zip {
        let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("Bad zip: {e}"))?;
        let entry = zip.by_name("pc-monitor.exe").map_err(|_| "The zip has no pc-monitor.exe".to_string())?;
        read_limited(entry)?
    } else {
        read_limited(file)?
    };
    let version = version_of(&bytes).ok_or("This file is not a PC Monitor app (1.2.0 or later)")?;
    Ok(Update { version, bytes })
}

fn sibling(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Swap `exe` for the new bytes. Windows allows renaming a running exe but not
/// overwriting it, so the old one is moved aside and removed on the next start.
pub fn replace(exe: &Path, update: &Update) -> Result<(), String> {
    let (new, old) = (sibling(exe, ".new"), sibling(exe, ".old"));
    let fail = |what: &str, e: std::io::Error| format!("Update failed, {what}: {e}");
    std::fs::write(&new, &update.bytes).map_err(|e| fail("cannot write to the app folder", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).map_err(|e| fail("permissions", e))?;
    }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| fail("cannot move the current app", e))?;
    if let Err(e) = std::fs::rename(&new, exe) {
        // Put the working app back.
        let _ = std::fs::rename(&old, exe);
        return Err(fail("cannot put the new app in place", e));
    }
    Ok(())
}

/// Replace the running app and start the new one. The caller then closes.
pub fn install_and_restart(update: &Update, args: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    replace(&exe, update)?;
    Command::new(&exe)
        .args(args)
        .spawn()
        .map_err(|e| format!("Updated, but could not restart. Open the app again. ({e})"))?;
    Ok(())
}

/// Delete the previous version. It may still be closing, so retry for a while.
pub fn cleanup() {
    let Ok(exe) = std::env::current_exe() else { return };
    let old = sibling(&exe, ".old");
    if old.exists() {
        std::thread::spawn(move || {
            for _ in 0..20 {
                if std::fs::remove_file(&old).is_ok() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_exe(v: &str) -> Vec<u8> {
        format!("MZ....PCMONITOR-VERSION:junk;..PCMONITOR-VERSION:{v};..").into_bytes()
    }

    #[test]
    fn identifies_builds() {
        assert_eq!(version_of(&fake_exe("2.10.0")).as_deref(), Some("2.10.0"));
        assert_eq!(version_of(b"MZ some other program"), None);
        assert_eq!(version_of(b"PCMONITOR-VERSION:1.0.0;"), None);
        assert!(parse_version("1.10.0") > parse_version("1.9.9"));
        assert!(MARKER.contains(VERSION));
    }

    #[test]
    fn replaces_and_keeps_old_copy() {
        let dir = std::env::temp_dir().join(format!("pcm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("pc-monitor.exe");
        std::fs::write(&exe, "old").unwrap();
        let src = dir.join("next.exe");
        std::fs::write(&src, fake_exe("9.0.0")).unwrap();
        let update = load(&src).unwrap();
        assert_eq!(update.compared(), "newer");
        replace(&exe, &update).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), fake_exe("9.0.0"));
        assert_eq!(std::fs::read_to_string(dir.join("pc-monitor.exe.old")).unwrap(), "old");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
