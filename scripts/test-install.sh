#!/bin/sh
# Runs install.sh against a fake local release built from a cocaine binary,
# in a throwaway HOME. Usage: scripts/test-install.sh path/to/cocaine
set -eu

bin=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
[ -x "$bin" ] || { echo "usage: $0 path/to/cocaine" >&2; exit 2; }
root=$(cd "$(dirname "$0")/.." && pwd)

case "$(uname -s)-$(uname -m)" in
Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
Linux-aarch64) target=aarch64-unknown-linux-gnu ;;
Darwin-arm64) target=aarch64-apple-darwin ;;
Darwin-x86_64) target=x86_64-apple-darwin ;;
esac

work=$(mktemp -d "${TMPDIR:-/tmp}/cocaine-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
rel="$work/release"
pkg="cocaine-v0.0.0-$target"
mkdir -p "$rel/$pkg"
cp "$bin" "$rel/$pkg/cocaine"
(cd "$rel" && tar czf "$pkg.tar.gz" "$pkg" && rm -r "$pkg")
# A decoy for another target, which must not be picked.
(cd "$rel" && echo x > "cocaine-v0.0.0-sparc-unknown-none.tar.gz")
if command -v sha256sum >/dev/null; then sum="sha256sum"; else sum="shasum -a 256"; fi
(cd "$rel" && $sum -- *.tar.gz > SHA256SUMS)

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok: $*"; }

run() {
  env -i PATH="/usr/bin:/bin:/usr/sbin:/sbin" HOME="$work/home" TMPDIR="$work" \
    XDG_DATA_HOME="$work/home/.local/share" XDG_CONFIG_HOME="$work/home/.config" \
    COCAINE_DOWNLOAD_BASE="file://$rel" sh "$root/install.sh" "$@"
}

mkdir -p "$work/home"
run >"$work/out" 2>&1 || { cat "$work/out"; fail "install"; }
"$work/home/.local/bin/cocaine" --version >/dev/null || fail "installed binary does not run"
ok "install"
if [ "$(uname -s)" = Linux ]; then
  [ -f "$work/home/.local/share/applications/cocaine.desktop" ] || fail "menu entry"
  [ -f "$work/home/.local/share/icons/hicolor/scalable/apps/cocaine.svg" ] || fail "icon"
  ok "menu entry and icon"
  run --autostart >/dev/null 2>&1 || fail "install --autostart"
  [ -f "$work/home/.config/autostart/cocaine.desktop" ] || fail "autostart entry"
  ok "autostart"
fi

run >/dev/null 2>&1 || fail "reinstall (upgrade)"
ok "reinstall"

run --uninstall >/dev/null 2>&1 || fail "uninstall"
[ ! -e "$work/home/.local/bin/cocaine" ] || fail "binary left after uninstall"
[ ! -e "$work/home/.local/share/applications/cocaine.desktop" ] || fail "menu entry left after uninstall"
[ ! -e "$work/home/.config/autostart/cocaine.desktop" ] || fail "autostart left after uninstall"
ok "uninstall"

# A tampered download must not be installed.
(cd "$rel" && echo tampered >> "$pkg.tar.gz")
if run >"$work/out" 2>&1; then fail "installed a tampered download"; fi
grep -q "checksum mismatch" "$work/out" || { cat "$work/out"; fail "no checksum error"; }
[ ! -e "$work/home/.local/bin/cocaine" ] || fail "tampered binary installed"
ok "checksum mismatch refused"

# Only https (or file, for tests) downloads.
if env -i PATH="/usr/bin:/bin" HOME="$work/home" COCAINE_DOWNLOAD_BASE="http://example.com" \
  sh "$root/install.sh" >/dev/null 2>&1; then fail "accepted http://"; fi
ok "http refused"

echo "all installer tests passed"
