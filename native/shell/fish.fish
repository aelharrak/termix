# TermiX Fish integration. This file is sourced after the user's Fish config.

# OSC 7: tell TermiX the current directory (percent-encoded file URI) so tab
# titles, the status bar, and new tabs or splits follow `cd`.
function __termix_report_directory --on-event fish_prompt
    printf '\e]7;file://%s%s\e\\' $hostname (string escape --style=url -- $PWD)
end

if functions --query fish_right_prompt
    functions --copy fish_right_prompt __termix_user_right_prompt
end

set -g __termix_runtime_base /tmp
if set --query XDG_RUNTIME_DIR; and test -n "$XDG_RUNTIME_DIR"
    set -g __termix_runtime_base "$XDG_RUNTIME_DIR"
else if set --query TMPDIR; and test -n "$TMPDIR"
    set -g __termix_runtime_base "$TMPDIR"
end
set -g __termix_runtime_dir "$__termix_runtime_base/termix-$fish_pid"
if not command mkdir -p -m 700 -- "$__termix_runtime_dir" 2>/dev/null; or not test -d "$__termix_runtime_dir"; or test -L "$__termix_runtime_dir"; or not test -O "$__termix_runtime_dir"; or not command chmod 700 -- "$__termix_runtime_dir" 2>/dev/null
    set -g __termix_runtime_dir ""
end
set -g __termix_context_cache ""
if test -n "$__termix_runtime_dir"
    set -g __termix_context_cache "$__termix_runtime_dir/fish-$fish_pid-context"
end
set -g __termix_context_worker ""
if set --query fish_history
    set -g __termix_default_history "$fish_history"
else
    set -g __termix_default_history fish
end
set -g __termix_active_history "$__termix_default_history"
set -g __termix_history_directory "$PWD"

function __termix_detect_context
    set -l git_text ""
    set -l git_color green
    set -l dev_text ""
    set -l branch ""
    set -l ahead 0
    set -l behind 0
    set -l modified 0
    set -l untracked 0
    set -l conflicts 0

    set -l project_root (command git -C "$PWD" rev-parse --show-toplevel 2>/dev/null)
    set -l project_id ""
    if test -n "$project_root"
        set -l project_hash (printf '%s' "$project_root" | command sha256sum)
        set -l hash_fields (string split -n ' ' -- "$project_hash")
        set project_id "$hash_fields[1]"
    end
    if test -n "$project_root"
        set -l status_lines (command git -C "$PWD" -c core.fsmonitor=false status --porcelain=v2 --branch --ahead-behind --untracked-files=normal 2>/dev/null)
        for line in $status_lines
            switch $line
                case '# branch.head *'
                    set branch (string replace '# branch.head ' '' -- "$line")
                    test "$branch" = '(detached)'; and set branch detached
                case '# branch.ab *'
                    for count in (string split ' ' -- "$line")
                        switch $count
                            case '+*'
                                set ahead (string sub --start 2 -- "$count")
                            case '-*'
                                set behind (string sub --start 2 -- "$count")
                        end
                    end
                case '? *'
                    set untracked (math "$untracked + 1")
                case '1 *' '2 *'
                    set fields (string split ' ' -- "$line")
                    if test "$fields[2]" != '..'
                        set modified (math "$modified + 1")
                    end
                case 'u *'
                    set modified (math "$modified + 1")
                    set conflicts (math "$conflicts + 1")
            end
        end

        if test -n "$branch"
            # Same markers as the Bash/Zsh prompts and the status bar.
            set git_text "$branch"
            if test "$modified" -eq 0; and test "$untracked" -eq 0; and test "$conflicts" -eq 0
                set git_text "$git_text ✔"
            end
            test "$conflicts" -gt 0; and set git_text "$git_text ✖ $conflicts"
            test "$modified" -gt 0; and set git_text "$git_text ✚ $modified"
            test "$untracked" -gt 0; and set git_text "$git_text …$untracked"
            test "$ahead" -gt 0; and set git_text "$git_text ⇡$ahead"
            test "$behind" -gt 0; and set git_text "$git_text ⇣$behind"
        end
        if test "$conflicts" -gt 0
            set git_color red
        else if test "$modified" -gt 0; or test "$untracked" -gt 0
            set git_color yellow
        end
    end

    if test -f package.json; or test -f pnpm-lock.yaml; or test -f yarn.lock; or test -f package-lock.json
        if command -q node
            set -l node_version (command node --version 2>/dev/null)
            if string match --quiet --regex '^v?[0-9][a-zA-Z0-9._+-]*$' -- "$node_version"
                set -l node_major (string replace --regex '^v' '' -- "$node_version")
                set dev_text "$dev_text [node:$node_major]"
            else
                set dev_text "$dev_text [node]"
            end
        end
    end
    if test -f Dockerfile; or test -f compose.yaml; or test -f compose.yml; or test -f docker-compose.yml; or test -f docker-compose.yaml
        command -q docker; and set dev_text "$dev_text [docker]"
    end
    if test -f main.tf; or test -f terraform.tf; or test -d .terraform
        command -q terraform; and set dev_text "$dev_text [terraform]"
    end
    if test -f pom.xml
        command -q mvn; and set dev_text "$dev_text [maven]"
    end
    if test -f pom.xml; or test -f build.gradle; or test -f build.gradle.kts; or test -f settings.gradle; or test -f settings.gradle.kts
        command -q java; and set dev_text "$dev_text [java]"
    end
    if test -f build.gradle; or test -f build.gradle.kts; or test -f settings.gradle; or test -f settings.gradle.kts
        if command -q gradle; or test -x ./gradlew
            set dev_text "$dev_text [gradle]"
        end
    end
    if test -f pyproject.toml; or test -f requirements.txt; or test -f setup.py; or test -d .venv
        command -q python3; and set dev_text "$dev_text [python]"
    end
    if test -d k8s; or test -d kubernetes; or test -f Chart.yaml; or test -f kustomization.yaml; or test -f deployment.yaml
        command -q kubectl; and set dev_text "$dev_text [k8s]"
    end
    if test -f go.mod
        command -q go; and set dev_text "$dev_text [go]"
    end
    if test -f Cargo.toml
        command -q cargo; and set dev_text "$dev_text [rust]"
    end

    printf '%s\n%s\n%s\n%s\n%s\n' "$PWD" "$git_text" "$git_color" "$dev_text" "$project_id"
end

function __termix_refresh_context
    test -n "$__termix_runtime_dir"; or return
    if test -n "$__termix_context_worker"; and command kill -0 "$__termix_context_worker" 2>/dev/null
        return
    end

    set -g __termix_context_worker ""
    set -l temporary "$__termix_context_cache.tmp"
    begin
        __termix_detect_context > "$temporary"; and command mv -f -- "$temporary" "$__termix_context_cache"
    end >/dev/null 2>&1 &
    set -g __termix_context_worker $last_pid
    disown $__termix_context_worker 2>/dev/null
end

# "3s", "2m05s", "1h02m".
function __termix_format_duration --argument-names milliseconds
    set -l seconds (math --scale=0 "$milliseconds / 1000")
    if test $seconds -lt 60
        printf '%ds' $seconds
    else if test $seconds -lt 3600
        printf '%dm%02ds' (math --scale=0 "$seconds / 60") (math "$seconds % 60")
    else
        printf '%dh%02dm' (math --scale=0 "$seconds / 3600") (math --scale=0 "$seconds % 3600 / 60")
    end
end

# TermiX reads the status for the tab marker and finished-command checks.
function __termix_write_status --on-event fish_postexec
    set -l last_status $status
    if set -q TERMIX_STATUS_FILE
        printf '%s %s\n' $last_status $CMD_DURATION >$TERMIX_STATUS_FILE 2>/dev/null
    end
end

# In Flatpak, the host helper (host-foreground.sh) reads this pane's
# foreground program from the host's /proc, so it needs the shell's pid.
if set -q TERMIX_PID_FILE
    echo %self >$TERMIX_PID_FILE 2>/dev/null
end

# Two-line prompt like Bash and Zsh (╭─ dir on branch via tools / ╰─❯), but
# only when fish_prompt is still Fish's own default: a prompt the user wrote
# (or a theme installed) is kept, and the markers stay on the right.
set -g __termix_two_line_prompt 0
set -l __termix_prompt_source (functions --details fish_prompt 2>/dev/null)
if test -z "$__termix_prompt_source"; or string match --quiet -- "$__fish_data_dir/*" "$__termix_prompt_source"
    set -g __termix_two_line_prompt 1
    function fish_prompt
        # Captured first: every later command overwrites $status.
        set -l last_status $status
        set -l cached
        if test -r "$__termix_context_cache"
            set cached (command cat "$__termix_context_cache" 2>/dev/null)
        end
        set_color brblack
        printf '╭─ '
        set_color --bold blue
        # Presentation mode (TermiX): only the folder name, no Git details.
        set -l presenting 0
        if set -q TERMIX_PRESENTATION_FILE; and test -e "$TERMIX_PRESENTATION_FILE"
            set presenting 1
            printf '%s' (path basename -- "$PWD")
        else
            printf '%s' (string replace -- "$HOME" '~' "$PWD")
        end
        set_color normal
        if test (count $cached) -ge 4; and test "$cached[1]" = "$PWD"
            if test -n "$cached[2]"; and test $presenting -eq 0
                set_color brblack
                printf ' on '
                set_color "$cached[3]"
                printf '%s' "$cached[2]"
                set_color normal
            end
            if test -n "$cached[4]"
                set_color brblack
                printf ' via'
                set_color normal
                printf '%s' "$cached[4]"
            end
        end
        if test $last_status -ne 0
            set_color red
            printf ' ✗ %s' $last_status
            set_color normal
        end
        if test "$CMD_DURATION" -ge 2000 2>/dev/null
            set_color brblack
            printf ' took %s' (__termix_format_duration $CMD_DURATION)
            set_color normal
        end
        printf '\n'
        set_color brblack
        printf '╰─'
        set_color --bold brmagenta
        printf '❯ '
        set_color normal
    end
end

function fish_right_prompt
    if functions --query __termix_user_right_prompt
        __termix_user_right_prompt
    end

    if test "$PWD" != "$__termix_history_directory"
        set -gx fish_history "$__termix_default_history"
        set -g __termix_active_history "$__termix_default_history"
        set -g __termix_history_directory "$PWD"
    end

    __termix_refresh_context
    if test -r "$__termix_context_cache"
        set -l cached (command cat "$__termix_context_cache" 2>/dev/null)
        if test "$cached[1]" = "$PWD"
            set -l git_text "$cached[2]"
            set -l git_color "$cached[3]"
            set -l dev_text "$cached[4]"
            set -l project_id "$cached[5]"
            set -l wanted_history "$__termix_default_history"
            if test -n "$project_id"
                set wanted_history "termix_$project_id"
            end
            if test "$wanted_history" != "$__termix_active_history"
                set -gx fish_history "$wanted_history"
                set -g __termix_active_history "$wanted_history"
            end
            # The two-line left prompt already shows these markers.
            if test "$__termix_two_line_prompt" != 1; and begin; test -n "$git_text"; or test -n "$dev_text"; end
                printf '  '
                if test -n "$git_text"
                    set_color "$git_color"
                    printf '%s' "$git_text"
                    set_color normal
                end
                printf '%s' "$dev_text"
            end
        end
    end
end
