# TermiX Zsh integration. The user's .zshrc is loaded first.
if [[ -n "$_termix_user_zdotdir" && "$_termix_user_zdotdir" != "$_termix_shell_zdotdir" && -r "$_termix_user_zdotdir/.zshrc" ]]; then
    source "$_termix_user_zdotdir/.zshrc"
fi
ZDOTDIR="$_termix_shell_zdotdir"
export ZDOTDIR

# In Flatpak, the host helper (host-foreground.sh) reads this pane's
# foreground program from the host's /proc, so it needs the shell's pid.
[[ -n "${TERMIX_PID_FILE:-}" ]] &&
    print -r -- "$$" >|"$TERMIX_PID_FILE" 2>/dev/null

# Load the optional autosuggestions plugin when the user has installed it.
if (( ! $+functions[_zsh_autosuggest_start] )); then
    for _termix_suggestion_file in \
        "$_termix_user_zdotdir/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh" \
        "$HOME/.zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh" \
        /usr/share/zsh-autosuggestions/zsh-autosuggestions.zsh \
        /usr/share/zsh/plugins/zsh-autosuggestions/zsh-autosuggestions.zsh; do
        if [[ -r "$_termix_suggestion_file" ]]; then
            source "$_termix_suggestion_file"
            break
        fi
    done
fi

_termix_runtime_dir="${XDG_RUNTIME_DIR:-${TMPDIR:-/tmp}}/termix-${EUID}"
if mkdir -p -m 700 -- "$_termix_runtime_dir" 2>/dev/null
    [[ -d "$_termix_runtime_dir" && ! -L "$_termix_runtime_dir" && -O "$_termix_runtime_dir" ]]; then
    chmod 700 -- "$_termix_runtime_dir" 2>/dev/null || :
else
    _termix_runtime_dir=""
fi
_termix_cache_file="${_termix_runtime_dir:+$_termix_runtime_dir/}zsh-$$-git-status"
_termix_cache_dir=""
_termix_git_pid=""
_termix_history_project=""
_termix_project_history_size=1000000000
_termix_project_history_dir="${XDG_STATE_HOME:-$HOME/.local/state}/termix/zsh-history"

# Directories searched for project markers: the current directory, the Git
# root, and the root's direct subdirectories (monorepos keep manifests one
# level down, e.g. native/Cargo.toml). Runs only in the background worker.
typeset -ga _termix_scan_dirs
_termix_set_scan_dirs() {
    local root=""
    _termix_scan_dirs=("$PWD")
    root=$(command git -C "$PWD" rev-parse --show-toplevel 2>/dev/null) || root=""
    [[ -n "$root" ]] || return
    [[ "$root" != "$PWD" ]] && _termix_scan_dirs+=("$root")
    # N: no error when empty; /: real directories only (not symlinks); first 32.
    _termix_scan_dirs+=("$root"/*(N/[1,32]))
}

# True when any scanned directory contains one of the given names.
_termix_has() {
    local dir name
    for dir in "${_termix_scan_dirs[@]}"; do
        for name in "$@"; do
            [[ -e "$dir/$name" ]] && return 0
        done
    done
    return 1
}

_termix_detect_dev_context() {
    local context="" version=""
    _termix_set_scan_dirs
    if _termix_has Cargo.toml rust-toolchain.toml rust-toolchain && (( $+commands[cargo] )); then
        version=$(command rustc --version 2>/dev/null) || version=""
        version="${version#rustc }"
        version="${version%% *}"
        version="${version%.*}"
        if [[ "$version" =~ '^[0-9]+\.[0-9]+$' ]]; then
            context+=" [rust:$version]"
        else
            context+=" [rust]"
        fi
    fi
    if _termix_has package.json pnpm-lock.yaml yarn.lock package-lock.json && (( $+commands[node] )); then
        version=$(command node --version 2>/dev/null) || version=""
        if [[ "$version" =~ '^v?[0-9][a-zA-Z0-9._+-]*$' ]]; then
            version="${version#v}"
            context+=" [node:${version%%.*}]"
        else
            context+=" [node]"
        fi
    fi
    if _termix_has go.mod && (( $+commands[go] )); then context+=" [go]"; fi
    if _termix_has pyproject.toml requirements.txt setup.py .venv && (( $+commands[python3] )); then context+=" [python]"; fi
    if _termix_has pom.xml && (( $+commands[mvn] )); then context+=" [maven]"; fi
    if _termix_has pom.xml build.gradle build.gradle.kts settings.gradle settings.gradle.kts && (( $+commands[java] )); then context+=" [java]"; fi
    if _termix_has build.gradle build.gradle.kts settings.gradle settings.gradle.kts && { (( $+commands[gradle] )) || _termix_has gradlew; }; then context+=" [gradle]"; fi
    if _termix_has Dockerfile compose.yaml compose.yml docker-compose.yml docker-compose.yaml && (( $+commands[docker] )); then context+=" [docker]"; fi
    if _termix_has main.tf terraform.tf .terraform && (( $+commands[terraform] )); then context+=" [terraform]"; fi
    if _termix_has k8s kubernetes Chart.yaml kustomization.yaml deployment.yaml && (( $+commands[kubectl] )); then context+=" [k8s]"; fi
    print -rn -- "$context"
}

_termix_refresh_git() {
    [[ -n "$_termix_runtime_dir" ]] || return
    if [[ -n "$_termix_git_pid" ]] && kill -0 "$_termix_git_pid" 2>/dev/null; then
        return
    fi
    if [[ -n "$_termix_git_pid" ]]; then
        wait "$_termix_git_pid" 2>/dev/null || :
        _termix_git_pid=""
    fi

    local current_dir="$PWD"
    local cache_file="$_termix_cache_file"
    _termix_cache_dir="$current_dir"
    (
        local temporary="${cache_file}.tmp"
        local project_root=""
        local project_id=""
        project_root=$(command git -C "$current_dir" rev-parse --show-toplevel 2>/dev/null) || :
        if [[ -n "$project_root" ]]; then
            project_id=$(printf '%s' "$project_root" | command sha256sum) || project_id=""
            project_id="${project_id%% *}"
        fi
        {
            print -r -- "$current_dir"
            print -r -- "$project_id"
            command git -C "$current_dir" -c core.fsmonitor=false status \
                --porcelain=v2 --branch --ahead-behind --untracked-files=normal 2>/dev/null || :
            print -r -- "# termix.dev $(_termix_detect_dev_context)"
        } >| "$temporary" || exit
        command mv -f -- "$temporary" "$cache_file"
    ) &!
    _termix_git_pid=$!
}

# When the cache has nothing for this directory yet (new terminal, cd), wait
# for the background worker so the first prompt already shows Git and tools.
# Bounded to 300 ms; a slow repository falls back to the next prompt.
zmodload -F zsh/zselect b:zselect 2>/dev/null
_termix_wait_for_context() {
    [[ -n "$_termix_git_pid" ]] && (( $+builtins[zselect] )) || return
    local line="" tries
    for (( tries = 0; tries < 30; tries++ )); do
        line=""
        { IFS= read -r line < "$_termix_cache_file" } 2>/dev/null
        [[ "$line" == "$PWD" ]] && return
        kill -0 "$_termix_git_pid" 2>/dev/null || return
        zselect -t 1   # hundredths of a second
    done
}

# OSC 7: tell TermiX the current directory (percent-encoded file URI) so tab
# titles, the status bar, and new tabs or splits follow `cd`.
_termix_report_directory() {
    emulate -L zsh
    # Not "path": in Zsh that name is tied to $PATH.
    local LC_ALL=C directory="$PWD" encoded="" char index
    for (( index = 1; index <= ${#directory}; index++ )); do
        char="${directory[index]}"
        if [[ "$char" == [a-zA-Z0-9/._~-] ]]; then
            encoded+="$char"
        else
            printf -v char '%%%02X' "'$char"
            encoded+="$char"
        fi
    done
    printf '\e]7;file://%s%s\e\\' "${HOST:-}" "$encoded"
}

# "3s", "2m05s", "1h02m".
_termix_format_duration() {
    local -i seconds=$(($1 / 1000))
    if ((seconds < 60)); then
        _termix_duration_text="${seconds}s"
    elif ((seconds < 3600)); then
        _termix_duration_text=$(printf '%dm%02ds' $((seconds / 60)) $((seconds % 60)))
    else
        _termix_duration_text=$(printf '%dh%02dm' $((seconds / 3600)) $((seconds % 3600 / 60)))
    fi
}

_termix_preexec() {
    _termix_command_start=$EPOCHREALTIME
}

_termix_prompt() {
    # Captured first: every later command overwrites $?.
    local -i last_status=$?
    local -i duration_ms=0
    if [[ -n "${_termix_command_start:-}" ]]; then
        duration_ms=$(((EPOCHREALTIME - _termix_command_start) * 1000))
        _termix_command_start=""
    fi
    _termix_prompt_duration=""
    if ((duration_ms >= 2000)); then
        _termix_format_duration $duration_ms
        _termix_prompt_duration=" %F{8}took ${_termix_duration_text}%f"
    fi
    # TermiX reads the status for the tab marker and finished-command checks.
    [[ -n "${TERMIX_STATUS_FILE:-}" ]] &&
        print -r -- "$last_status $duration_ms" >|"$TERMIX_STATUS_FILE" 2>/dev/null
    _termix_report_directory
    _termix_refresh_git
    _termix_wait_for_context
    local branch=""
    local ahead=0
    local behind=0
    local modified=0
    local untracked=0
    local conflicts=0
    local line directory history_project record xy rest count dev_text=""
    if [[ "$_termix_cache_dir" == "$PWD" && -r "$_termix_cache_file" ]]; then
        {
            IFS= read -r directory || :
            IFS= read -r history_project || :
            while IFS= read -r line; do
                case "$line" in
                    "# termix.dev "*) dev_text="${line#\# termix.dev }" ;;
                    "# branch.head "*)
                        branch="${line#"# branch.head "}"
                        [[ "$branch" == "(detached)" ]] && branch="detached"
                        ;;
                    "# branch.ab "*)
                        for count in ${line#"# branch.ab "}; do
                            case "$count" in
                                +*) ahead="${count#+}" ;;
                                -*) behind="${count#-}" ;;
                            esac
                        done
                        ;;
                    "? "*)
                        ((untracked += 1))
                        ;;
                    "1 "*|"2 "*)
                        read -r record xy rest <<< "$line"
                        [[ "$xy" != ".." ]] && ((modified += 1))
                        ;;
                    "u "*)
                        read -r record xy rest <<< "$line"
                        ((modified += 1))
                        ((conflicts += 1))
                        ;;
                esac
            done
        } < "$_termix_cache_file"
        if [[ "$directory" != "$PWD" ]]; then
            branch=""
            history_project=""
            dev_text=""
        fi
    fi

    if [[ -n "$directory" && "$directory" == "$PWD" && "$history_project" != "$_termix_history_project" ]]; then
        if [[ -n "$history_project" ]]; then
            if mkdir -p -m 700 -- "$_termix_project_history_dir" 2>/dev/null
                [[ -d "$_termix_project_history_dir" && ! -L "$_termix_project_history_dir" && -O "$_termix_project_history_dir" ]]; then
                chmod 700 -- "$_termix_project_history_dir" 2>/dev/null || :
                local project_history="$_termix_project_history_dir/$history_project"
                if [[ ! -e "$project_history" && ! -L "$project_history" ]]; then
                    (umask 077; : > "$project_history")
                fi
                if [[ -f "$project_history" && ! -L "$project_history" && -O "$project_history" ]]; then
                    chmod 600 -- "$project_history" 2>/dev/null || :
                    fc -P 2>/dev/null || :
                    fc -p "$project_history" "$_termix_project_history_size" "$_termix_project_history_size"
                    _termix_history_project="$history_project"
                fi
            fi
        elif [[ -n "$_termix_history_project" ]]; then
            fc -P 2>/dev/null || :
            _termix_history_project=""
        fi
    fi

    # Two-line prompt: ╭─ dir on branch markers via tools / ╰─❯
    # Colors are ANSI indexes, so they follow the TermiX theme palette.
    _termix_prompt_git=""
    if [[ -n "$branch" ]]; then
        local branch_color=2
        if ((conflicts > 0)); then
            branch_color=1
        elif ((modified > 0 || untracked > 0)); then
            branch_color=3
        fi
        _termix_prompt_git=" %F{8}on%f %F{${branch_color}}${branch//\%/%%}%f"
        ((modified == 0 && untracked == 0 && conflicts == 0)) && _termix_prompt_git+=" %F{2}✔%f"
        ((conflicts > 0)) && _termix_prompt_git+=" %F{1}✖ ${conflicts}%f"
        ((modified > 0)) && _termix_prompt_git+=" %F{3}✚ ${modified}%f"
        ((untracked > 0)) && _termix_prompt_git+=" %F{8}…${untracked}%f"
        if ((ahead > 0 || behind > 0)); then
            local sync=""
            ((ahead > 0)) && sync="⇡${ahead}"
            ((behind > 0)) && sync+="${sync:+ }⇣${behind}"
            _termix_prompt_git+=" %F{6}${sync}%f"
        fi
    fi

    _termix_prompt_dev=""
    local tools="" token name version
    for token in ${=dev_text}; do
        token="${token#\[}"
        token="${token%\]}"
        name="${token%%:*}"
        version=""
        [[ "$token" == *:* ]] && version=" ${token#*:}"
        case "$name" in
            rust) tools+=" %F{1}🦀 rust${version}%f" ;;
            node) tools+=" %F{2}⬢ node${version}%f" ;;
            python) tools+=" %F{3}🐍 python${version}%f" ;;
            go) tools+=" %F{6}🐹 go${version}%f" ;;
            docker) tools+=" %F{4}🐳 docker%f" ;;
            java | maven | gradle) tools+=" %F{1}☕ ${name}%f" ;;
            k8s) tools+=" %F{4}☸ k8s%f" ;;
            terraform) tools+=" %F{5}◆ terraform%f" ;;
            *) tools+=" %F{8}${name}%f" ;;
        esac
    done
    [[ -n "$tools" ]] && _termix_prompt_dev=" %F{8}via%f${tools}"

    # Presentation mode (TermiX): only the folder name, no Git details.
    local presenting=""
    [[ -n "${TERMIX_PRESENTATION_FILE:-}" && -e "$TERMIX_PRESENTATION_FILE" ]] && presenting=1
    [[ -n "$presenting" ]] && _termix_prompt_git=""
    if [[ -o prompt_subst ]]; then
        # Reference the variables so branch names are never re-expanded by the prompt.
        PROMPT='%F{8}╭─%f %B%F{4}%~%f%b${_termix_prompt_git}${_termix_prompt_dev}%(?..%F{1} ✗ %?%f)${_termix_prompt_duration}
%F{8}╰─%f%B%F{13}❯%f%b '
    else
        PROMPT="%F{8}╭─%f %B%F{4}%~%f%b${_termix_prompt_git}${_termix_prompt_dev}%(?..%F{1} ✗ %?%f)${_termix_prompt_duration}
%F{8}╰─%f%B%F{13}❯%f%b "
    fi
    # A blank line separates each command's output from the next prompt (not before the first).
    [[ -n "$presenting" ]] && PROMPT="${PROMPT//\%~/%1~}"
    [[ -n "${_termix_prompt_drawn:-}" ]] && PROMPT=$'\n'"$PROMPT"
    _termix_prompt_drawn=1
}
autoload -Uz add-zsh-hook
zmodload zsh/datetime 2>/dev/null
add-zsh-hook preexec _termix_preexec
add-zsh-hook precmd _termix_prompt