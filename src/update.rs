//! Updating cocaine in place from its GitHub releases.
//!
//! The update runs the release's own `install.sh`, pinned to the new tag, so
//! it gets the same SHA256SUMS check and the same placement (cocaine.app on
//! macOS, the command in ~/.local/bin) as a fresh install.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const REPO: &str = "nexburst/cocaine";

/// The running version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The tag of the latest release, e.g. `v0.3.0`.
pub fn latest_tag() -> Result<String, String> {
    // github.com/<repo>/releases/latest redirects to .../releases/tag/<tag>.
    let url = format!("https://github.com/{REPO}/releases/latest");
    let out = Command::new("curl")
        .args(["-fsSLI", "--proto", "=https", "--proto-redir", "=https"])
        .args([
            "--max-time",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{url_effective}",
        ])
        .arg(&url)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("could not reach GitHub: {}", err.trim()));
    }
    let effective = String::from_utf8_lossy(&out.stdout);
    tag_from_url(&effective).ok_or_else(|| format!("found no release at {}", effective.trim()))
}

/// The tag at the end of a `.../releases/tag/<tag>` URL, if it is a version.
fn tag_from_url(url: &str) -> Option<String> {
    let tag = url.trim().rsplit_once("/releases/tag/")?.1;
    // It goes into a URL and an environment variable: versions only.
    if !tag
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, 'v' | '.' | '-'))
    {
        return None;
    }
    parse_version(tag)?;
    Some(tag.to_string())
}

/// `v1.2.3` or `1.2.3` (a `-suffix` is ignored) as a comparable triple.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let triple = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    parts.next().is_none().then_some(triple)
}

/// Whether release `tag` is newer than version `current`.
pub fn is_newer(tag: &str, current: &str) -> bool {
    matches!((parse_version(tag), parse_version(current)), (Some(a), Some(b)) if a > b)
}

/// The running executable, with links resolved (so ~/.local/bin/cocaine
/// leads to the cocaine.app it points into).
///
/// Call it before installing: on Linux, once the file is replaced the
/// running program's path reads `.../cocaine (deleted)`.
pub fn current_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("cannot find this program: {e}"))?;
    let exe = strip_deleted(exe);
    Ok(std::fs::canonicalize(&exe).unwrap_or(exe))
}

/// Linux marks a replaced program's path with ` (deleted)`; the new file is
/// at the path without it.
fn strip_deleted(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|s| s.strip_suffix(" (deleted)")) {
        Some(s) => PathBuf::from(s),
        None => exe,
    }
}

/// The cocaine.app that contains `exe`, if any.
pub fn app_bundle(exe: &Path) -> Option<&Path> {
    let macos = exe.parent()?;
    let app = macos.parent()?.parent()?;
    (macos.ends_with("Contents/MacOS") && app.extension().is_some_and(|e| e == "app"))
        .then_some(app)
}

/// The installer settings that put the update where `exe` is installed.
pub fn install_env(exe: &Path) -> Result<Vec<(&'static str, PathBuf)>, String> {
    let s = exe.to_string_lossy();
    if s.contains("/.cargo/bin/") || s.contains("/target/") {
        return Err(format!(
            "{} was built with cargo; update it with: cargo install --git https://github.com/{REPO} --force",
            exe.display()
        ));
    }
    if let Some(app) = app_bundle(exe) {
        let dir = app.parent().ok_or("cocaine.app has no parent folder")?;
        return Ok(vec![("COCAINE_APP_DIR", dir.to_path_buf())]);
    }
    let dir = exe.parent().ok_or("cocaine has no parent folder")?;
    Ok(vec![("COCAINE_INSTALL_DIR", dir.to_path_buf())])
}

/// Installs release `tag` over the installation `exe` belongs to. Output goes
/// to the terminal, or to `log` when given (the menu bar app has none).
pub fn install(tag: &str, exe: &Path, log: Option<std::fs::File>) -> Result<(), String> {
    let env = install_env(exe)?;
    let url = format!("https://raw.githubusercontent.com/{REPO}/{tag}/install.sh");
    let script = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--proto-redir", "=https"])
        .args(["--max-time", "60"])
        .arg(&url)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("could not run curl: {e}"))?;
    if !script.status.success() {
        return Err(format!(
            "could not download {url}: {}",
            String::from_utf8_lossy(&script.stderr).trim()
        ));
    }
    let script = String::from_utf8(script.stdout).map_err(|_| "install.sh is not text")?;

    let mut cmd = Command::new("sh");
    cmd.arg("-c")
        .arg(script)
        .arg("install.sh")
        .env("COCAINE_VERSION", tag)
        .stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    if let Some(log) = log {
        let err = log.try_clone().map_err(|e| e.to_string())?;
        cmd.stdout(log).stderr(err);
    }
    // Its own session: the installer restarts cocaine's LaunchAgent, and
    // launchd stops the whole process group of the old cocaine with it.
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let status = cmd
        .status()
        .map_err(|e| format!("could not run the installer: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("the installer failed ({status})"))
    }
}

/// Where the menu bar app logs updates.
pub fn log_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if cfg!(target_os = "macos") {
        home.join("Library/Logs/cocaine-update.log")
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/state"))
            .join("cocaine/update.log")
    }
}

/// Starts `exe` (or its cocaine.app) again with `args`, a second after this
/// process exits and releases the single-instance lock.
pub fn relaunch(exe: &Path, args: &[String]) -> std::io::Result<()> {
    if !exe.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{} does not exist", exe.display()),
        ));
    }
    let mut cmd = Command::new("sh");
    match app_bundle(exe) {
        Some(app) if cfg!(target_os = "macos") => {
            cmd.arg("-c")
                .arg(r#"sleep 1; exec open -n "$0" --args "$@""#)
                .arg(app);
        }
        _ => {
            cmd.arg("-c").arg(r#"sleep 1; exec "$0" "$@""#).arg(exe);
        }
    }
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    cmd.spawn().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.2.0"), Some((0, 2, 0)));
        assert_eq!(parse_version("1.10.3"), Some((1, 10, 3)));
        assert_eq!(parse_version("v1.2.3-1"), Some((1, 2, 3)));
        assert_eq!(parse_version("v1.2"), None);
        assert_eq!(parse_version("v1.2.3.4"), None);
        assert_eq!(parse_version("latest"), None);
    }

    #[test]
    fn newer() {
        assert!(is_newer("v0.3.0", "0.2.0"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.99.99"));
        assert!(!is_newer("v0.2.0", "0.2.0"));
        assert!(!is_newer("v0.1.0", "0.2.0"));
        assert!(!is_newer("garbage", "0.2.0"));
    }

    #[test]
    fn tags_from_redirects() {
        let u = "https://github.com/nexburst/cocaine/releases/tag/v0.2.0\n";
        assert_eq!(tag_from_url(u).as_deref(), Some("v0.2.0"));
        // No release yet: GitHub stays on /releases.
        assert_eq!(
            tag_from_url("https://github.com/nexburst/cocaine/releases"),
            None
        );
        assert_eq!(tag_from_url("https://x/releases/tag/v1.0.0;rm"), None);
        assert_eq!(tag_from_url("https://x/releases/tag/main"), None);
    }

    #[test]
    fn replaced_program_path() {
        assert_eq!(
            strip_deleted(PathBuf::from("/home/me/.local/bin/cocaine (deleted)")),
            PathBuf::from("/home/me/.local/bin/cocaine")
        );
        assert_eq!(
            strip_deleted(PathBuf::from("/home/me/.local/bin/cocaine")),
            PathBuf::from("/home/me/.local/bin/cocaine")
        );
    }

    #[test]
    fn where_updates_go() {
        let app = Path::new("/Applications/cocaine.app/Contents/MacOS/cocaine");
        assert_eq!(
            app_bundle(app),
            Some(Path::new("/Applications/cocaine.app"))
        );
        assert_eq!(
            install_env(app).unwrap(),
            vec![("COCAINE_APP_DIR", PathBuf::from("/Applications"))]
        );
        let bin = Path::new("/home/me/.local/bin/cocaine");
        assert_eq!(app_bundle(bin), None);
        assert_eq!(
            install_env(bin).unwrap(),
            vec![("COCAINE_INSTALL_DIR", PathBuf::from("/home/me/.local/bin"))]
        );
        assert!(install_env(Path::new("/home/me/.cargo/bin/cocaine")).is_err());
        assert!(install_env(Path::new("/src/cocaine/target/release/cocaine")).is_err());
    }
}
