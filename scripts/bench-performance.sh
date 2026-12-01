#!/usr/bin/env bash
# Measures TermiX: window-map time, resident memory after 1 s idle, and
# output throughput (cat of a 20 MB file through VTE). Runs in its own
# instance (TERMIX_APPLICATION_ID), so open TermiX windows are not involved.
# Needs a graphical session: X11, Wayland, or Broadway (GDK_BACKEND=broadway).
set -Eeuo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
binary="$repo_root/native/target/release/termix"

if [[ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}${BROADWAY_DISPLAY:-}" ]]; then
    printf '%s\n' "Run this benchmark from a graphical session (X11, Wayland, or Broadway)." >&2
    exit 2
fi

cargo build --release --manifest-path "$repo_root/native/Cargo.toml"

work="$(mktemp -d)"
app_pid=""
cleanup() {
    if [[ -n "$app_pid" ]] && kill -0 "$app_pid" 2>/dev/null; then
        kill -TERM "$app_pid" 2>/dev/null || :
        wait "$app_pid" 2>/dev/null || :
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT

# Throwaway config, state, and data: the user's session and settings stay untouched.
export TERMIX_APPLICATION_ID="dev.termix.terminal.Benchmark"
export XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state" XDG_DATA_HOME="$work/data"

log_file="$work/startup.log"
TERMIX_STARTUP_METRICS=1 "$binary" >/dev/null 2>"$log_file" &
app_pid=$!

startup_ms=""
for ((attempt = 0; attempt < 200; attempt += 1)); do
    startup_ms="$(sed -n 's/^TERMIX_WINDOW_MAP_MS=//p' "$log_file" | head -n 1 || :)"
    [[ -n "$startup_ms" ]] && break
    if ! kill -0 "$app_pid" 2>/dev/null; then
        cat "$log_file" >&2
        printf '%s\n' "TermiX exited before its window was mapped." >&2
        exit 1
    fi
    sleep 0.05
done
if [[ -z "$startup_ms" ]]; then
    cat "$log_file" >&2
    printf '%s\n' "No window-map timing arrived within 10 seconds." >&2
    exit 1
fi

sleep 1
rss_kib="$(awk '/^VmRSS:/ { print $2; exit }' "/proc/$app_pid/status")"

# Nine more tabs through D-Bus (app.window-action), then memory again.
rss_ten_kib=""
if command -v gdbus >/dev/null && [[ -n "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    for ((tab = 0; tab < 9; tab += 1)); do
        gdbus call --session --dest "$TERMIX_APPLICATION_ID" \
            --object-path /dev/termix/terminal/Benchmark \
            --method org.gtk.Actions.Activate window-action "[<'new-tab'>]" "{}" >/dev/null 2>&1 || break
    done
    sleep 2
    rss_ten_kib="$(awk '/^VmRSS:/ { print $2; exit }' "/proc/$app_pid/status")"
fi
kill -TERM "$app_pid" 2>/dev/null || :
wait "$app_pid" 2>/dev/null || :
app_pid=""

# Throughput: the shell times cat of 20 MB of text into the terminal, then exits.
sample="$work/sample.txt"
for ((line = 0; line < 200000; line += 1)); do
    printf '%06d The quick brown fox jumps over the lazy dog, 0123456789 abcdefghij\n' "$line"
done >"$sample"
result="$work/throughput"
SHELL=/bin/bash "$binary" -e "s=\$EPOCHREALTIME; cat '$sample'; e=\$EPOCHREALTIME; echo \"\$s \$e\" > '$result'; exit" \
    >/dev/null 2>&1 &
app_pid=$!
for ((attempt = 0; attempt < 600; attempt += 1)); do
    [[ -s "$result" ]] && break
    sleep 0.1
done
wait "$app_pid" 2>/dev/null || :
app_pid=""
throughput=""
if [[ -s "$result" ]]; then
    bytes="$(stat -c %s "$sample")"
    throughput="$(awk -v bytes="$bytes" '{ gsub(",", ".", $1); gsub(",", ".", $2); printf "%.1f", bytes / 1048576 / ($2 - $1) }' "$result")"
fi

printf 'Window mapped: %s ms (goal < 50 ms)\n' "$startup_ms"
sed -n 's/^TERMIX_PHASE_MS /  phase /p' "$log_file" | sed 's/=/: /; s/$/ ms/'
printf 'Resident memory after 1 s idle: %s KiB (goal < 102400 KiB)\n' "$rss_kib"
if [[ -n "$rss_ten_kib" ]]; then
    printf 'Resident memory with 10 tabs: %s KiB\n' "$rss_ten_kib"
else
    printf '%s\n' "Resident memory with 10 tabs: not measured (needs gdbus and a session bus)"
fi
printf 'Output throughput: %s MiB/s\n' "${throughput:-not measured}"

# TERMIX_BENCH_ENFORCE=1 (CI): fail on regressions with generous limits that
# hold on slow shared machines; startup time is reported only, too noisy there.
if [[ -n "${TERMIX_BENCH_ENFORCE:-}" ]]; then
    failed=0
    ((rss_kib < 102400)) || { echo "LIMIT memory with 1 tab: $rss_kib KiB >= 102400"; failed=1; }
    if [[ -n "$rss_ten_kib" ]]; then
        ((rss_ten_kib < 153600)) || { echo "LIMIT memory with 10 tabs: $rss_ten_kib KiB >= 153600"; failed=1; }
    fi
    if [[ -n "$throughput" ]]; then
        awk -v value="$throughput" 'BEGIN { exit !(value >= 5) }' \
            || { echo "LIMIT throughput: $throughput MiB/s < 5"; failed=1; }
    fi
    ((failed == 0)) && echo "Within the regression limits." || exit 1
    exit 0
fi

startup_ok=0
memory_ok=0
awk -v value="$startup_ms" 'BEGIN { exit !(value < 50) }' && startup_ok=1
((rss_kib < 102400)) && memory_ok=1
if ((startup_ok && memory_ok)); then
    printf '%s\n' "Startup and memory targets met in this run."
else
    printf '%s\n' "One or both targets missed in this run."
    exit 1
fi
