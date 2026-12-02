# cocaine ☕

Keep your Mac awake. A tiny, dependency-light Rust alternative to [Caffeine](https://www.caffeine-app.net/).

`cocaine` puts a coffee cup in your menu bar. Click it and your Mac won't fall asleep; click again and it will. It uses the same IOKit power assertions as Apple's `caffeinate`, so there's no mouse-jiggling or other hacks.

## Install

```sh
cargo install --git https://github.com/pedrosanzmtz/cocaine
```

## Menu bar app

```sh
cocaine            # start the menu bar app
cocaine -a         # start already active
cocaine -t 1h      # left-click activates for 1 hour instead of indefinitely
cocaine -d         # also keep the display on
```

- **Left-click** the cup to toggle.
- **Right-click** for the menu: *Activate for* (5 min … 5 hours, or indefinitely), *Keep display on*, *Quit*.
- While a timed session is running, the remaining time is shown next to the cup.

The cup is a template image, so it follows light/dark mode. There's no Dock icon.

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

`cocaine` holds an IOKit power assertion (`PreventUserIdleSystemSleep`, or `PreventUserIdleDisplaySleep` with `-d`) for as long as it's active. macOS releases assertions automatically when the process exits, so a crash can never leave your Mac stuck awake. You can see it in `pmset -g assertions`.

## Start at login

System Settings → General → Login Items → add the `cocaine` binary (usually `~/.cargo/bin/cocaine`).

## License

MIT
