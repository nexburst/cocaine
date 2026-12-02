# cocaine ☕

Keep your computer awake. A tiny Rust alternative to [Caffeine](https://www.caffeine-app.net/) for **macOS** and **Linux** (Ubuntu and other GNOME desktops, KDE, …).

`cocaine` puts a coffee cup in your menu bar / top bar. Turn it on and your computer won't fall asleep; turn it off and it will. It uses the operating system's own sleep-inhibition APIs, so there's no mouse-jiggling or other hacks.

## Install

### macOS

```sh
cargo install --git https://github.com/nexburst/cocaine
```

### Ubuntu / Debian

```sh
sudo apt install libgtk-3-dev libayatana-appindicator3-dev
cargo install --git https://github.com/nexburst/cocaine
```

The cup appears in the top bar via AppIndicator support, which Ubuntu enables by default. On vanilla GNOME, install the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/).

## Menu bar app

```sh
cocaine            # start the menu bar app
cocaine -a         # start already active
cocaine -t 1h      # "Activate" lasts 1 hour instead of indefinitely
cocaine -d         # also keep the display on
```

- **macOS:** left-click the cup to toggle; right-click for the menu.
- **Linux:** click the cup to open the menu (AppIndicators don't support click-to-toggle).
- Menu: *Activate/Deactivate*, *Activate for* (5 min … 5 hours, or indefinitely), *Keep display on*, *Quit*.
- While a timed session is running, the remaining time is shown next to the cup.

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

- **macOS:** System Settings → General → Login Items → add `~/.cargo/bin/cocaine`.
- **Linux:** create `~/.config/autostart/cocaine.desktop`:

  ```ini
  [Desktop Entry]
  Type=Application
  Name=cocaine
  Exec=/home/YOU/.cargo/bin/cocaine
  X-GNOME-Autostart-enabled=true
  ```

## License

MIT
