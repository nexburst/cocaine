//! cocaine — keep your computer awake. A tiny Rust alternative to Caffeine for macOS and Linux.
#![cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]

mod duration;
mod icon;

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod assertion;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod tray;

use std::time::Duration;

use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(
    version,
    about = "Keep your computer awake. A tiny Rust alternative to Caffeine for macOS and Linux."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    #[command(flatten)]
    tray: TrayArgs,
}

#[derive(Args)]
struct TrayArgs {
    /// Default session length when toggling from the menu bar (e.g. 30m, 2h). Default: indefinitely.
    #[arg(short = 't', long, value_parser = duration::parse)]
    duration: Option<Duration>,

    /// Also keep the display on (no blanking or screen lock), not just the system.
    #[arg(short, long)]
    display: bool,

    /// Start with sleep prevention already active.
    #[arg(short, long)]
    active: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Keep the computer awake from the terminal, without a menu bar icon.
    Run(RunArgs),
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

fn main() {
    let cli = Cli::parse();
    let code = match cli.command {
        Some(Command::Run(args)) => cli_run(args),
        None => tray_run(cli.tray),
    };
    std::process::exit(code);
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn tray_run(args: TrayArgs) -> i32 {
    tray::run(args.duration, args.display, args.active)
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
fn tray_run(_: TrayArgs) -> i32 {
    eprintln!("cocaine only supports macOS and Linux.");
    1
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn cli_run(_: RunArgs) -> i32 {
    eprintln!("cocaine only supports macOS and Linux.");
    1
}
