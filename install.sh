#!/bin/sh
# Installs cocaine from its GitHub release:
#
#   curl -fsSL https://raw.githubusercontent.com/nexburst/cocaine/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/nexburst/cocaine/main/install.sh | sh -s -- --autostart
#
# Puts the cocaine command in ~/.local/bin. No sudo.
# macOS: installs cocaine.app into /Applications (or ~/Applications when
#   /Applications is not writable), so it starts from Spotlight (Cmd-Space),
#   Launchpad or Finder; the command is a link into the app.
# Linux: also adds a menu entry, so cocaine can be started from the app launcher.
# --autostart: also start cocaine at login (Linux: ~/.config/autostart,
#   macOS: a LaunchAgent), and start it now.
# --uninstall: removes everything this script installs.
#
# The download is checked against the release's SHA256SUMS before anything
# is put in place. Running it again upgrades in place.
#
# Environment:
#   COCAINE_VERSION        a release tag (v0.1.0) instead of the latest release
#   COCAINE_INSTALL_DIR    where the command goes (default ~/.local/bin)
#   COCAINE_APP_DIR        macOS: where cocaine.app goes (default: see above)
#   COCAINE_DOWNLOAD_BASE  for tests only: the release's download URL, https://
#                          or file:// (a directory holding the assets and SHA256SUMS)
#
# The whole script is one function called on the last line, so a download
# cut short runs nothing.

cocaine_install() {
  set -eu

  repo="nexburst/cocaine"
  releases="https://github.com/$repo/releases"
  label="com.nexburst.cocaine"

  say() { printf '%s\n' "$*"; }
  warn() { printf 'warning: %s\n' "$*" >&2; }
  die() {
    printf 'error: %s\n' "$*" >&2
    exit 1
  }

  autostart=0
  uninstall=0
  for arg in "$@"; do
    case "$arg" in
    --autostart) autostart=1 ;;
    --uninstall) uninstall=1 ;;
    -h | --help)
      say "usage: install.sh [--autostart] [--uninstall]"
      say "  (no option)  install the cocaine binary (and, on Linux, a menu entry)"
      say "  --autostart  also start cocaine at login, and start it now"
      say "  --uninstall  remove everything this script installed"
      say "Environment: COCAINE_VERSION=v0.1.0, COCAINE_INSTALL_DIR=<dir>"
      return 0
      ;;
    *) die "unknown option '$arg' (try --help)" ;;
    esac
  done

  [ -n "${HOME:-}" ] || die "HOME is not set"
  bin_dir="${COCAINE_INSTALL_DIR:-$HOME/.local/bin}"
  case "$bin_dir" in
  /*) ;;
  *) die "COCAINE_INSTALL_DIR must be an absolute path (got '$bin_dir')" ;;
  esac
  nl='
'
  cr=$(printf '\r')
  case "$bin_dir" in
  *"$nl"* | *"$cr"*) die "COCAINE_INSTALL_DIR must not contain a line break" ;;
  *[\"\`\$\\%\<\>\&]*) die "COCAINE_INSTALL_DIR must not contain \" \` \$ \\ % < > or & (it goes into a desktop entry or plist)" ;;
  esac
  exe="$bin_dir/cocaine"

  data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
  config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
  menu_file="$data_dir/applications/cocaine.desktop"
  autostart_file="$config_dir/autostart/cocaine.desktop"
  icon_file="$data_dir/icons/hicolor/scalable/apps/cocaine.svg"
  plist="$HOME/Library/LaunchAgents/$label.plist"

  os=$(uname -s)
  arch=$(uname -m)
  case "$os" in
  Linux) platform=linux ;;
  Darwin) platform=macos ;;
  *) die "$os is not supported; cocaine runs on macOS and Linux" ;;
  esac

  # macOS: where cocaine.app goes.
  if [ -n "${COCAINE_APP_DIR:-}" ]; then
    case "$COCAINE_APP_DIR" in
    /*) ;;
    *) die "COCAINE_APP_DIR must be an absolute path (got '$COCAINE_APP_DIR')" ;;
    esac
    case "$COCAINE_APP_DIR" in
    *"$nl"* | *"$cr"* | *[\"\`\$\\%\<\>\&]*) die "COCAINE_APP_DIR must not contain a line break or \" \` \$ \\ % < > &" ;;
    esac
    app_dir="$COCAINE_APP_DIR"
  elif [ -w /Applications ]; then
    app_dir=/Applications
  else
    app_dir="$HOME/Applications"
  fi
  app="$app_dir/cocaine.app"
  app_exe="$app/Contents/MacOS/cocaine"

  # Stops a running cocaine started by the LaunchAgent (macOS).
  launch_agent_stop() {
    if [ "$platform" = macos ] && command -v launchctl >/dev/null 2>&1; then
      launchctl bootout "gui/$(id -u)/$label" >/dev/null 2>&1 || true
    fi
  }

  # True if $1 is a cocaine.app this script installed (never delete another app).
  is_our_app() {
    [ -f "$1/Contents/Info.plist" ] && grep -q "<string>$label</string>" "$1/Contents/Info.plist"
  }

  # --- uninstall -----------------------------------------------------------
  if [ "$uninstall" -eq 1 ]; then
    launch_agent_stop
    removed=0
    for p in "$exe" "$menu_file" "$autostart_file" "$icon_file" "$plist"; do
      if [ -e "$p" ] || [ -L "$p" ]; then
        rm -f -- "$p"
        say "removed $p"
        removed=1
      fi
    done
    if [ "$platform" = macos ]; then
      for a in "$app" /Applications/cocaine.app "$HOME/Applications/cocaine.app"; do
        if is_our_app "$a"; then
          rm -rf -- "$a"
          say "removed $a"
          removed=1
        fi
      done
    fi
    if [ "$platform" = linux ] && command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
    fi
    [ "$removed" -eq 1 ] || say "cocaine is not installed by this script; nothing to remove"
    return 0
  fi

  # --- which build ---------------------------------------------------------
  case "$platform-$arch" in
  linux-x86_64 | linux-amd64) target=x86_64-unknown-linux-gnu ;;
  linux-aarch64 | linux-arm64) target=aarch64-unknown-linux-gnu ;;
  macos-arm64 | macos-aarch64) target=aarch64-apple-darwin ;;
  macos-x86_64)
    target=x86_64-apple-darwin
    # A shell under Rosetta on Apple silicon reports x86_64.
    if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
      target=aarch64-apple-darwin
    fi
    ;;
  *) die "there is no cocaine build for $os $arch; see $releases" ;;
  esac

  # --- where to download from ----------------------------------------------
  command -v curl >/dev/null 2>&1 || die "curl is needed (for example: sudo apt install curl)"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256() { sha256sum "$1" | cut -d' ' -f1; }
  elif command -v shasum >/dev/null 2>&1; then
    sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
  else
    die "sha256sum or shasum is needed to check the download"
  fi

  if [ -n "${COCAINE_DOWNLOAD_BASE:-}" ]; then
    base="${COCAINE_DOWNLOAD_BASE%/}"
  elif [ -n "${COCAINE_VERSION:-}" ]; then
    v="$COCAINE_VERSION"
    case "$v" in v*) ;; *) v="v$v" ;; esac
    case "$v" in *[!v0-9.-]*) die "COCAINE_VERSION must look like v0.1.0 (got '$COCAINE_VERSION')" ;; esac
    printf '%s\n' "$v" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9]+)?$' ||
      die "COCAINE_VERSION must look like v0.1.0 (got '$COCAINE_VERSION')"
    base="$releases/download/$v"
  else
    base="$releases/latest/download"
  fi
  case "$base" in
  https://*) proto="=https" ;;
  file:///*) proto="=file" ;;
  *) die "refusing to download from '$base': only https:// is allowed" ;;
  esac

  tmp=$(mktemp -d "${TMPDIR:-/tmp}/cocaine-install.XXXXXX")
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 130' INT TERM

  fetch() {
    # $1: file name in the release, $2: where to save it.
    curl --fail --silent --show-error --location --proto "$proto" --proto-redir "$proto" \
      --retry 3 --output "$2" "$base/$1" ||
      die "could not download $base/$1"
  }

  fetch SHA256SUMS "$tmp/SHA256SUMS"

  # The one asset for this target listed in SHA256SUMS.
  names=$(awk '{ n = $2; sub(/^\*/, "", n); print n }' "$tmp/SHA256SUMS" |
    grep -E "^cocaine-v[0-9][0-9.-]*-$target\\.tar\\.gz\$" || true)
  count=$(printf '%s' "$names" | grep -c . || true)
  [ "$count" -eq 1 ] || die "the release has $count builds for $target, expected one (see $releases)"
  name="$names"
  case "$name" in */* | .*) die "unexpected file name in SHA256SUMS: $name" ;; esac

  want=$(awk -v n="$name" '{ m = $2; sub(/^\*/, "", m); if (m == n) { print $1; exit } }' "$tmp/SHA256SUMS")
  printf '%s\n' "$want" | grep -Eq '^[0-9a-fA-F]{64}$' || die "no SHA-256 for $name in SHA256SUMS"
  say "Downloading $name"
  fetch "$name" "$tmp/$name"
  got=$(sha256 "$tmp/$name")
  if [ "$(printf '%s' "$got" | tr 'A-F' 'a-f')" != "$(printf '%s' "$want" | tr 'A-F' 'a-f')" ]; then
    die "checksum mismatch for $name (expected $want, got $got); nothing was installed"
  fi

  mkdir "$tmp/x"
  tar -xzf "$tmp/$name" -C "$tmp/x"
  new="$tmp/x/${name%.tar.gz}/cocaine"
  new_app="$tmp/x/${name%.tar.gz}/cocaine.app"
  [ -f "$new" ] || die "$name has no cocaine binary inside"

  # --- put it in place -----------------------------------------------------
  # A running copy keeps running the old file until restarted; every move
  # below replaces the old one in one step.
  mkdir -p "$bin_dir"
  if [ "$platform" = macos ] && [ -d "$new_app" ]; then
    if [ -e "$app" ] && ! is_our_app "$app"; then
      die "$app exists and is not cocaine's; move it away or set COCAINE_APP_DIR"
    fi
    mkdir -p "$app_dir" || die "could not create $app_dir"
    rm -rf "$app_dir/.cocaine.app.new"
    cp -R "$new_app" "$app_dir/.cocaine.app.new" || {
      rm -rf "$app_dir/.cocaine.app.new"
      die "could not copy cocaine.app to $app_dir"
    }
    rm -rf "$app"
    mv "$app_dir/.cocaine.app.new" "$app"
    # The command is a link into the app, so there is one copy to upgrade.
    ln -sfn "$app_exe" "$exe.new.$$"
    mv -f "$exe.new.$$" "$exe"
    # Let Spotlight find it right away instead of at its next scan.
    if command -v mdimport >/dev/null 2>&1; then mdimport "$app" >/dev/null 2>&1 || true; fi
    launch_exe="$app_exe"
    version=$("$exe" --version 2>/dev/null || echo "${name%-"$target".tar.gz}")
    say "Installed $version to $app"
    say "Start it with Cmd-Space, then type cocaine. The cocaine command is linked at $exe"
  else
    cp "$new" "$exe.new.$$"
    chmod 755 "$exe.new.$$"
    mv -f "$exe.new.$$" "$exe"
    launch_exe="$exe"
    version=$("$exe" --version 2>/dev/null || echo "${name%-"$target".tar.gz}")
    say "Installed $version to $exe"
  fi

  # macOS LaunchAgent that starts cocaine at login.
  write_plist() {
    mkdir -p "$(dirname "$plist")"
    cat >"$plist.new.$$" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>$label</string>
  <key>ProgramArguments</key>
  <array>
    <string>$launch_exe</string>
    <string>start</string>
    <string>--foreground</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>ProcessType</key>
  <string>Interactive</string>
</dict>
</plist>
EOF
    mv -f "$plist.new.$$" "$plist"
  }

  desktop_entry() {
    # $1: the file to write, $2: extra lines.
    mkdir -p "$(dirname "$1")"
    cat >"$1.new.$$" <<EOF
[Desktop Entry]
Type=Application
Name=cocaine
Comment=Keep your computer awake
Exec="$exe" start --foreground
TryExec=$exe
Icon=cocaine
Terminal=false
Categories=Utility;
$2
EOF
    mv -f "$1.new.$$" "$1"
  }

  if [ "$platform" = linux ]; then
    mkdir -p "$(dirname "$icon_file")"
    cat >"$icon_file" <<'SVG'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
  <rect width="64" height="64" rx="14" fill="#20798c"/>
  <path d="M28.5 17h7v4c0 3 8 5 8 11v20a4 4 0 0 1-4 4h-15a4 4 0 0 1-4-4V32c0-6 8-8 8-11z" fill="#ceeeec"/>
  <rect x="27" y="10" width="10" height="7" rx="1.5" fill="#ff7a59"/>
  <rect x="20.5" y="36" width="23" height="9" fill="#ff7a59"/>
  <path d="M20.5 40.5c4-2.5 7.5-2.5 11.5 0s7.5 2.5 11.5 0" fill="none" stroke="#fff" stroke-width="1.6"/>
  <g fill="none" stroke="#fff" stroke-width="1.6">
    <circle cx="47" cy="16" r="3"/><circle cx="51" cy="9" r="2"/><circle cx="45" cy="8" r="1.4"/>
  </g>
</svg>
SVG
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
      gtk-update-icon-cache -q -t "$data_dir/icons/hicolor" >/dev/null 2>&1 || true
    fi
    desktop_entry "$menu_file" ""
    if command -v update-desktop-database >/dev/null 2>&1; then
      update-desktop-database "$data_dir/applications" >/dev/null 2>&1 || true
    fi
    say "Menu entry: $menu_file"

    # The top-bar icon needs libayatana-appindicator (Ubuntu desktops have it).
    if command -v ldconfig >/dev/null 2>&1 &&
      ! ldconfig -p 2>/dev/null | grep -Eq 'lib(ayatana-)?appindicator3\.so\.1'; then
      warn "the top-bar icon needs libayatana-appindicator3; on Debian or Ubuntu: sudo apt install libayatana-appindicator3-1"
    fi
  fi

  if [ "$autostart" -eq 1 ]; then
    if [ "$platform" = linux ]; then
      desktop_entry "$autostart_file" "X-GNOME-Autostart-enabled=true"
      say "cocaine will start at login ($autostart_file)"
      if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && ! pgrep -x cocaine >/dev/null 2>&1; then
        nohup "$exe" start --foreground >/dev/null 2>&1 &
        say "Started cocaine; look for the soda bottle in the top bar."
      fi
    else
      write_plist
      launch_agent_stop
      launchctl bootstrap "gui/$(id -u)" "$plist" 2>/dev/null ||
        warn "could not start the LaunchAgent now; it will start at your next login"
      say "cocaine will start at login ($plist); look for the soda bottle in the menu bar."
    fi
  elif [ "$platform" = macos ] && [ -f "$plist" ]; then
    # Upgrading with autostart already set up: point it at the new install
    # and restart it on the new binary.
    write_plist
    launch_agent_stop
    launchctl bootstrap "gui/$(id -u)" "$plist" 2>/dev/null || true
  fi

  case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) warn "$bin_dir is not on your PATH; add it, e.g. export PATH=\"$bin_dir:\$PATH\" in your shell's profile" ;;
  esac
}

cocaine_install "$@"
