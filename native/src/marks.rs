//! What the shell reports about each command, and the prompt lines that
//! separate commands in the scrollback.
//!
//! Each terminal's shell gets `TERMIX_STATUS_FILE`, a private file where the
//! Bash, Zsh, and Fish integrations write "<exit status> <duration ms>" after
//! every command. VTE does not pass unknown escape sequences (such as OSC 133)
//! to applications, so this file is how TermiX learns that a command failed.

use super::*;
use std::{
    cell::{Cell, RefCell},
    fs,
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
};

/// How many scrollback rows "copy last output" searches for prompts.
const SCAN_ROWS: i64 = 20_000;

/// The text that starts the first line of every TermiX prompt.
pub(crate) const PROMPT_START: &str = "╭─";

thread_local! {
    static STATUS_FILES: RefCell<Vec<(glib::WeakRef<Terminal>, PathBuf)>> = RefCell::default();
    static NEXT_FILE: Cell<u64> = const { Cell::new(0) };
}

/// The result of the last command in a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CommandResult {
    pub(crate) status: i32,
    pub(crate) duration_ms: u64,
}

/// Creates the status file of `terminal` in a private runtime directory and
/// removes it with the terminal. Returns None when the directory cannot be made.
pub(crate) fn register_status_file(terminal: &Terminal) -> Option<PathBuf> {
    let directory = sandbox::runtime_directory();
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&directory)
        .ok()?;
    let index = NEXT_FILE.get();
    NEXT_FILE.set(index + 1);
    let path = directory.join(format!("status-{}-{index}", std::process::id()));
    let _ = fs::remove_file(&path);
    STATUS_FILES.with_borrow_mut(|files| files.push((terminal.downgrade(), path.clone())));
    terminal.connect_destroy(|terminal| {
        STATUS_FILES.with_borrow_mut(|files| {
            files.retain(|(weak, path)| {
                let alive = weak.upgrade().is_some_and(|known| known != *terminal);
                if !alive {
                    let _ = fs::remove_file(path);
                }
                alive
            });
        });
    });
    Some(path)
}

/// The status file of `terminal`, created at spawn.
pub(crate) fn status_file_path(terminal: &Terminal) -> Option<PathBuf> {
    STATUS_FILES.with_borrow(|files| {
        files
            .iter()
            .find(|(weak, _)| weak.upgrade().as_ref() == Some(terminal))
            .map(|(_, path)| path.clone())
    })
}

/// The foreground-program file of `terminal` in Flatpak: the host helper
/// (shell/host-foreground.sh) writes it next to the shell's pid file.
pub(crate) fn foreground_file(terminal: &Terminal) -> Option<PathBuf> {
    let path = status_file_path(terminal)?;
    let name = path.file_name()?.to_str()?.to_owned();
    Some(path.with_file_name(name.replacen("status-", "foreground-", 1)))
}

/// The last command's exit status and duration, once a command has run.
pub(crate) fn last_command(terminal: &Terminal) -> Option<CommandResult> {
    let path = status_file_path(terminal)?;
    parse_status(&fs::read_to_string(path).ok()?)
}

fn parse_status(text: &str) -> Option<CommandResult> {
    let mut fields = text.split_whitespace();
    Some(CommandResult {
        status: fields.next()?.parse().ok()?,
        duration_ms: fields.next().and_then(|ms| ms.parse().ok()).unwrap_or(0),
    })
}

/// Output of the last finished command: the rows between the command line
/// under the previous prompt and the current prompt.
pub(crate) fn last_output(terminal: &Terminal) -> Option<String> {
    let (_, cursor_row) = terminal.cursor_position();
    let columns = terminal.column_count();
    let row_text = |row: i64| {
        terminal
            .text_range_format(vte::Format::Text, row as _, 0, row as _, columns)
            .0
            .map(|text| text.to_string())
            .unwrap_or_default()
    };
    let lowest = (cursor_row - SCAN_ROWS).max(0);
    let mut prompts = (lowest..=cursor_row)
        .rev()
        .filter(|row| row_text(*row).starts_with(PROMPT_START))
        .take(2);
    let current = prompts.next()?;
    let previous = prompts.next()?;
    // previous: "╭─ dir …", previous + 1: "╰─❯ command"; the output follows.
    let (first, last) = (previous + 2, current - 1);
    if first > last {
        return Some(String::new());
    }
    let (text, _) =
        terminal.text_range_format(vte::Format::Text, first as _, 0, last as _, columns);
    Some(trim_output(
        &text.map(|text| text.to_string()).unwrap_or_default(),
    ))
}

/// Without the blank line the prompt prints before itself, and trailing spaces.
fn trim_output(text: &str) -> String {
    text.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_end()
        .to_owned()
}

/// `text` as one shell word.
pub(crate) fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The user's editor ($VISUAL, then $EDITOR), or `less` to read only.
fn user_editor() -> String {
    ["VISUAL", "EDITOR"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.trim().is_empty() && !value.chars().any(char::is_control))
        .unwrap_or_else(|| "less".to_owned())
}

/// Ctrl+Shift+S: the scrollback of the active pane, in the user's editor in a
/// new tab. The private copy is deleted when the editor exits.
pub(crate) fn open_scrollback_in_editor(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};

    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let first = terminal
        .vadjustment()
        .map_or(0.0, |adjustment| adjustment.lower()) as i64;
    let (_, cursor_row) = terminal.cursor_position();
    let text = terminal
        .text_range_format(
            vte::Format::Text,
            first as _,
            0,
            cursor_row,
            terminal.column_count(),
        )
        .0
        .map(|text| trim_output(&text))
        .unwrap_or_default();
    let directory = sandbox::runtime_directory();
    let index = NEXT_FILE.get();
    NEXT_FILE.set(index + 1);
    let path = directory.join(format!("scrollback-{}-{index}.txt", std::process::id()));
    let written = fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&directory)
        .and_then(|()| {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
        })
        .and_then(|mut file| writeln!(file, "{text}"));
    if let Err(error) = written {
        eprintln!("TermiX: could not save the scrollback: {error}");
        return;
    }
    let quoted = shell_quote(&path.to_string_lossy());
    add_terminal_tab_at(
        notebook,
        tabs,
        ui,
        terminal_directory(&terminal),
        Some(format!("{} {quoted}; rm -f {quoted}; exit", user_editor())),
    );
}

/// Ctrl+Shift+O: copies the last command's output to the clipboard.
pub(crate) fn copy_last_output(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    match last_output(&terminal) {
        Some(output) if !output.is_empty() => {
            terminal.clipboard().set_text(&output);
            announce(&terminal, tr("Output copied"));
        }
        _ => {
            terminal.error_bell();
            announce(&terminal, tr("No output to copy"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_status_files_never_panic() {
        for input in crate::fuzz::inputs(7, 3000, &["0", "1", " ", "-1", "99999999999999999999"]) {
            let _ = parse_status(&input);
            let _ = trim_output(&input);
        }
    }

    #[test]
    fn parses_status_and_duration() {
        assert_eq!(
            parse_status("1 2500\n"),
            Some(CommandResult {
                status: 1,
                duration_ms: 2500
            })
        );
        assert_eq!(parse_status("0").map(|result| result.duration_ms), Some(0));
        assert_eq!(parse_status("x 1"), None);
        assert_eq!(parse_status(""), None);
    }

    #[test]
    fn trims_the_blank_line_before_the_prompt() {
        assert_eq!(trim_output("a  \nb\n\n   \n"), "a\nb");
    }
}
