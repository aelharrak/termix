#!/usr/bin/env bash
# Renders docs/screenshots/termix.png: TermiX on a private Broadway display,
# default settings, in this repository, after `git log`. Needs gtk4-broadwayd.
set -Eeuo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
output="${1:-$repo_root/docs/screenshots/termix.png}"
cargo build --release --manifest-path "$repo_root/native/Cargo.toml"
mkdir -p "$(dirname "$output")"

work="$(mktemp -d)"
gtk4-broadwayd :45 >/dev/null 2>&1 &
broadway_pid=$!
trap 'kill "$broadway_pid" 2>/dev/null; rm -rf "$work"' EXIT
sleep 1

GDK_BACKEND=broadway BROADWAY_DISPLAY=:45 LANG=C.UTF-8 SHELL=/bin/bash \
    XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data" \
    TERMIX_APPLICATION_ID="dev.termix.terminal.Screenshot" TERMIX_SCREENSHOT="$output" \
    "$repo_root/native/target/release/termix" -w "$repo_root" \
    -e "clear; git log --oneline --decorate -6"
echo "Saved $output"
