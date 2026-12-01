//! Command history of every project and shell (Ctrl+Alt+R):
//! the per-project Bash and Zsh histories TermiX keeps, the usual
//! ~/.bash_history and ~/.zsh_history, and Fish's histories. Newest first,
//! without duplicates; Enter types the command at the prompt (not run).

use super::*;
use std::{fs, path::PathBuf};

const MAX_ENTRIES: usize = 5000;
/// History files above this size are read from their last bytes only.
const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;

/// Commands in one history file, oldest first. Handles Bash (with "#time"
/// lines), Zsh extended history (": time:0;command"), and Fish ("- cmd: …").
pub(crate) fn parse_history(text: &str) -> Vec<String> {
    let mut commands = Vec::new();
    for line in text.lines() {
        let command = if let Some(rest) = line.strip_prefix("- cmd: ") {
            rest.replace("\\n", "\n").replace("\\\\", "\\")
        } else if line.starts_with("  when:")
            || line.starts_with("  paths:")
            || line.starts_with("    - ")
        {
            continue;
        } else if let Some(rest) = line.strip_prefix(": ") {
            match rest.split_once(';') {
                Some((stamp, command))
                    if stamp
                        .split(':')
                        .all(|part| part.chars().all(|c| c.is_ascii_digit())) =>
                {
                    command.to_owned()
                }
                _ => line.to_owned(),
            }
        } else if line.starts_with('#') && line[1..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        } else {
            line.to_owned()
        };
        let command = command.trim();
        if !command.is_empty() && !command.chars().any(|c| c.is_control() && c != '\n') {
            commands.push(command.to_owned());
        }
    }
    commands
}

/// Newest first, each command once, at most MAX_ENTRIES.
fn newest_unique(histories: Vec<(std::time::SystemTime, Vec<String>)>) -> Vec<String> {
    let mut histories = histories;
    // Files changed most recently first; inside a file the last line is newest.
    histories.sort_by_key(|history| std::cmp::Reverse(history.0));
    let mut seen = std::collections::HashSet::new();
    let mut commands = Vec::new();
    for (_, history) in histories {
        for command in history.into_iter().rev() {
            if seen.insert(command.clone()) {
                commands.push(command);
                if commands.len() == MAX_ENTRIES {
                    return commands;
                }
            }
        }
    }
    commands
}

fn history_files() -> Vec<PathBuf> {
    let home = glib::home_dir();
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/state"))
        .join("termix");
    let mut files = vec![
        home.join(".bash_history"),
        home.join(".zsh_history"),
        home.join(".histfile"),
    ];
    for directory in [
        state.join("bash-history"),
        state.join("zsh-history"),
        glib::user_data_dir().join("fish"),
    ] {
        if let Ok(entries) = fs::read_dir(directory) {
            files.extend(
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .filter(|path| path.is_file()),
            );
        }
    }
    files
}

fn read_tail(path: &std::path::Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let start = bytes.len().saturating_sub(MAX_FILE_BYTES);
    Some(String::from_utf8_lossy(&bytes[start..]).into_owned())
}

pub(crate) fn all_commands() -> Vec<String> {
    let histories = history_files()
        .into_iter()
        .filter_map(|path| {
            let modified = fs::metadata(&path).and_then(|meta| meta.modified()).ok()?;
            Some((modified, parse_history(&read_tail(&path)?)))
        })
        .collect();
    newest_unique(histories)
}

/// Searches every history; Enter types the command, Ctrl+Enter copies it.
pub(crate) fn show_history_search(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let commands = all_commands();
    if commands.is_empty() {
        terminal.error_bell();
        return;
    }
    let rows = commands
        .iter()
        .map(|command| (command.replace('\n', " ⏎ "), String::new()))
        .collect();
    let terminal_for_pick = terminal.clone();
    show_picker(
        &terminal,
        "Command history",
        "Search every history · Enter types · Ctrl+Enter copies",
        rows,
        move |index, how| {
            let Some(command) = commands.get(index) else {
                return;
            };
            match how {
                Pick::Control => {
                    terminal_for_pick.clipboard().set_text(command);
                    announce(&terminal_for_pick, tr("Copied"));
                }
                // Typed through paste: it waits at the prompt for Enter.
                _ => terminal_for_pick.paste_text(command),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bash_zsh_and_fish_histories() {
        assert_eq!(
            parse_history("#1700000000\ngit status\n\ncargo test\n"),
            vec!["git status", "cargo test"]
        );
        assert_eq!(
            parse_history(": 1700000000:0;ls -la\n: 1700000001:3;make\n"),
            vec!["ls -la", "make"]
        );
        assert_eq!(
            parse_history(
                "- cmd: echo a\\nb\n  when: 1700000000\n  paths:\n    - /tmp\n- cmd: pwd\n"
            ),
            vec!["echo a\nb", "pwd"]
        );
    }

    #[test]
    fn newest_file_and_line_first_without_duplicates() {
        let old = std::time::SystemTime::UNIX_EPOCH;
        let new = old + std::time::Duration::from_secs(10);
        let commands = newest_unique(vec![
            (old, vec!["a".to_owned(), "b".to_owned()]),
            (new, vec!["c".to_owned(), "a".to_owned()]),
        ]);
        assert_eq!(commands, vec!["a", "c", "b"]);
    }

    #[test]
    fn random_histories_never_panic() {
        for input in crate::fuzz::inputs(9, 3000, &["- cmd: ", ": 1:0;", "#12", "\n", "  when: 1"])
        {
            for command in parse_history(&input) {
                assert!(!command.is_empty(), "input: {input:?}");
            }
        }
    }
}
