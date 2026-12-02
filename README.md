# cocaine 🥤

Keep your computer awake. A tiny Rust alternative to [Caffeine](https://www.caffeine-app.net/) for **macOS** and **Linux** (Ubuntu and other GNOME desktops, KDE, …).

`cocaine` puts a soda bottle in your menu bar / top bar. Turn it on and your computer won't fall asleep; turn it off and it will. It uses the operating system's own sleep-inhibition APIs, so there's no mouse-jiggling or other hacks.

## Install

macOS and Linux (x86_64 and arm64), no sudo:

```sh
curl -fsSL https://raw.githubusercontent.com/nexburst/cocaine/main/install.sh | sh
```

On **macOS** this installs `cocaine.app` into `/Applications` (or `~/Applications`), so you start it like any app: press **⌘Space**, type `cocaine`, hit Return. On **Linux** it adds an app-launcher entry. Either way the `cocaine` command goes in `~/.local/bin`. The download is checked against the release's `SHA256SUMS` first, and running the script again upgrades.

Only one cocaine runs at a time: starting it again while the bottle is already in the menu bar does nothing.

- Start at login too: `... | sh -s -- --autostart` (a LaunchAgent on macOS, `~/.config/autostart` on Linux)
- Uninstall: `... | sh -s -- --uninstall`
- A specific version: `COCAINE_VERSION=v0.2.0`; other places: `COCAINE_INSTALL_DIR=/path` (the command), `COCAINE_APP_DIR=/path` (macOS, the app)

On Linux the top-bar icon needs `libayatana-appindicator3-1`, which Ubuntu desktops already have. On vanilla GNOME, also install the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/).

### From source

```sh
# Ubuntu/Debian only: sudo apt install libgtk-3-dev libayatana-appindicator3-dev
cargo install --git https://github.com/nexburst/cocaine
```

## Menu bar app

Start it from Spotlight (macOS) or the app launcher (Linux), or from a terminal:

```sh
cocaine            # start the menu bar app
cocaine -a         # start already active
cocaine -t 1h      # "Activate" lasts 1 hour instead of indefinitely
cocaine -d         # also keep the display on
```

- **macOS:** left-click the bottle to toggle; right-click for the menu.
- **Linux:** click the bottle to open the menu (AppIndicators don't support click-to-toggle).
- Menu: *Activate/Deactivate*, *Activate for* (5 min … 5 hours, or indefinitely), *Keep display on*, *Quit*.
- While a timed session is running, the remaining time is shown next to the bottle. It's a full bottle with fizz while active, an empty outline while off.

## Terminal mode

```sh
cocaine run                     # stay awake until Ctrl-C
cocaine run -t 90m              # stay awake for 90 minutes
cocaine run -d -t 30m           # ...and keep the display on
cocaine run -w 1234             # stay awake until PID 1234 exits
cocaine run -- cargo build      # stay awake while a command runs (exit code is passed through)
```

Durations accept `90` (seconds), `45s`, `15m`, `2h`, `1d`, or combinations like `1h30m`.

## How it works

| | System awake | Display awake (`-d`) |
|---|---|---|
| **macOS** | IOKit `PreventUserIdleSystemSleep` assertion | IOKit `PreventUserIdleDisplaySleep` assertion |
| **Linux** | systemd-logind `sleep:idle` block inhibitor + GNOME session "suspend" inhibitor | + GNOME session "idle" inhibitor, or `org.freedesktop.ScreenSaver.Inhibit` on other desktops |

Every one of these is released automatically by the OS when the process exits, so a crash can never leave your computer stuck awake. Inspect them with `pmset -g assertions` (macOS) or `systemd-inhibit --list` (Linux).

Over SSH, polkit usually won't let a remote session take a logind inhibitor. `cocaine` then prints a note and relies on the desktop-session inhibitor, which still prevents GNOME's automatic suspend.

## Start at login

Install with `--autostart` (see above), or by hand:

- **macOS:** System Settings → General → Login Items → **+** → `cocaine` in Applications.
- **Linux:** copy the menu entry: `cp ~/.local/share/applications/cocaine.desktop ~/.config/autostart/`.

## Releasing

Bump `version` in `Cargo.toml`, merge, then push a tag `vX.Y.Z`. The release workflow builds all four targets, tests `install.sh` against them, and publishes the GitHub release with `SHA256SUMS`.

## License

MIT
