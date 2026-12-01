//! Paste with a confirmation for risky clipboard text.
//!
//! Text copied from a web page can hide extra lines that run as commands, or
//! escape sequences that end bracketed paste early and type into the shell.
//! Such text is shown in a dialog first; after confirmation the dangerous
//! control characters are removed (newlines and tabs are kept).

use super::*;

/// Lines shown in the confirmation dialog.
const PREVIEW_LINES: usize = 8;

/// What kind of credential `token` looks like, from well-known formats.
fn secret_kind(token: &str) -> Option<&'static str> {
    let token = token.trim_matches(|character: char| "\"'`,;()[]{}<>".contains(character));
    let alphanumeric = |text: &str| {
        text.chars()
            .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
    };
    let prefixed = |prefixes: &[&str], minimum: usize| {
        prefixes.iter().any(|prefix| token.starts_with(prefix))
            && token.len() >= minimum
            && alphanumeric(token)
    };
    if prefixed(&["ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_"], 30) {
        Some("GitHub token")
    } else if prefixed(&["glpat-"], 20) {
        Some("GitLab token")
    } else if prefixed(&["xoxb-", "xoxp-", "xoxa-", "xoxs-", "xapp-"], 20) {
        Some("Slack token")
    } else if prefixed(&["sk-ant-"], 30) {
        Some("Anthropic API key")
    } else if prefixed(&["sk-", "sk_live_", "rk_live_"], 32) {
        Some("API key")
    } else if (token.starts_with("AKIA") || token.starts_with("ASIA"))
        && token.len() == 20
        && token
            .chars()
            .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
    {
        Some("AWS access key")
    } else if prefixed(&["AIza"], 39) {
        Some("Google API key")
    } else if token.starts_with("eyJ")
        && token.len() > 40
        && token.split('.').count() == 3
        && token
            .split('.')
            .all(|part| !part.is_empty() && alphanumeric(part))
    {
        Some("JSON Web Token")
    } else {
        None
    }
}

/// The first credential found in `text`, by kind. Also detects tokens
/// embedded in URLs (e.g. `https://user:ghp_xxx@host/`).
pub(crate) fn find_secret(text: &str) -> Option<&'static str> {
    if text.contains("-----BEGIN") && text.contains("PRIVATE KEY-----") {
        return Some("private key");
    }
    // Split on whitespace, punctuation, and URL delimiters so tokens hidden
    // inside URLs (userinfo, query strings) are still found.
    text.split(|character: char| {
        character.is_whitespace() || "=:.?/@#[]{}()<>\"'`,;".contains(character)
    })
    .find_map(secret_kind)
}

/// `text` with credentials shortened to their first characters.
fn mask_secrets(text: &str) -> String {
    if text.contains("PRIVATE KEY-----") {
        return "-----BEGIN … PRIVATE KEY----- •••".to_owned();
    }
    text.split_inclusive(char::is_whitespace)
        .map(|word| {
            let trimmed = word.trim_end();
            if find_secret(trimmed).is_some() {
                let shown = trimmed.chars().take(6).collect::<String>();
                format!("{shown}•••{}", &word[trimmed.len()..])
            } else {
                word.to_owned()
            }
        })
        .collect()
}

/// Why `text` needs confirmation, or None when it pastes directly.
pub(crate) fn paste_risk(text: &str) -> Option<&'static str> {
    if find_secret(text).is_some() {
        return Some(tr(
            "This looks like a secret. Pasted into a shell it can end up in its history, in recordings, or on a shared screen.",
        ));
    }
    if text.chars().any(is_dangerous_control) {
        return Some(tr(
            "The clipboard contains control characters, which can type hidden commands.",
        ));
    }
    // One trailing newline is common when copying a single line.
    if text.trim_end_matches(['\n', '\r']).contains('\n') {
        return Some(tr("Each line may run as a separate command."));
    }
    None
}

/// Control characters other than newline, carriage return, and tab.
fn is_dangerous_control(character: char) -> bool {
    character.is_control() && !matches!(character, '\n' | '\r' | '\t')
}

/// The text with dangerous control characters removed.
pub(crate) fn sanitize_paste(text: &str) -> String {
    text.chars()
        .filter(|character| !is_dangerous_control(*character))
        .collect()
}

/// First lines of the paste, with control characters made visible and
/// credentials shortened (the dialog may be seen by others).
fn preview(text: &str) -> String {
    let text = mask_secrets(text);
    let mut lines = text
        .lines()
        .take(PREVIEW_LINES)
        .map(|line| {
            line.chars()
                .map(|character| match character {
                    '\u{1b}' => '␛',
                    character if is_dangerous_control(character) => '�',
                    character => character,
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>();
    let total = text.lines().count();
    if total > PREVIEW_LINES {
        lines.push(ntr(
            "… {} more line",
            "… {} more lines",
            total - PREVIEW_LINES,
        ));
    }
    lines.join("\n")
}

/// Ctrl+Shift+V and the Paste menu item.
pub(crate) fn paste_safely(terminal: &Terminal) {
    let terminal = terminal.clone();
    terminal
        .clipboard()
        .read_text_async(gio::Cancellable::NONE, move |result| {
            if let Ok(Some(text)) = result {
                paste_checked(&terminal, text.to_string());
            }
        });
}

/// Pastes `text` (clipboard or dropped), asking first when it is risky.
pub(crate) fn paste_checked(terminal: &Terminal, text: String) {
    let sensitive =
        tab_page_of(terminal.upcast_ref()).is_some_and(|page| page.has_css_class("sensitive"));
    let reason =
        paste_risk(&text).or_else(|| sensitive.then(|| tr("This tab uses a sensitive profile.")));
    let Some(reason) = reason else {
        terminal.paste_text(&text);
        return;
    };
    let lines = text.trim_end_matches(['\n', '\r']).lines().count();
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(ntr("Paste {} line?", "Paste {} lines?", lines))
        .detail(format!("{reason}\n\n{}", preview(&text)))
        .buttons([tr("Cancel"), tr("Paste")])
        .cancel_button(0)
        .default_button(0)
        .build();
    let window = terminal.root().and_downcast::<gtk::Window>();
    let terminal = terminal.clone();
    dialog.choose(window.as_ref(), gio::Cancellable::NONE, move |answer| {
        if answer == Ok(1) {
            terminal.paste_text(&sanitize_paste(&text));
        }
    });
}

/// Dropped files become their shell-quoted paths, separated by spaces.
pub(crate) fn dropped_paths(paths: &[std::path::PathBuf]) -> String {
    paths
        .iter()
        .map(|path| shell_quote(&path.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Files dropped on a pane type their quoted paths at the prompt; dropped
/// text is pasted with the usual checks. Nothing runs until Enter.
pub(crate) fn install_drop_target(terminal: &Terminal) {
    let target = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    target.set_types(&[gdk::FileList::static_type(), String::static_type()]);
    let weak = terminal.downgrade();
    target.connect_drop(move |_, value, _, _| {
        let Some(terminal) = weak.upgrade() else {
            return false;
        };
        if let Ok(files) = value.get::<gdk::FileList>() {
            let paths = files
                .files()
                .iter()
                .filter_map(gio::prelude::FileExt::path)
                .collect::<Vec<_>>();
            if paths.is_empty() {
                return false;
            }
            // A space after, so the next word does not stick to the path.
            terminal.paste_text(&format!("{} ", dropped_paths(&paths)));
        } else if let Ok(text) = value.get::<String>() {
            paste_checked(&terminal, text);
        } else {
            return false;
        }
        terminal.grab_focus();
        true
    });
    terminal.add_controller(target);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_paths_are_quoted_for_the_shell() {
        let paths = [
            std::path::PathBuf::from("/tmp/a b.txt"),
            std::path::PathBuf::from("/tmp/it's"),
        ];
        assert_eq!(dropped_paths(&paths), r"'/tmp/a b.txt' '/tmp/it'\''s'");
    }

    #[test]
    fn sanitized_random_text_has_no_control_characters() {
        for input in crate::fuzz::inputs(5, 3000, &["\u{1b}[201~", "\n", "rm -rf ~", "\u{9b}"]) {
            let clean = sanitize_paste(&input);
            assert!(!clean.chars().any(is_dangerous_control), "input: {input:?}");
            let _ = preview(&input);
        }
    }

    #[test]
    fn single_lines_paste_directly() {
        assert_eq!(paste_risk("git status"), None);
        assert_eq!(paste_risk("git status\n"), None);
        assert_eq!(paste_risk("a\tb"), None);
    }

    #[test]
    fn multi_line_and_control_text_needs_confirmation() {
        assert!(paste_risk("make\nsudo make install").is_some());
        assert!(paste_risk("ls\u{1b}[201~rm -rf ~").is_some());
        assert!(paste_risk("echo\u{7}").is_some());
    }

    #[test]
    fn recognizes_and_masks_secrets() {
        let github = format!("ghp_{}", "a1B2".repeat(9));
        assert_eq!(
            find_secret(&format!("export TOKEN={github}")),
            Some("GitHub token")
        );
        assert_eq!(find_secret(&github), Some("GitHub token"));
        assert_eq!(find_secret("AKIAABCDEFGHIJKLMNOP"), Some("AWS access key"));
        assert_eq!(
            find_secret("-----BEGIN OPENSSH PRIVATE KEY-----\nabc"),
            Some("private key")
        );
        assert_eq!(find_secret("git push origin main"), None);
        assert_eq!(find_secret("sk-short"), None);
        assert!(paste_risk(&github).is_some());
        assert_eq!(
            mask_secrets(&format!("{github} ok")),
            "ghp_a1•••  ok".replacen("  ", " ", 1)
        );
    }

    #[test]
    fn sanitizing_keeps_lines_and_drops_escapes() {
        assert_eq!(sanitize_paste("a\u{1b}[201~b\nc\td"), "a[201~b\nc\td");
        assert_eq!(preview("x\u{1b}y"), "x␛y");
    }
}
