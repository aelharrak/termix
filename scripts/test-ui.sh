#!/usr/bin/env bash
# Starts TermiX on a private Broadway display and checks, through the shell
# it opens: the app starts, -w and -e work, the Bash integration is loaded,
# TERMIX_STATUS_FILE is set, and the window and app close when the shell exits.
# Uses its own application ID and XDG directories: open TermiX windows and the
# user's settings are not touched.
set -Eeuo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
binary="${TERMIX_BINARY:-$repo_root/native/target/debug/termix}"
display="${TERMIX_TEST_DISPLAY:-:42}"
broadwayd="$(command -v gtk4-broadwayd || :)"
if [[ -z "$broadwayd" ]]; then
    echo "gtk4-broadwayd is required (package libgtk-4-bin)." >&2
    exit 2
fi
[[ -x "$binary" ]] || cargo build --manifest-path "$repo_root/native/Cargo.toml"

work="$(mktemp -d)"
broadway_pid=""
cleanup() {
    [[ -n "$broadway_pid" ]] && kill "$broadway_pid" 2>/dev/null || :
    rm -rf -- "$work"
}
trap cleanup EXIT

"$broadwayd" "$display" >"$work/broadway.log" 2>&1 &
broadway_pid=$!
sleep 1

failures=0
pass() { printf 'ok    %s\n' "$1"; }
fail() { printf 'FAIL  %s\n' "$1"; failures=$((failures + 1)); }

mkdir -p "$work/start dir" "$work/home"
report="$work/report"
started=$SECONDS
set +e
env -i PATH="$PATH" HOME="$work/home" LANG=C.UTF-8 SHELL=/bin/bash \
    GDK_BACKEND=broadway BROADWAY_DISPLAY="$display" \
    XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
    XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data" \
    TERMIX_APPLICATION_ID="dev.termix.terminal.UiTest" \
    timeout 30 "$binary" -w "$work/start dir" \
    -e "{ pwd; declare -F _termix_prompt; [ -n \"\$TERMIX_STATUS_FILE\" ] && echo status-file; } > '$report'; exit" \
    >"$work/termix.log" 2>&1
code=$?
set -e

[[ $code -eq 0 ]] && pass "app exits cleanly after the shell exits" || fail "app exit code $code (124 = still running after 30 s)"
((SECONDS - started < 30)) && pass "window closes with its last shell" || fail "window did not close"
mapfile -t lines <"$report" 2>/dev/null || lines=()
[[ "${lines[0]:-}" == "$work/start dir" ]] && pass "-w starts in the directory" || fail "-w: got [${lines[0]:-}]"
[[ "${lines[1]:-}" == "_termix_prompt" ]] && pass "Bash integration is loaded" || fail "integration: got [${lines[1]:-}]"
[[ "${lines[2]:-}" == "status-file" ]] && pass "TERMIX_STATUS_FILE is set" || fail "status file variable missing"
[[ -d "$work/config/termix" ]] && pass "default config.ini written to XDG_CONFIG_HOME" || fail "no config directory"

# Accessibility: every icon-only button of the window has a description.
set +e
env -i PATH="$PATH" HOME="$work/home" LANG=C.UTF-8 SHELL=/bin/bash \
    GDK_BACKEND=broadway BROADWAY_DISPLAY="$display" \
    XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
    XDG_CONFIG_HOME="$work/config4" XDG_STATE_HOME="$work/state4" XDG_DATA_HOME="$work/data4" \
    TERMIX_APPLICATION_ID="dev.termix.terminal.UiA11y" TERMIX_CHECK_A11Y=1 \
    timeout 20 "$binary" -w "$work/start dir" >"$work/a11y.log" 2>&1
code=$?
set -e
if [[ $code -eq 0 ]]; then
    pass "every icon button has a description"
else
    fail "accessibility check (exit $code): $(grep TERMIX_A11Y_MISSING "$work/a11y.log" | tr '\n' ' ')"
fi

# Layout: a session saved with extreme dividers restores with usable panes,
# and the search panel opened from the narrowest pane stays in the window,
# both with equal panes (the default) and with keep_pane_sizes.
for keep in false true; do
    mkdir -p "$work/state5-$keep/termix" "$work/config5-$keep/termix"
    printf 'termix-session 1\ncurrent 0\ntab\nsplit horizontal 5000\npane %s\nsplit vertical 1\npane %s\npane %s\n' \
        "$work/start dir" "$work/start dir" "$work/start dir" >"$work/state5-$keep/termix/session"
    printf '[terminal]\nkeep_pane_sizes = %s\n' "$keep" >"$work/config5-$keep/termix/config.ini"
    set +e
    env -i PATH="$PATH" HOME="$work/home" LANG=C.UTF-8 SHELL=/bin/bash \
        GDK_BACKEND=broadway BROADWAY_DISPLAY="$display" \
        XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}" \
        XDG_CONFIG_HOME="$work/config5-$keep" XDG_STATE_HOME="$work/state5-$keep" XDG_DATA_HOME="$work/data5" \
        TERMIX_APPLICATION_ID="dev.termix.terminal.UiLayout" TERMIX_CHECK_LAYOUT=1 \
        timeout 20 "$binary" >"$work/layout-$keep.log" 2>&1
    code=$?
    set -e
    if [[ $code -eq 0 ]]; then
        pass "restored panes keep their minimum size and search stays visible (keep_pane_sizes = $keep)"
    else
        fail "layout check, keep_pane_sizes = $keep (exit $code): $(grep TERMIX_LAYOUT "$work/layout-$keep.log" | tr '\n' ' ')"
    fi
done

# Crash reports: a forced panic writes crash.log and a marker; the next start
# shows the banner and clears the marker.
crash_env=(env -i PATH="$PATH" HOME="$work/home" LANG=C.UTF-8 SHELL=/bin/bash
    GDK_BACKEND=broadway BROADWAY_DISPLAY="$display"
    XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
    XDG_CONFIG_HOME="$work/config3" XDG_STATE_HOME="$work/state3" XDG_DATA_HOME="$work/data3"
    TERMIX_APPLICATION_ID="dev.termix.terminal.UiCrash")
"${crash_env[@]}" TERMIX_TEST_CRASH=1 timeout 20 "$binary" -w "$work/start dir" >"$work/crash.out" 2>&1 || :
grep -q "test crash requested" "$work/state3/termix/crash.log" 2>/dev/null \
    && pass "a crash writes crash.log" || fail "no crash report"
[[ -e "$work/state3/termix/crashed" ]] && pass "a crash leaves a marker" || fail "no crash marker"
"${crash_env[@]}" timeout 20 "$binary" -w "$work/start dir" -e "exit" >/dev/null 2>&1 || :
[[ ! -e "$work/state3/termix/crashed" ]] && pass "the next start reports the crash once" || fail "crash marker kept"

# Window actions, the same ones the keyboard shortcuts run, called over D-Bus
# (app.window-action, which runs them in the last used window). Each terminal has a status
# file named after the TermiX process, so counting them counts the panes.
if command -v gdbus >/dev/null && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    runtime="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
    env -i PATH="$PATH" HOME="$work/home" LANG=C.UTF-8 SHELL=/bin/bash \
        GDK_BACKEND=broadway BROADWAY_DISPLAY="$display" XDG_RUNTIME_DIR="$runtime" \
        DBUS_SESSION_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" \
        XDG_CONFIG_HOME="$work/config2" XDG_STATE_HOME="$work/state2" XDG_DATA_HOME="$work/data2" \
        TERMIX_APPLICATION_ID="dev.termix.terminal.UiActions" \
        "$binary" -w "$work/start dir" >"$work/actions.log" 2>&1 &
    # (Not the repository: its rust-toolchain.toml would make the prompt's
    # rustc check download a toolchain into the empty test HOME.)
    app_pid=$!
    sleep 3
    action() {
        gdbus call --session --dest dev.termix.terminal.UiActions \
            --object-path /dev/termix/terminal/UiActions \
            --method org.gtk.Actions.Activate window-action "[<'$1'>]" "{}" >/dev/null
        sleep 1
    }
    panes() { find "$runtime/termix" -maxdepth 1 -name "status-$app_pid-*" 2>/dev/null | wc -l; }
    [[ "$(panes)" -eq 1 ]] && pass "one pane at start" || fail "panes at start: $(panes)"
    action split-right
    action new-tab
    action split-down
    [[ "$(panes)" -eq 4 ]] && pass "split-right, new-tab, split-down give 4 panes" || fail "panes after splits: $(panes)"
    action close-pane
    [[ "$(panes)" -eq 3 ]] && pass "close-pane removes one pane" || fail "panes after close-pane: $(panes)"
    action reopen-pane
    [[ "$(panes)" -eq 4 ]] && pass "reopen-pane brings it back" || fail "panes after reopen-pane: $(panes)"
    action close-pane
    action close-tab
    [[ "$(panes)" -eq 2 ]] && pass "close-tab closes the tab's last pane" || fail "panes after close-tab: $(panes)"
    action equalize-panes
    action swap-panes
    action lock-pane
    action lock-pane
    action shortcuts-help
    kill -0 "$app_pid" 2>/dev/null && pass "equalize, swap, lock, and the shortcuts window keep the app running" || fail "app exited"
    kill "$app_pid" 2>/dev/null || :
else
    echo "skip  window actions (needs gdbus and a session bus; run under dbus-run-session)"
fi

if ((failures > 0)); then
    printf '%d check(s) failed. TermiX log:\n' "$failures"
    cat "$work/termix.log"
    exit 1
fi
echo "All UI checks passed."
