#!/bin/sh
# TermiX host helper, run by the Flatpak sandbox (see src/sandbox.rs):
# a terminal in a sandbox cannot read the host's /proc, where the foreground
# program of each pane is visible. This reads it and publishes one file per
# pane next to the pid file the shell wrote:
#
#   pid-<app>-<pane>         the host shell's pid (written by the shell)
#   foreground-<app>-<pane>  the foreground program's name, empty when the
#                            shell itself is at the prompt
#
# Usage: host-foreground.sh DIRECTORY. Exits when no pane remains.

set -u

directory=${1:-}
[ -n "$directory" ] && [ -d "$directory" ] || exit 1
cd "$directory" || exit 1

while true; do
    live=0
    for pid_file in pid-*; do
        [ -f "$pid_file" ] || continue
        foreground_file="foreground-${pid_file#pid-}"
        read -r host_pid <"$pid_file" 2>/dev/null || host_pid=
        case $host_pid in
            '' | *[!0-9]*) rm -f "$pid_file" "$foreground_file"; continue ;;
        esac
        if [ ! -d "/proc/$host_pid" ]; then
            rm -f "$pid_file" "$foreground_file"
            continue
        fi
        live=1
        name=
        stat=$(cat "/proc/$host_pid/stat" 2>/dev/null) || { : >"$foreground_file"; continue; }
        # Field 8 of stat is the foreground process group; the command name
        # (field 2) may contain ')' or spaces, so strip through the last one.
        tpgid=$(printf '%s\n' "$stat" | sed 's/.*) //' | awk '{print $6}')
        case $tpgid in
            '' | *[!0-9]*) : >"$foreground_file"; continue ;;
        esac
        if [ "$tpgid" != "$host_pid" ]; then
            name=$(tr '\0' '\n' <"/proc/$tpgid/cmdline" 2>/dev/null | head -n 1)
            name=${name##*/}
            if [ -z "$name" ]; then
                name=$(cat "/proc/$tpgid/comm" 2>/dev/null)
            fi
        fi
        printf '%s\n' "$name" >"$foreground_file.tmp" && mv "$foreground_file.tmp" "$foreground_file"
    done
    # Every pane closed: the helper is no longer needed.
    [ "$live" -eq 1 ] || break
    sleep 1
done
