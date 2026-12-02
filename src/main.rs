//! cocaine — keep your computer awake. A tiny Rust alternative to Caffeine for macOS and Linux.
#![cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]

mod duration;
mod icon;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod assertion;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod instance;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod state;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod tray;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod update;

use std::time::Duration;

use clap::{Args, CommandFactory, Parser, Subcommand};

#[derive(Parser)]
#[command(
    version,
    about = "Keep your computer awake. A tiny Rust alternative to Caffeine for macOS and Linux.",
    after_help = "Run without a command from Spotlight, the app launcher or a login item, cocaine starts the menu bar app."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Start the menu bar app (in the background).
    Start(StartArgs),
    /// Keep the computer awake from the terminal, without a menu bar icon.
    Run(RunArgs),
    /// Show the menu bar app's current settings.
    Status,
    /// Update cocaine to the latest release.
    Update(UpdateArgs),
}

#[derive(Args, Default)]
struct StartArgs {
    /// What "Activate" and a left-click use (e.g. 30m, 2h). Default: indefinitely.
    #[arg(short = 't', long, value_parser = duration::parse)]
    duration: Option<Duration>,

    /// Also keep the display on (no blanking or screen lock), not just the system.
    #[arg(short, long)]
    display: bool,

    /// Start with sleep prevention already active.
    #[arg(short, long)]
    active: bool,

    /// Stay attached to the terminal instead of starting in the background.
    #[arg(long)]
    foreground: bool,

    /// Start active for this long, or "indefinitely" (used when restarting after an update).
    #[arg(long, hide = true)]
    resume: Option<String>,
}

#[derive(Args)]
struct RunArgs {
    /// Stop after this long (e.g. 90, 45s, 15m, 2h, 1h30m).
    #[arg(short = 't', long, value_parser = duration::parse)]
    duration: Option<Duration>,

    /// Also keep the display on (no blanking or screen lock), not just the system.
    #[arg(short, long)]
    display: bool,

    /// Stop when the process with this PID exits.
    #[arg(short, long)]
    wait: Option<u32>,

    /// Run this command and stay awake until it finishes.
    #[arg(last = true)]
    command: Vec<String>,
}

#[derive(Args)]
struct UpdateArgs {
    /// Only say whether a newer release exists; don't install it.
    #[arg(long)]
    check: bool,
}

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Some(Command::Start(args)) => start(args),
        Some(Command::Run(args)) => cli_run(args),
        Some(Command::Status) => status(),
        Some(Command::Update(args)) => cli_update(args),
        None if in_terminal() => {
            let _ = Cli::command().print_help();
            0
        }
        // Spotlight, Finder, a launcher or a login item: no terminal.
        None => start(StartArgs {
            foreground: true,
            ..Default::default()
        }),
    };
    std::process::exit(code);
}

fn in_terminal() -> bool {
    // SAFETY: isatty only inspects the descriptor.
    unsafe { libc::isatty(0) == 1 || libc::isatty(1) == 1 }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn start(args: StartArgs) -> i32 {
    let resume = match args.resume.as_deref() {
        None => None,
        Some("indefinitely") => Some(None),
        Some(s) => match duration::parse(s) {
            Ok(d) => Some(Some(d)),
            Err(e) => {
                eprintln!("cocaine: --resume: {e}");
                return 2;
            }
        },
    };
    if args.foreground {
        return tray::run(tray::Options {
            default_duration: args.duration,
            display: args.display,
            start_active: resume.or(args.active.then_some(args.duration)),
        });
    }

    if instance::menu_bar_app_running() {
        println!("cocaine is already running; look for the soda bottle in the menu bar.");
        return 0;
    }
    // The same command, detached from this terminal.
    let mut fwd = vec!["start".to_string(), "--foreground".to_string()];
    if let Some(d) = args.duration {
        fwd.extend(["--duration".into(), d.as_secs().to_string()]);
    }
    if args.display {
        fwd.push("--display".into());
    }
    if args.active {
        fwd.push("--active".into());
    }
    match update::current_exe().and_then(|exe| launch_detached(&exe, &fwd)) {
        Ok(()) => {
            println!("Started cocaine; look for the soda bottle in the menu bar.");
            0
        }
        Err(e) => {
            eprintln!("cocaine: could not start the menu bar app: {e}");
            1
        }
    }
}

/// Starts the menu bar app in its own session, with no terminal attached.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn launch_detached(exe: &std::path::Path, args: &[String]) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut cmd = match update::app_bundle(exe) {
        // Through LaunchServices, so macOS sees it as cocaine.app.
        Some(app) if cfg!(target_os = "macos") => {
            let mut c = Command::new("open");
            c.arg(app).arg("--args");
            c
        }
        _ => Command::new(exe),
    };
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
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn status() -> i32 {
    use state::State;

    println!("cocaine {}", update::CURRENT);
    if !instance::menu_bar_app_running() {
        println!("Menu bar app:   not running (start it with: cocaine start)");
        return 0;
    }
    let Some(s) = State::load() else {
        println!("Menu bar app:   running (its settings are not available)");
        return 0;
    };
    let version_note = if s.version != update::CURRENT && !s.version.is_empty() {
        format!(", version {}", s.version)
    } else {
        String::new()
    };
    println!("Menu bar app:   running (pid {}{version_note})", s.pid);
    let now = state::now_unix();
    let line = match (s.active, s.until) {
        (false, _) => "off (your computer can sleep)".to_string(),
        (true, None) => "active, indefinitely".to_string(),
        (true, Some(until)) => format!(
            "active, {} left (until {})",
            duration::format_remaining(Duration::from_secs(until.saturating_sub(now))),
            state::clock(until)
        ),
    };
    println!("Sleep:          {line}");
    println!(
        "Keep display:   {}",
        if s.display {
            "on"
        } else {
            "off (the screen may still blank)"
        }
    );
    println!(
        "Activate uses:  {}",
        match s.default_duration {
            None => "indefinitely".to_string(),
            Some(d) => duration::human(d),
        }
    );
    0
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn cli_update(args: UpdateArgs) -> i32 {
    let tag = match update::latest_tag() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cocaine: could not check for updates: {e}");
            return 1;
        }
    };
    if !update::is_newer(&tag, update::CURRENT) {
        println!("cocaine {} is up to date.", update::CURRENT);
        return 0;
    }
    if args.check {
        println!(
            "cocaine {tag} is available (you have {}). Run: cocaine update",
            update::CURRENT
        );
        return 0;
    }
    println!("Updating cocaine {} to {tag}…", update::CURRENT);
    let result = update::current_exe().and_then(|exe| update::install(&tag, &exe, None));
    if let Err(e) = result {
        eprintln!("cocaine: {e}");
        return 1;
    }
    if instance::menu_bar_app_running() {
        println!(
            "The menu bar app is still running the old version: choose Quit cocaine in its menu, then start it again (or run: cocaine start)."
        );
    }
    0
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn cli_run(args: RunArgs) -> i32 {
    use assertion::{Assertion, Kind};
    use std::time::Instant;

    let kind = if args.display {
        Kind::Display
    } else {
        Kind::System
    };
    let _assertion = match Assertion::new(kind, "cocaine run") {
        Ok(a) => a,
        Err(e) => {
            eprintln!("cocaine: {e}");
            return 1;
        }
    };

    if !args.command.is_empty() {
        // The assertion lives until the child exits (or we are killed, which releases it too).
        return match std::process::Command::new(&args.command[0])
            .args(&args.command[1..])
            .status()
        {
            Ok(status) => status.code().unwrap_or(1),
            Err(e) => {
                eprintln!("cocaine: failed to run '{}': {e}", args.command[0]);
                127
            }
        };
    }

    let deadline = args.duration.map(|d| Instant::now() + d);
    match (deadline, args.wait) {
        (None, None) => eprintln!("cocaine: keeping your computer awake. Press Ctrl-C to stop."),
        (Some(_), _) => eprintln!(
            "cocaine: keeping your computer awake for {}.",
            duration::format_remaining(args.duration.unwrap())
        ),
        (None, Some(pid)) => {
            eprintln!("cocaine: keeping your computer awake until PID {pid} exits.")
        }
    }

    loop {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return 0;
        }
        if let Some(pid) = args.wait
            && !process_alive(pid)
        {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn process_alive(pid: u32) -> bool {
    // SAFETY: kill with signal 0 only checks for existence/permission.
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn unsupported() -> i32 {
    eprintln!("cocaine only supports macOS and Linux.");
    1
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn start(_: StartArgs) -> i32 {
    unsupported()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn cli_run(_: RunArgs) -> i32 {
    unsupported()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn status() -> i32 {
    unsupported()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn cli_update(_: UpdateArgs) -> i32 {
    unsupported()
}
