#!/usr/bin/env bash
# Records docs/site/demo.cast: real commands typed into Bash with the TermiX
# prompt, recorded by util-linux script and converted to asciicast v2 (the
# same format Record Session writes). Runs in a scratch copy of HOME so the
# user's own shell files and history are not used.
set -Eeuo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
output="${1:-$repo_root/docs/site/demo.cast}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# The commands, typed one per line with pauses.
cat >"$work/demo.sh" <<'EOF'
type_line() { local text="$1"; for ((i = 0; i < ${#text}; i++)); do printf '%s' "${text:i:1}"; sleep 0.04; done; printf '\n'; }
sleep 0.8
for command in "git log --oneline -3" "ls" "false" "sleep 2.2" "exit"; do
    type_line "$command"
    sleep 1.4
done
EOF

# A clone in the scratch HOME: the prompt shows ~/termix, never the real home
# directory, and HOSTNAME hides the machine name (in the OSC 7 sequences).
git clone --quiet "$repo_root" "$work/termix"
cd "$work/termix"
COLUMNS=90 LINES=20 HOSTNAME=demo script -q -T "$work/timing" -O "$work/output" \
    -c "bash $work/demo.sh | HOME=$work HOSTNAME=demo TERM=xterm-256color bash --rcfile $repo_root/native/shell/bashrc -i" >/dev/null

python3 - "$work/timing" "$work/output" "$output" <<'EOF'
import json, sys, time
timing, output, cast = sys.argv[1:4]
data = open(output, "rb").read()
first = data.find(b"\n")
position = first + 1 if first >= 0 and (data.startswith(b"Script") or data[:first].endswith(b"]")) else 0
lines = [json.dumps({"version": 2, "width": 90, "height": 20, "timestamp": int(time.time()),
                     "env": {"TERM": "xterm-256color", "SHELL": "/bin/bash"}})]
now, pending = 0.0, b""
for row in open(timing):
    fields = row.split()
    if len(fields) < 2:
        continue
    now += float(fields[0])
    count = int(fields[1])
    pending += data[position:position + count]
    position += count
    try:
        text, pending = pending.decode(), b""
    except UnicodeDecodeError as error:
        text, pending = pending[:error.start].decode(), pending[error.start:]
    if text:
        lines.append(json.dumps([round(now, 6), "o", text], ensure_ascii=False))
open(cast, "w").write("\n".join(lines) + "\n")
print(f"Saved {cast} ({len(lines) - 1} events)")
EOF

# The recording is published: refuse it if it names this machine or user.
for private in "$(hostname)" "$USER" "$HOME"; do
    if [[ -n "$private" ]] && grep -qF -- "$private" "$output"; then
        rm -f "$output"
        echo "The recording contained '$private'; removed it." >&2
        exit 1
    fi
done
