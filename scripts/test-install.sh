#!/bin/sh
# Runs install.sh against a fake local release built from a cocaine binary,
# in a throwaway HOME. Usage: scripts/test-install.sh path/to/cocaine
#
# On Linux it also runs the macOS install (cocaine.app, the link to it,
# uninstall) with a fake `uname` that says Darwin; on macOS it runs it for real.
set -eu

bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
[ -x "$bin" ] || { echo "usage: $0 path/to/cocaine" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)

work=$(mktemp -d "${TMPDIR:-/tmp}/cocaine-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
if command -v sha256sum >/dev/null; then sum="sha256sum"; else sum="shasum -a 256"; fi

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

# make_release DIR TARGET WITH_APP: a release with one build plus a decoy.
make_release() {
  m_rel=$1
  pkg="cocaine-v0.0.0-$2"
  mkdir -p "$m_rel/$pkg"
  cp "$bin" "$m_rel/$pkg/cocaine"
  if [ "$3" = 1 ]; then "$root/scripts/macos-app.sh" "$bin" v0.0.0 "$m_rel/$pkg" >/dev/null; fi
  (cd "$m_rel" && tar czf "$pkg.tar.gz" "$pkg" && rm -r "$pkg")
  (cd "$m_rel" && echo x >"cocaine-v0.0.0-sparc-unknown-none.tar.gz")
  (cd "$m_rel" && $sum -- *.tar.gz >SHA256SUMS)
}

# run REL HOME PATH_PREFIX [ARGS...]: install.sh in a clean environment.
run() {
  r_rel=$1 r_home=$2 r_prefix=$3
  shift 3
  env -i PATH="$r_prefix/usr/bin:/bin:/usr/sbin:/sbin" HOME="$r_home" TMPDIR="$work" \
    XDG_DATA_HOME="$r_home/.local/share" XDG_CONFIG_HOME="$r_home/.config" \
    COCAINE_APP_DIR="$r_home/Applications" \
    COCAINE_DOWNLOAD_BASE="file://$r_rel" sh "$root/install.sh" "$@"
}

native_target() {
  case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) echo x86_64-unknown-linux-gnu ;;
  Linux-aarch64) echo aarch64-unknown-linux-gnu ;;
  Darwin-arm64) echo aarch64-apple-darwin ;;
  Darwin-x86_64) echo x86_64-apple-darwin ;;
  esac
}

# --- Linux ---------------------------------------------------------------
test_linux() {
  rel="$work/rel-linux" home="$work/home-linux"
  make_release "$rel" "$(native_target)" 0
  mkdir -p "$home"
  run "$rel" "$home" "" >"$work/out" 2>&1 || { cat "$work/out"; fail "install"; }
  "$home/.local/bin/cocaine" --version >/dev/null || fail "installed binary does not run"
  ok "linux: install"
  [ -f "$home/.local/share/applications/cocaine.desktop" ] || fail "menu entry"
  [ -f "$home/.local/share/icons/hicolor/scalable/apps/cocaine.svg" ] || fail "icon"
  grep -q '^Exec=".*/cocaine" start --foreground$' "$home/.local/share/applications/cocaine.desktop" || fail "menu entry does not start the menu bar app"
  ok "linux: menu entry and icon"
  run "$rel" "$home" "" --autostart >/dev/null 2>&1 || fail "install --autostart"
  [ -f "$home/.config/autostart/cocaine.desktop" ] || fail "autostart entry"
  ok "linux: autostart"
  run "$rel" "$home" "" >/dev/null 2>&1 || fail "reinstall (upgrade)"
  ok "linux: reinstall"
  run "$rel" "$home" "" --uninstall >/dev/null 2>&1 || fail "uninstall"
  [ ! -e "$home/.local/bin/cocaine" ] || fail "binary left after uninstall"
  [ ! -e "$home/.local/share/applications/cocaine.desktop" ] || fail "menu entry left after uninstall"
  [ ! -e "$home/.config/autostart/cocaine.desktop" ] || fail "autostart left after uninstall"
  ok "linux: uninstall"
}

# --- macOS (for real, or with a fake uname on Linux) ------------------------
test_macos() {
  rel="$work/rel-mac" home="$work/home-mac" prefix=""
  if [ "$(uname -s)" = Darwin ]; then
    target=$(native_target)
  else
    target=aarch64-apple-darwin
    prefix="$work/fake"
    mkdir -p "$prefix/usr/bin"
    cat >"$prefix/usr/bin/uname" <<'EOF'
#!/bin/sh
case "$1" in -s) echo Darwin ;; -m) echo arm64 ;; *) echo Darwin ;; esac
EOF
    chmod 755 "$prefix/usr/bin/uname"
    for t in /usr/bin/*; do [ -e "$prefix/usr/bin/$(basename "$t")" ] || ln -s "$t" "$prefix/usr/bin/"; done
  fi
  make_release "$rel" "$target" 1
  mkdir -p "$home"
  app="$home/Applications/cocaine.app"

  # Upgrading from a release that installed a plain binary (v0.1.0).
  mkdir -p "$home/.local/bin"
  cp "$bin" "$home/.local/bin/cocaine"

  run "$rel" "$home" "$prefix" >"$work/out" 2>&1 || { cat "$work/out"; fail "macOS install"; }
  [ -x "$app/Contents/MacOS/cocaine" ] || fail "no cocaine.app"
  grep -q "<string>com.nexburst.cocaine</string>" "$app/Contents/Info.plist" || fail "Info.plist"
  [ -f "$app/Contents/Resources/cocaine.icns" ] || fail "app icon"
  [ -L "$home/.local/bin/cocaine" ] || fail "command is not a link into the app"
  [ "$(readlink "$home/.local/bin/cocaine")" = "$app/Contents/MacOS/cocaine" ] || fail "link target"
  "$home/.local/bin/cocaine" --version >/dev/null || fail "linked command does not run"
  grep -q "Cmd-Space" "$work/out" || fail "no Spotlight hint"
  ok "macOS: cocaine.app installed, command linked"

  run "$rel" "$home" "$prefix" >/dev/null 2>&1 || fail "macOS reinstall"
  [ -x "$app/Contents/MacOS/cocaine" ] || fail "app gone after reinstall"
  [ ! -e "$home/Applications/.cocaine.app.new" ] || fail "staging copy left behind"
  ok "macOS: reinstall"

  # Someone else's app of the same name is never replaced or deleted.
  other="$work/home-other"
  mkdir -p "$other/Applications/cocaine.app/Contents"
  echo "<string>com.example.other</string>" >"$other/Applications/cocaine.app/Contents/Info.plist"
  if run "$rel" "$other" "$prefix" >"$work/out" 2>&1; then fail "replaced another app"; fi
  grep -q "is not cocaine's" "$work/out" || { cat "$work/out"; fail "no message about the other app"; }
  run "$rel" "$other" "$prefix" --uninstall >/dev/null 2>&1 || fail "uninstall next to another app"
  [ -d "$other/Applications/cocaine.app" ] || fail "uninstall deleted another app"
  ok "macOS: leaves another cocaine.app alone"

  run "$rel" "$home" "$prefix" --uninstall >"$work/out" 2>&1 || { cat "$work/out"; fail "macOS uninstall"; }
  [ ! -e "$app" ] || fail "app left after uninstall"
  [ ! -e "$home/.local/bin/cocaine" ] && [ ! -L "$home/.local/bin/cocaine" ] || fail "link left after uninstall"
  ok "macOS: uninstall"
}

# --- download safety ---------------------------------------------------------
test_safety() {
  rel="$work/rel-safe" home="$work/home-safe"
  make_release "$rel" "$(native_target)" "$([ "$(uname -s)" = Darwin ] && echo 1 || echo 0)"
  mkdir -p "$home"
  (cd "$rel" && echo tampered >>"cocaine-v0.0.0-$(native_target).tar.gz")
  if run "$rel" "$home" "" >"$work/out" 2>&1; then fail "installed a tampered download"; fi
  grep -q "checksum mismatch" "$work/out" || { cat "$work/out"; fail "no checksum error"; }
  [ ! -e "$home/.local/bin/cocaine" ] || fail "tampered binary installed"
  ok "checksum mismatch refused"

  if env -i PATH="/usr/bin:/bin" HOME="$home" COCAINE_DOWNLOAD_BASE="http://example.com" \
    sh "$root/install.sh" >/dev/null 2>&1; then fail "accepted http://"; fi
  ok "http refused"
}

[ "$(uname -s)" = Linux ] && test_linux
test_macos
test_safety
echo "all installer tests passed"
