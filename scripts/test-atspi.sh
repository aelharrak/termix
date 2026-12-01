#!/usr/bin/env bash
# Runs scripts/test-atspi.py: TermiX on a virtual X server (Xvfb) with its own
# session and accessibility buses, inspected through AT-SPI. GTK 4 exposes
# AT-SPI on X11 and Wayland only (not Broadway), hence Xvfb.
# Needs xvfb (xvfb-run), at-spi2-core, and python3-gi with the Atspi typelib.
set -Eeuo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"

if [[ -z "${TERMIX_ATSPI_INNER:-}" ]]; then
    command -v xvfb-run >/dev/null || { echo "skip: xvfb-run is required (package xvfb)." >&2; exit 2; }
    # A private X server and session bus, so nothing reaches the user's desktop.
    exec env TERMIX_ATSPI_INNER=1 xvfb-run --auto-servernum dbus-run-session -- "$0" "$@"
fi

binary="${TERMIX_BINARY:-$repo_root/native/target/debug/termix}"
launcher="$(command -v at-spi-bus-launcher || echo /usr/libexec/at-spi-bus-launcher)"
[[ -x "$launcher" ]] || { echo "at-spi-bus-launcher is required (package at-spi2-core)." >&2; exit 2; }
[[ -x "$binary" ]] || cargo build --manifest-path "$repo_root/native/Cargo.toml"

work="$(mktemp -d)"
runtime="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || :; done
    rm -rf -- "$work"
}
trap cleanup EXIT

"$launcher" --launch-immediately >/dev/null 2>&1 &
pids+=($!)
sleep 1
# In a private session, D-Bus activation of the registry goes through
# systemd and fails, so it is started directly.
registry="$(dirname "$launcher")/at-spi2-registryd"
if [[ -x "$registry" ]]; then
    "$registry" >/dev/null 2>&1 &
    pids+=($!)
fi
mkdir -p "$work/start"
GDK_BACKEND=x11 LANG=C.UTF-8 LANGUAGE= SHELL=/bin/bash \
    XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data" \
    TERMIX_APPLICATION_ID="dev.termix.terminal.Atspi" \
    "$binary" -w "$work/start" >"$work/termix.log" 2>&1 &
app=$!
pids+=("$app")
sleep 3
python3 "$repo_root/scripts/test-atspi.py" "$app" "$runtime"
