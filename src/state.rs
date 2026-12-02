//! The menu bar app's current settings, written to a small file so that
//! `cocaine status` can show them.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct State {
    pub version: String,
    pub pid: u32,
    pub active: bool,
    /// When a timed session ends (Unix seconds); `None` if off or indefinite.
    pub until: Option<u64>,
    pub display: bool,
    /// What "Activate" (and a left-click) uses; `None` is indefinitely.
    pub default_duration: Option<Duration>,
}

fn path() -> PathBuf {
    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("cocaine-{uid}.state"))
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl State {
    pub fn to_text(&self) -> String {
        let opt = |v: Option<u64>| v.map(|s| s.to_string()).unwrap_or_else(|| "-".into());
        format!(
            "version={}\npid={}\nactive={}\nuntil={}\ndisplay={}\ndefault={}\n",
            self.version,
            self.pid,
            self.active as u8,
            opt(self.until),
            self.display as u8,
            opt(self.default_duration.map(|d| d.as_secs())),
        )
    }

    pub fn from_text(text: &str) -> State {
        let mut s = State::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let num = v.parse::<u64>().ok();
            match k {
                "version" => s.version = v.to_string(),
                "pid" => s.pid = num.unwrap_or(0) as u32,
                "active" => s.active = v == "1",
                "until" => s.until = num,
                "display" => s.display = v == "1",
                "default" => s.default_duration = num.map(Duration::from_secs),
                _ => {}
            }
        }
        s
    }

    /// Writes atomically, so a reader never sees half a file.
    pub fn save(&self) {
        let p = path();
        let tmp = p.with_extension(format!("state.{}", std::process::id()));
        if std::fs::write(&tmp, self.to_text()).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }

    pub fn load() -> Option<State> {
        std::fs::read_to_string(path())
            .ok()
            .map(|t| State::from_text(&t))
    }

    pub fn remove() {
        let _ = std::fs::remove_file(path());
    }
}

/// Local wall-clock time of a Unix timestamp, e.g. `15:20`.
pub fn clock(unix: u64) -> String {
    let t = unix as libc::time_t;
    // SAFETY: localtime_r writes only into `tm`.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return "?".into();
    }
    format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let s = State {
            version: "0.3.0".into(),
            pid: 42,
            active: true,
            until: Some(1_800_000_000),
            display: true,
            default_duration: Some(Duration::from_secs(1800)),
        };
        assert_eq!(State::from_text(&s.to_text()), s);
        let off = State {
            version: "0.3.0".into(),
            ..Default::default()
        };
        assert_eq!(State::from_text(&off.to_text()), off);
    }

    #[test]
    fn clock_format() {
        let c = clock(now_unix());
        assert_eq!(c.len(), 5);
        assert_eq!(&c[2..3], ":");
    }
}
