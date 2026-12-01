#!/usr/bin/env bash
# Memory leak check: opens and closes tabs and panes many times through the
# window actions (app.window-action over D-Bus), then compares TermiX's
# resident memory with a warmed-up baseline. Closed terminals must give
# their memory back; a steady climb means something keeps them alive.
#
# Runs TermiX on a private Broadway display under its own session bus.
# Usage: scripts/test-leaks.sh [rounds]   (default 40; each round opens and
# closes one tab and one split)
set -Eeuo pipefail

if [[ -z "${TERMIX_LEAKS_INNER:-}" ]]; then
    exec env TERMIX_LEAKS_INNER=1 dbus-run-session -- "$0" "$@"
fi

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
binary="${TERMIX_BINARY:-$repo_root/native/target/debug/termix}"
rounds="${1:-40}"
# Allowed growth after the rounds, over the warmed-up baseline.
limit_kib="${TERMIX_LEAK_LIMIT_KIB:-12288}"
command -v gtk4-broadwayd >/dev/null || { echo "gtk4-broadwayd is required (package libgtk-4-bin)." >&2; exit 2; }
[[ -x "$binary" ]] || cargo build --manifest-path "$repo_root/native/Cargo.toml"

work="$(mktemp -d)"
pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || :; done
    rm -rf -- "$work"
}
trap cleanup EXIT

gtk4-broadwayd :48 >/dev/null 2>&1 &
pids+=($!)
sleep 1
mkdir -p "$work/start"
GDK_BACKEND=broadway BROADWAY_DISPLAY=:48 LANG=C.UTF-8 SHELL=/bin/sh \
    XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data" \
    TERMIX_APPLICATION_ID="dev.termix.terminal.Leaks" \
    "$binary" -w "$work/start" >"$work/termix.log" 2>&1 &
app=$!
pids+=("$app")
sleep 3

action() {
    gdbus call --session --dest dev.termix.terminal.Leaks --object-path /dev/termix/terminal/Leaks \
        --method org.gtk.Actions.Activate window-action "[<'$1'>]" "{}" >/dev/null
}
rss() { awk '/^VmRSS:/ { print $2 }' "/proc/$app/status"; }
cycle() {
    for ((round = 0; round < $1; round += 1)); do
        action new-tab
        action split-right
        sleep 0.3
        action close-pane
        action close-tab
        sleep 0.2
    done
    sleep 2
}

# Warm-up: first uses allocate caches (fonts, CSS, glyphs) that stay.
cycle 5
baseline="$(rss)"
cycle "$rounds"
after="$(rss)"
growth=$((after - baseline))
printf 'Resident memory: %s KiB after warm-up, %s KiB after %s rounds (%+d KiB)\n' \
    "$baseline" "$after" "$rounds" "$growth"
if ! kill -0 "$app" 2>/dev/null; then
    echo "FAIL  TermiX exited during the rounds"
    cat "$work/termix.log"
    exit 1
fi
if ((growth > limit_kib)); then
    echo "FAIL  memory grew by more than $limit_kib KiB: closed terminals are probably kept alive"
    exit 1
fi
echo "ok    no leak beyond $limit_kib KiB"
