#!/usr/bin/env bash
# Checks the TermiX shell integrations without starting the app:
# syntax, OSC 7 directory encoding, and project tool detection.
# Shells that are not installed are skipped.
set -euo pipefail

cd "$(dirname "$0")/.."
shell_dir="$PWD/native/shell"
failures=0
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# Interactive test shells run under `setsid -w`: in a session of their own,
# without the terminal, so their job control cannot take the terminal from
# this script (which then stops in the background).
pass() { printf 'ok    %s\n' "$1"; }
fail() { printf 'FAIL  %s\n' "$1"; failures=$((failures + 1)); }
expect() { # name expected actual
    if [[ "$2" == "$3" ]]; then pass "$1"; else fail "$1: expected [$2], got [$3]"; fi
}

# Syntax.
bash -n "$shell_dir/bashrc" && pass "bash syntax" || fail "bash syntax"
if command -v zsh >/dev/null; then
    zsh -n "$shell_dir/zsh/.zshrc" && pass "zsh syntax" || fail "zsh syntax"
fi
if command -v fish >/dev/null; then
    fish --no-execute "$shell_dir/fish.fish" && pass "fish syntax" || fail "fish syntax"
fi

# Helpers are extracted from the integration files, so the user's own
# startup files are never loaded.
bash_helpers="$(sed -n '/^_termix_scan_dirs=()/,/^_termix_refresh_git()/p' "$shell_dir/bashrc" | sed '$d')
$(sed -n '/^_termix_report_directory() {/,/^}/p' "$shell_dir/bashrc")"
zsh_helpers="$(sed -n '/^typeset -ga _termix_scan_dirs/,/^_termix_refresh_git()/p' "$shell_dir/zsh/.zshrc" | sed '$d')
$(sed -n '/^_termix_report_directory() {/,/^}/p' "$shell_dir/zsh/.zshrc")"

# OSC 7: spaces and non-ASCII bytes are percent-encoded.
odd_dir="$work/dir with space é"
mkdir -p "$odd_dir"
encoded_dir="$(printf '%s' "$work" | sed 's/ /%20/g')/dir%20with%20space%20%C3%A9"
expected_osc7=$'\e]7;file://HOST'"$encoded_dir"$'\e\\'
actual="$(cd "$odd_dir" && HOSTNAME=HOST bash -c "$bash_helpers"$'\n_termix_report_directory')"
expect "bash OSC 7 encoding" "$expected_osc7" "$actual"
if command -v zsh >/dev/null; then
    actual="$(cd "$odd_dir" && HOST=HOST zsh -f -c "$zsh_helpers"$'\n_termix_report_directory')"
    expect "zsh OSC 7 encoding" "$expected_osc7" "$actual"
fi
if command -v fish >/dev/null; then
    # $hostname is read-only in fish, so the expectation uses the real one.
    fish_host="$(fish --no-config -c 'printf %s $hostname')"
    fish_helpers="$(sed -n '/^function __termix_report_directory/,/^end/p' "$shell_dir/fish.fish")"
    actual="$(cd "$odd_dir" && fish --no-config -c "$fish_helpers"$'\n__termix_report_directory')"
    expect "fish OSC 7 encoding" "${expected_osc7/HOST/$fish_host}" "$actual"
fi

# Tool detection: a manifest one level below the Git root is found from the root.
repo="$work/repo"
mkdir -p "$repo/native" "$repo/plain"
git -C "$repo" init --quiet
: >"$repo/native/Cargo.toml"
if command -v cargo >/dev/null; then
    actual="$(cd "$repo" && bash -c "$bash_helpers"$'\n_termix_detect_dev_context')"
    [[ "$actual" == *"[rust"* ]] && pass "bash detects native/Cargo.toml" || fail "bash detection: got [$actual]"
    if command -v zsh >/dev/null; then
        actual="$(cd "$repo" && zsh -f -c "$zsh_helpers"$'\n_termix_detect_dev_context')"
        [[ "$actual" == *"[rust"* ]] && pass "zsh detects native/Cargo.toml" || fail "zsh detection: got [$actual]"
    fi
fi
actual="$(cd "$work" && bash -c "$bash_helpers"$'\n_termix_detect_dev_context')"
expect "bash detects nothing outside a project" "" "$actual"

# Tab completion: the integration loads bash-completion, so `git <Tab>` works
# even when ~/.bashrc does not. HOME points at an empty directory.
if [[ -r /usr/share/bash-completion/bash_completion && -r /usr/share/bash-completion/completions/git ]]; then
    actual="$(HOME="$work" setsid -w bash --rcfile "$shell_dir/bashrc" -i -c \
        '_comp_load git 2>/dev/null || _completion_loader git; complete -p git' 2>/dev/null)"
    [[ "$actual" == *"__git"* ]] && pass "bash loads git completion" || fail "bash git completion: got [$actual]"
fi

# Command status: after each command the prompt writes "<status> <ms>" to
# TERMIX_STATUS_FILE (the tab marker reads it). HOME is empty, so the user's
# startup files are not loaded.
status_file="$work/status"
printf 'sleep 0.3\n' | HOME="$work" TERMIX_STATUS_FILE="$status_file" \
    setsid -w bash --rcfile "$shell_dir/bashrc" -i >/dev/null 2>&1 || :
read -r status_code status_ms <"$status_file" 2>/dev/null || status_code="missing"
expect "bash writes the exit status" "0" "$status_code"
((${status_ms:-0} >= 250)) && pass "bash measures the duration" || fail "bash duration: got [${status_ms:-}]"
printf 'false\n' | HOME="$work" TERMIX_STATUS_FILE="$status_file" \
    setsid -w bash --rcfile "$shell_dir/bashrc" -i >/dev/null 2>&1 || :
read -r status_code _ <"$status_file" 2>/dev/null || status_code="missing"
expect "bash reports a failed command" "1" "$status_code"
if command -v zsh >/dev/null; then
    printf 'false\n' | HOME="$work" ZDOTDIR="$shell_dir/zsh" TERMIX_ORIGINAL_ZDOTDIR="$work" \
        TERMIX_ZSH_DOTDIR="$shell_dir/zsh" TERMIX_STATUS_FILE="$status_file" \
        setsid -w zsh -i >/dev/null 2>&1 || :
    read -r status_code _ <"$status_file" 2>/dev/null || status_code="missing"
    expect "zsh reports a failed command" "1" "$status_code"
fi

# Presentation mode: with the flag file present, the prompt shows only the folder.
presentation_flag="$work/presentation"
: >"$presentation_flag"
actual="$(printf 'printf "%%s" "$PS1"\n' | HOME="$work" TERMIX_PRESENTATION_FILE="$presentation_flag" \
    setsid -w bash --rcfile "$shell_dir/bashrc" -i 2>/dev/null)"
[[ "$actual" == *'\W'* && "$actual" != *'\w'* ]] && pass "bash presentation prompt shows the folder only" \
    || fail "bash presentation prompt: got [$actual]"

if ((failures > 0)); then
    printf '%d check(s) failed\n' "$failures"
    exit 1
fi
echo "All shell checks passed."
