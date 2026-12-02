//! Menu bar / top bar app.
//!
//! macOS: left-click the bottle to toggle, right-click for options.
//! Linux: an AppIndicator; click opens the menu (AppIndicators have no click events).

use std::time::{Duration, Instant};

use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(target_os = "macos")]
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::assertion::{Assertion, Kind};
use crate::{duration, icon};

const PRESETS: &[(&str, Option<u64>)] = &[
    ("Indefinitely", None),
    ("5 minutes", Some(5 * 60)),
    ("10 minutes", Some(10 * 60)),
    ("15 minutes", Some(15 * 60)),
    ("30 minutes", Some(30 * 60)),
    ("1 hour", Some(3600)),
    ("2 hours", Some(2 * 3600)),
    ("5 hours", Some(5 * 3600)),
];

enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

struct App {
    tray: TrayIcon,
    toggle: MenuItem,
    display: CheckMenuItem,
    quit: MenuId,
    presets: Vec<(MenuId, Option<Duration>)>,
    assertion: Option<Assertion>,
    deadline: Option<Instant>,
    default_duration: Option<Duration>,
}

impl App {
    fn kind(&self) -> Kind {
        if self.display.is_checked() {
            Kind::Display
        } else {
            Kind::System
        }
    }

    fn activate(&mut self, dur: Option<Duration>) {
        // Re-create so a changed display setting takes effect.
        self.assertion = None;
        match Assertion::new(self.kind(), "cocaine: user requested") {
            Ok(a) => {
                self.assertion = Some(a);
                self.deadline = dur.map(|d| Instant::now() + d);
            }
            Err(e) => eprintln!("cocaine: {e}"),
        }
        self.refresh();
    }

    fn deactivate(&mut self) {
        self.assertion = None;
        self.deadline = None;
        self.refresh();
    }

    fn toggle(&mut self) {
        if self.assertion.is_some() {
            self.deactivate();
        } else {
            self.activate(self.default_duration);
        }
    }

    fn refresh(&self) {
        let active = self.assertion.is_some();
        let _ = set_icon(&self.tray, active);
        self.toggle
            .set_text(if active { "Deactivate" } else { "Activate" });
        let tooltip = match (active, self.deadline) {
            (false, _) => "cocaine: inactive".to_string(),
            (true, None) => "cocaine: active indefinitely".to_string(),
            (true, Some(_)) => "cocaine: active (timed)".to_string(),
        };
        let _ = self.tray.set_tooltip(Some(tooltip));
        self.update_title();
    }

    fn update_title(&self) {
        match (self.assertion.is_some(), self.deadline) {
            (true, Some(d)) => {
                let left = d.saturating_duration_since(Instant::now());
                self.tray.set_title(Some(duration::format_remaining(left)));
            }
            _ => self.tray.set_title(None::<&str>),
        }
    }
}

pub fn run(default_duration: Option<Duration>, display: bool, start_active: bool) -> i32 {
    // One bottle in the menu bar: launching again (Spotlight, login item, a
    // terminal) while it is already running does nothing.
    let _lock = match single_instance_lock() {
        Ok(lock) => lock,
        Err(()) => {
            eprintln!("cocaine is already running; look for the soda bottle in the menu bar.");
            return 0;
        }
    };
    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    // No Dock icon, no app switcher entry: menu bar only.
    #[cfg(target_os = "macos")]
    event_loop.set_activation_policy(ActivationPolicy::Accessory);

    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        let _ = proxy.send_event(UserEvent::Tray(e));
    }));
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let _ = proxy.send_event(UserEvent::Menu(e));
    })));

    let mut app: Option<App> = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            // The tray icon must be created once the event loop is running.
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                let toggle = MenuItem::new("Activate", true, None);
                let display_item = CheckMenuItem::new("Keep display on", true, display, None);
                let quit = MenuItem::new("Quit cocaine", true, None);

                let activate_for = Submenu::new("Activate for", true);
                let mut presets = Vec::new();
                for (label, secs) in PRESETS {
                    let item = MenuItem::new(*label, true, None);
                    presets.push((item.id().clone(), secs.map(Duration::from_secs)));
                    activate_for.append(&item).expect("menu append");
                }

                menu.append_items(&[
                    &toggle,
                    &activate_for,
                    &PredefinedMenuItem::separator(),
                    &display_item,
                    &PredefinedMenuItem::separator(),
                    &quit,
                ])
                .expect("menu append");

                let tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_menu_on_left_click(false)
                    .with_icon(bottle_icon(false))
                    .with_tooltip("cocaine")
                    .build()
                    .expect("failed to create menu bar icon");

                let mut a = App {
                    tray,
                    toggle,
                    display: display_item,
                    quit: quit.id().clone(),
                    presets,
                    assertion: None,
                    deadline: None,
                    default_duration,
                };
                if start_active {
                    a.activate(default_duration);
                } else {
                    a.refresh();
                }
                app = Some(a);
            }

            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            })) => {
                if let Some(a) = app.as_mut() {
                    a.toggle();
                }
            }

            Event::UserEvent(UserEvent::Menu(ev)) => {
                let Some(a) = app.as_mut() else { return };
                if ev.id == a.quit {
                    a.deactivate();
                    *control_flow = ControlFlow::Exit;
                    return;
                } else if ev.id == *a.toggle.id() {
                    a.toggle();
                } else if ev.id == *a.display.id() {
                    // Apply the new mode to an active session, keeping its deadline.
                    if a.assertion.is_some() {
                        let remaining = a
                            .deadline
                            .map(|d| d.saturating_duration_since(Instant::now()));
                        a.activate(remaining);
                    }
                } else if let Some((_, dur)) = a.presets.iter().find(|(id, _)| *id == ev.id) {
                    let dur = *dur;
                    a.activate(dur);
                }
            }

            _ => {}
        }

        // Expire timed sessions and tick the countdown in the menu bar.
        if let Some(a) = app.as_mut()
            && let Some(deadline) = a.deadline
        {
            let now = Instant::now();
            if now >= deadline {
                a.deactivate();
            } else {
                a.update_title();
                let next_tick = now + Duration::from_secs(1);
                *control_flow = ControlFlow::WaitUntil(next_tick.min(deadline));
            }
        }
    })
}

/// Takes a per-user lock for the lifetime of the menu bar app. `Err` means
/// another instance holds it; `Ok(None)` means no lock file could be made,
/// in which case running anyway beats refusing to start.
fn single_instance_lock() -> Result<Option<std::fs::File>, ()> {
    use std::os::unix::io::AsRawFd;

    // SAFETY: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let path = dir.join(format!("cocaine-{uid}.lock"));
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
    else {
        return Ok(None);
    };
    // SAFETY: the fd is valid while `file` lives; the lock is released when it closes.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        Ok(Some(file))
    } else {
        Err(())
    }
}

fn bottle_icon(active: bool) -> Icon {
    Icon::from_rgba(icon::bottle(active), icon::SIZE, icon::SIZE).expect("valid icon")
}

/// macOS template images are tinted by the system to match the menu bar.
#[cfg(target_os = "macos")]
fn set_icon(tray: &TrayIcon, active: bool) -> tray_icon::Result<()> {
    tray.set_icon_templated(Some(bottle_icon(active)))
}

#[cfg(not(target_os = "macos"))]
fn set_icon(tray: &TrayIcon, active: bool) -> tray_icon::Result<()> {
    tray.set_icon(Some(bottle_icon(active)))
}
