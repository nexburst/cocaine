//! Menu bar / top bar app.
//!
//! macOS: left-click the bottle to toggle, right-click for options.
//! Linux: an AppIndicator; click opens the menu (AppIndicators have no click events).

use std::time::{Duration, Instant};

use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
#[cfg(target_os = "macos")]
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::assertion::{Assertion, Kind};
use crate::state::{self, State};
use crate::{duration, icon, instance, update};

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

/// How often the menu bar app looks for a new release.
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(24 * 3600);

/// How the menu bar app starts.
pub struct Options {
    /// What "Activate" and a left-click use; `None` is indefinitely.
    pub default_duration: Option<Duration>,
    pub display: bool,
    /// Start active for this long (`Some(None)`: indefinitely).
    pub start_active: Option<Option<Duration>>,
}

enum UserEvent {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    /// A finished update check: the latest tag, and whether the user asked.
    Checked(Result<String, String>, bool),
    /// A finished update install.
    Installed(Result<(), String>),
}

enum Updates {
    Idle,
    Checking,
    UpToDate,
    Available(String),
    Installing(String),
    Failed,
}

struct App {
    tray: TrayIcon,
    proxy: EventLoopProxy<UserEvent>,
    status: MenuItem,
    toggle: MenuItem,
    display: CheckMenuItem,
    update_item: MenuItem,
    quit: MenuId,
    presets: Vec<(CheckMenuItem, Option<Duration>)>,
    assertion: Option<Assertion>,
    deadline: Option<Instant>,
    /// Which "Activate for" entry the current session came from.
    selected: Option<usize>,
    default_duration: Option<Duration>,
    updates: Updates,
    next_check: Instant,
    /// This program, found at startup: an update replaces the file, after
    /// which Linux no longer reports its path.
    exe: Result<std::path::PathBuf, String>,
}

impl App {
    fn kind(&self) -> Kind {
        if self.display.is_checked() {
            Kind::Display
        } else {
            Kind::System
        }
    }

    fn activate(&mut self, dur: Option<Duration>, selected: Option<usize>) {
        // Re-create so a changed display setting takes effect.
        self.assertion = None;
        match Assertion::new(self.kind(), "cocaine: user requested") {
            Ok(a) => {
                self.assertion = Some(a);
                self.deadline = dur.map(|d| Instant::now() + d);
                self.selected = selected;
            }
            Err(e) => eprintln!("cocaine: {e}"),
        }
        self.refresh();
    }

    fn deactivate(&mut self) {
        self.assertion = None;
        self.deadline = None;
        self.selected = None;
        self.refresh();
    }

    fn toggle(&mut self) {
        if self.assertion.is_some() {
            self.deactivate();
        } else {
            let dur = self.default_duration;
            let preset = self.presets.iter().position(|(_, d)| *d == dur);
            self.activate(dur, preset);
        }
    }

    fn remaining(&self) -> Option<Duration> {
        self.deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
    }

    /// One line describing the current state, for the menu and tooltip.
    fn describe(&self) -> String {
        let display = if self.display.is_checked() {
            " · display on"
        } else {
            ""
        };
        match (self.assertion.is_some(), self.remaining()) {
            (false, _) => "Off: your computer can sleep".to_string(),
            (true, None) => format!("Active · indefinitely{display}"),
            (true, Some(left)) => format!(
                "Active · {} left, until {}{display}",
                duration::format_remaining(left),
                state::clock(state::now_unix() + left.as_secs())
            ),
        }
    }

    fn refresh(&self) {
        let active = self.assertion.is_some();
        let _ = set_icon(&self.tray, active);
        self.toggle
            .set_text(if active { "Deactivate" } else { "Activate" });
        for (i, (item, _)) in self.presets.iter().enumerate() {
            item.set_checked(active && self.selected == Some(i));
        }
        self.tick();
    }

    /// The parts that change every second: countdown, status line, state file.
    fn tick(&self) {
        let text = self.describe();
        self.status.set_text(&text);
        let _ = self.tray.set_tooltip(Some(format!("cocaine: {text}")));
        match (self.assertion.is_some(), self.remaining()) {
            (true, Some(left)) => self.tray.set_title(Some(duration::format_remaining(left))),
            _ => self.tray.set_title(None::<&str>),
        }
        self.save_state();
    }

    fn save_state(&self) {
        State {
            version: update::CURRENT.to_string(),
            pid: std::process::id(),
            active: self.assertion.is_some(),
            until: self
                .remaining()
                .filter(|_| self.assertion.is_some())
                .map(|left| state::now_unix() + left.as_secs()),
            display: self.display.is_checked(),
            default_duration: self.default_duration,
        }
        .save();
    }

    fn set_updates(&mut self, u: Updates) {
        let (text, enabled) = match &u {
            Updates::Idle => ("Check for Updates…".to_string(), true),
            Updates::Checking => ("Checking for Updates…".to_string(), false),
            Updates::UpToDate => (format!("cocaine {} is up to date", update::CURRENT), true),
            Updates::Available(tag) => (format!("Update to {tag}…"), true),
            Updates::Installing(tag) => (format!("Updating to {tag}…"), false),
            Updates::Failed => ("Update failed (see log): try again".to_string(), true),
        };
        self.update_item.set_text(text);
        self.update_item.set_enabled(enabled);
        self.updates = u;
    }

    fn check_for_updates(&mut self, asked: bool) {
        self.next_check = Instant::now() + UPDATE_CHECK_EVERY;
        if matches!(self.updates, Updates::Checking | Updates::Installing(_)) {
            return;
        }
        // A quiet check doesn't change the menu unless it finds something.
        if asked {
            self.set_updates(Updates::Checking);
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(UserEvent::Checked(update::latest_tag(), asked));
        });
    }

    fn install_update(&mut self, tag: String) {
        self.set_updates(Updates::Installing(tag.clone()));
        let proxy = self.proxy.clone();
        let exe = self.exe.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let exe = exe?;
                let log = open_log().map_err(|e| format!("cannot write the update log: {e}"))?;
                update::install(&tag, &exe, Some(log))
            })();
            let _ = proxy.send_event(UserEvent::Installed(result));
        });
    }

    /// Arguments that start the new version in the same state as this one.
    fn relaunch_args(&self) -> Vec<String> {
        let mut args = vec!["start".to_string(), "--foreground".to_string()];
        if let Some(d) = self.default_duration {
            args.push("--duration".into());
            args.push(d.as_secs().to_string());
        }
        if self.display.is_checked() {
            args.push("--display".into());
        }
        if self.assertion.is_some() {
            args.push("--resume".into());
            args.push(match self.remaining() {
                Some(left) => left.as_secs().max(1).to_string(),
                None => "indefinitely".into(),
            });
        }
        args
    }
}

fn open_log() -> std::io::Result<std::fs::File> {
    let path = update::log_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)?;
    use std::io::Write;
    writeln!(
        f,
        "--- cocaine {} update, {}",
        update::CURRENT,
        state::now_unix()
    )?;
    Ok(f)
}

fn log_line(msg: &str) {
    if let Ok(mut f) = open_log() {
        use std::io::Write;
        let _ = writeln!(f, "{msg}");
    }
}

pub fn run(opts: Options) -> i32 {
    // One bottle in the menu bar: launching again (Spotlight, login item, a
    // terminal) while it is already running does nothing.
    let _lock = match instance::lock() {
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
    let proxy = event_loop.create_proxy();

    let mut app: Option<App> = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            // The tray icon must be created once the event loop is running.
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                let status = MenuItem::new("Off", false, None);
                let toggle = MenuItem::new("Activate", true, None);
                let display_item = CheckMenuItem::new("Keep display on", true, opts.display, None);
                let update_item = MenuItem::new("Check for Updates…", true, None);
                let quit = MenuItem::new("Quit cocaine", true, None);

                let activate_for = Submenu::new("Activate for", true);
                let mut presets = Vec::new();
                for (label, secs) in PRESETS {
                    let item = CheckMenuItem::new(*label, true, false, None);
                    activate_for.append(&item).expect("menu append");
                    presets.push((item, secs.map(Duration::from_secs)));
                }

                menu.append_items(&[
                    &status,
                    &PredefinedMenuItem::separator(),
                    &toggle,
                    &activate_for,
                    &PredefinedMenuItem::separator(),
                    &display_item,
                    &PredefinedMenuItem::separator(),
                    &update_item,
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
                    proxy: proxy.clone(),
                    status,
                    toggle,
                    display: display_item,
                    update_item,
                    quit: quit.id().clone(),
                    presets,
                    assertion: None,
                    deadline: None,
                    selected: None,
                    default_duration: opts.default_duration,
                    updates: Updates::Idle,
                    next_check: Instant::now(),
                    exe: update::current_exe(),
                };
                match opts.start_active {
                    Some(dur) => {
                        let preset = a.presets.iter().position(|(_, d)| *d == dur);
                        a.activate(dur, preset);
                    }
                    None => a.refresh(),
                }
                a.check_for_updates(false);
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
                    State::remove();
                    *control_flow = ControlFlow::Exit;
                    return;
                } else if ev.id == *a.toggle.id() {
                    a.toggle();
                } else if ev.id == *a.display.id() {
                    // Apply the new mode to an active session, keeping its deadline.
                    if a.assertion.is_some() {
                        let (left, sel) = (a.remaining(), a.selected);
                        a.activate(left, sel);
                    } else {
                        a.refresh();
                    }
                } else if ev.id == *a.update_item.id() {
                    match &a.updates {
                        Updates::Available(tag) => {
                            let tag = tag.clone();
                            a.install_update(tag);
                        }
                        Updates::Checking | Updates::Installing(_) => {}
                        _ => a.check_for_updates(true),
                    }
                } else if let Some(i) = a.presets.iter().position(|(item, _)| *item.id() == ev.id) {
                    let dur = a.presets[i].1;
                    a.activate(dur, Some(i));
                }
            }

            Event::UserEvent(UserEvent::Checked(result, asked)) => {
                let Some(a) = app.as_mut() else { return };
                match result {
                    Ok(tag) if update::is_newer(&tag, update::CURRENT) => {
                        a.set_updates(Updates::Available(tag))
                    }
                    Ok(_) if asked => a.set_updates(Updates::UpToDate),
                    Ok(_) => {}
                    Err(e) if asked => {
                        log_line(&format!("update check failed: {e}"));
                        a.set_updates(Updates::Failed);
                    }
                    // A quiet check that failed (offline, say) changes nothing.
                    Err(_) => {}
                }
            }

            Event::UserEvent(UserEvent::Installed(result)) => {
                let Some(a) = app.as_mut() else { return };
                match result {
                    Ok(()) => {
                        // Start the new version in the same state and step aside.
                        let args = a.relaunch_args();
                        match a.exe.clone().and_then(|exe| {
                            update::relaunch(&exe, &args).map_err(|e| e.to_string())
                        }) {
                            Ok(()) => {
                                a.deactivate();
                                *control_flow = ControlFlow::Exit;
                                return;
                            }
                            Err(e) => {
                                log_line(&format!("updated, but could not restart: {e}"));
                                a.set_updates(Updates::Idle);
                            }
                        }
                    }
                    Err(e) => {
                        log_line(&format!("update failed: {e}"));
                        a.set_updates(Updates::Failed);
                    }
                }
            }

            _ => {}
        }

        let Some(a) = app.as_mut() else { return };
        let now = Instant::now();
        if now >= a.next_check {
            a.check_for_updates(false);
        }
        let mut wake = a.next_check;
        // Expire timed sessions and tick the countdown in the menu bar.
        if let Some(deadline) = a.deadline {
            if now >= deadline {
                a.deactivate();
            } else {
                a.tick();
                wake = wake.min(deadline).min(now + Duration::from_secs(1));
            }
        }
        *control_flow = ControlFlow::WaitUntil(wake);
    })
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
