//! Linux sleep inhibitors over D-Bus.
//!
//! Several layers are used because no single one covers every desktop:
//!
//! * **systemd-logind** `Inhibit("sleep:idle")` blocks suspend at the system
//!   level. Released when the returned file descriptor is closed.
//! * **GNOME SessionManager** `Inhibit` stops gnome-settings-daemon's automatic
//!   suspend (flag 4) and, in display mode, screen blanking/locking (flag 8).
//! * **org.freedesktop.ScreenSaver** `Inhibit` is the fallback for the display
//!   on KDE, Xfce and other desktops.
//!
//! The session-bus inhibitors are tied to our D-Bus connection, so they are
//! also released automatically if the process dies.

use zbus::blocking::Connection;
use zbus::zvariant::OwnedFd;

use super::Kind;

const GSM_INHIBIT_SUSPEND: u32 = 4;
const GSM_INHIBIT_IDLE: u32 = 8;

enum SessionCookie {
    Gnome(u32),
    FreedesktopScreenSaver(u32),
}

/// An active set of inhibitors. Sleep is prevented until this is dropped.
pub struct Assertion {
    _logind_fd: Option<OwnedFd>,
    session: Option<(Connection, SessionCookie)>,
}

impl Assertion {
    pub fn new(kind: Kind, reason: &str) -> Result<Self, String> {
        let mut errors = Vec::new();

        let logind_fd = logind_inhibit(reason)
            .map_err(|e| errors.push(format!("logind: {e}")))
            .ok();
        let session = session_inhibit(kind, reason)
            .map_err(|e| errors.push(format!("session: {e}")))
            .ok();

        let display_ok = kind == Kind::System || session.is_some();
        if (logind_fd.is_none() && session.is_none()) || !display_ok {
            return Err(format!("could not inhibit sleep ({})", errors.join("; ")));
        }
        if logind_fd.is_none() {
            // Common over SSH: polkit only lets the active local session block sleep.
            // The desktop session inhibitor still prevents idle suspend.
            eprintln!("cocaine: note: {}", errors.join("; "));
        }
        Ok(Self {
            _logind_fd: logind_fd,
            session,
        })
    }
}

fn logind_inhibit(reason: &str) -> zbus::Result<OwnedFd> {
    let conn = Connection::system()?;
    let reply = conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "Inhibit",
        &("sleep:idle", "cocaine", reason, "block"),
    )?;
    reply.body().deserialize::<OwnedFd>()
}

fn session_inhibit(kind: Kind, reason: &str) -> zbus::Result<(Connection, SessionCookie)> {
    let conn = Connection::session()?;

    let flags = match kind {
        Kind::System => GSM_INHIBIT_SUSPEND,
        Kind::Display => GSM_INHIBIT_SUSPEND | GSM_INHIBIT_IDLE,
    };
    let gnome = conn.call_method(
        Some("org.gnome.SessionManager"),
        "/org/gnome/SessionManager",
        Some("org.gnome.SessionManager"),
        "Inhibit",
        &("cocaine", 0u32, reason, flags),
    );
    if let Ok(reply) = gnome {
        let cookie: u32 = reply.body().deserialize()?;
        return Ok((conn, SessionCookie::Gnome(cookie)));
    }

    // Non-GNOME desktops: the freedesktop screensaver API only covers the display.
    if kind == Kind::Display {
        let reply = conn.call_method(
            Some("org.freedesktop.ScreenSaver"),
            "/org/freedesktop/ScreenSaver",
            Some("org.freedesktop.ScreenSaver"),
            "Inhibit",
            &("cocaine", reason),
        )?;
        let cookie: u32 = reply.body().deserialize()?;
        return Ok((conn, SessionCookie::FreedesktopScreenSaver(cookie)));
    }

    Err(gnome.unwrap_err())
}

impl Drop for Assertion {
    fn drop(&mut self) {
        // The logind fd closes on drop. Release session inhibitors explicitly
        // (closing the connection would also do it, but be tidy).
        if let Some((conn, cookie)) = &self.session {
            let _ = match *cookie {
                SessionCookie::Gnome(c) => conn.call_method(
                    Some("org.gnome.SessionManager"),
                    "/org/gnome/SessionManager",
                    Some("org.gnome.SessionManager"),
                    "Uninhibit",
                    &(c,),
                ),
                SessionCookie::FreedesktopScreenSaver(c) => conn.call_method(
                    Some("org.freedesktop.ScreenSaver"),
                    "/org/freedesktop/ScreenSaver",
                    Some("org.freedesktop.ScreenSaver"),
                    "UnInhibit",
                    &(c,),
                ),
            };
        }
    }
}
