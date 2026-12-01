//! URL, OSC 8 hyperlink, and file:line handling (Ctrl+click).

use super::*;

/// URLs printed as plain text. The last character excludes trailing punctuation
/// so "see https://example.com." does not include the period.
pub(crate) const URL_PATTERN: &str =
    r#"\b(?:https?|ftp|file)://[^\s<>"'`{}|\\^\[\]]*[^\s<>"'`{}|\\^\[\].,;:!?)]"#;

/// PCRE2 flags: VTE requires MULTILINE for match regexes; CASELESS accepts HTTPS://.
pub(crate) const PCRE2_CASELESS: u32 = 0x0000_0008;

pub(crate) const PCRE2_MULTILINE: u32 = 0x0000_0400;

/// Only these schemes are opened, so a program printing an OSC 8 hyperlink
/// cannot trigger an arbitrary URI handler on the system.
pub(crate) const OPENABLE_SCHEMES: [&str; 5] =
    ["http://", "https://", "ftp://", "file://", "mailto:"];

/// Pointer cursor over URLs, and Ctrl+click opens URLs and OSC 8 hyperlinks.
pub(crate) fn install_link_handling(terminal: &Terminal) {
    let add_pattern = |pattern: &str, what: &str| match vte::Regex::for_match(
        pattern,
        PCRE2_MULTILINE | PCRE2_CASELESS,
    ) {
        Ok(regex) => {
            let tag = terminal.match_add_regex(&regex, 0);
            terminal.match_set_cursor_name(tag, "pointer");
            Some(tag)
        }
        Err(error) => {
            eprintln!("TermiX: {what} matching disabled: {error}");
            None
        }
    };
    add_pattern(URL_PATTERN, "URL");
    let file_tag = add_pattern(FILE_LOCATION_PATTERN, "file location");

    // An OSC 8 hyperlink can show any text; the tooltip shows where it really goes.
    let hover = gtk::EventControllerMotion::new();
    let weak_for_hover = terminal.downgrade();
    hover.connect_motion(move |_, x, y| {
        let Some(terminal) = weak_for_hover.upgrade() else {
            return;
        };
        let link = terminal.check_hyperlink_at(x, y);
        if terminal.tooltip_text().as_deref() != link.as_deref() {
            terminal.set_tooltip_text(link.as_deref());
        }
    });
    terminal.add_controller(hover);

    let click = gtk::GestureClick::new();
    click.set_button(gdk::BUTTON_PRIMARY);
    click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak_terminal = terminal.downgrade();
    click.connect_pressed(move |gesture, _, x, y| {
        if !gesture
            .current_event_state()
            .contains(gdk::ModifierType::CONTROL_MASK)
        {
            return;
        }
        let Some(terminal) = weak_terminal.upgrade() else {
            return;
        };
        // file:line from compiler or grep output opens in the editor.
        let (matched, tag) = terminal.check_match_at(x, y);
        if let (Some(text), Some(file_tag)) = (matched.as_ref(), file_tag)
            && tag == file_tag
            && let Some(location) = parse_file_location(text)
        {
            let base = terminal_directory(&terminal).unwrap_or_default();
            let path = base.join(&location.path);
            // Absolute only: a relative "-x.rs" could reach the editor as an option.
            if path.is_absolute() && path.is_file() {
                gesture.set_state(gtk::EventSequenceState::Claimed);
                let editor = window_context(&terminal)
                    .map(|context| context.ui.config.borrow().editor.clone())
                    .unwrap_or_default();
                open_in_editor(&path, location.line, location.column, &editor);
            }
            return;
        }
        let link = terminal.check_hyperlink_at(x, y).or(matched);
        let Some(link) = link else {
            return;
        };
        let lower = link.to_ascii_lowercase();
        if !OPENABLE_SCHEMES
            .iter()
            .any(|scheme| lower.starts_with(scheme))
        {
            return;
        }
        gesture.set_state(gtk::EventSequenceState::Claimed);
        open_link(&terminal, &link);
    });
    terminal.add_controller(click);
}

/// Files the desktop may run instead of showing: anything executable, and
/// launchers and installers by extension. On filesystems without executable
/// bits (FAT32, NTFS), the extension check is the only signal.
pub(crate) fn is_runnable(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    const LAUNCHERS: [&str; 8] = [
        "desktop",
        "appimage",
        "sh",
        "run",
        "bin",
        "jar",
        "flatpakref",
        "exe",
    ];
    let executable = std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0);
    let launcher = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| LAUNCHERS.contains(&extension.to_ascii_lowercase().as_str()));
    executable || launcher
}

/// Opens `link`; a file:// link to a program (often from an OSC 8 link whose
/// text says something else) asks first.
pub(crate) fn open_link(terminal: &Terminal, link: &str) {
    let window = terminal.root().and_downcast::<gtk::Window>();
    let launch = {
        let (link, window) = (link.to_owned(), window.clone());
        move || {
            gtk::UriLauncher::new(&link).launch(
                window.as_ref(),
                gio::Cancellable::NONE,
                |result| {
                    if let Err(error) = result {
                        eprintln!("TermiX: could not open link: {error}");
                    }
                },
            );
        }
    };
    let program = link
        .to_ascii_lowercase()
        .starts_with("file://")
        .then(|| gio::File::for_uri(link).path())
        .flatten()
        .filter(|path| is_runnable(path));
    let Some(program) = program else {
        launch();
        return;
    };
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(tr("Open a program?"))
        .detail(format!(
            "{}\n\n{}",
            program.display(),
            tr("This link points to a file that may run on your computer.")
        ))
        .buttons([tr("Cancel"), tr("Open")])
        .cancel_button(0)
        .default_button(0)
        .build();
    dialog.choose(window.as_ref(), gio::Cancellable::NONE, move |answer| {
        if answer == Ok(1) {
            launch();
        }
    });
}

/// `path:line` or `path:line:column` as printed by compilers and `grep -n`;
/// the file name needs an extension, so times like 12:30 do not match.
pub(crate) const FILE_LOCATION_PATTERN: &str =
    r"(?:[\w.~+-]+/)*[\w.+-]*\.[A-Za-z0-9]{1,10}:\d+(?::\d+)?";

#[derive(Debug, PartialEq)]
pub(crate) struct FileLocation {
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) column: Option<u32>,
}

pub(crate) fn parse_file_location(text: &str) -> Option<FileLocation> {
    let mut parts = text.rsplitn(3, ':');
    let last = parts.next()?.parse::<u32>().ok()?;
    let middle = parts.next()?;
    let rest = parts.next();
    if let (Ok(line), Some(path)) = (middle.parse::<u32>(), rest)
        && !path.is_empty()
    {
        return Some(FileLocation {
            path: path.to_owned(),
            line,
            column: Some(last),
        });
    }
    // No column: everything before the line number is the path.
    let path = match rest {
        Some(rest) => format!("{rest}:{middle}"),
        None => middle.to_owned(),
    };
    (!path.is_empty()).then_some(FileLocation {
        path,
        line: last,
        column: None,
    })
}

/// Opens `path` at `line`. `editor` is a command template with {file},
/// {line}, and {column}; when empty, a known editor in PATH is used, else
/// the file's default application. Programs run directly, not through a
/// shell, so file names cannot inject commands.
pub(crate) fn open_in_editor(path: &std::path::Path, line: u32, column: Option<u32>, editor: &str) {
    let file = path.to_string_lossy().into_owned();
    let column = column.unwrap_or(1);
    let argv: Vec<String> = if !editor.trim().is_empty() {
        editor
            .split_whitespace()
            .map(|part| {
                part.replace("{file}", &file)
                    .replace("{line}", &line.to_string())
                    .replace("{column}", &column.to_string())
            })
            .collect()
    } else if let Some(program) = ["code", "codium"]
        .into_iter()
        .find(|name| glib::find_program_in_path(name).is_some())
    {
        vec![
            program.to_owned(),
            "--goto".to_owned(),
            format!("{file}:{line}:{column}"),
        ]
    } else if let Some(program) = ["zed", "subl"]
        .into_iter()
        .find(|name| glib::find_program_in_path(name).is_some())
    {
        vec![program.to_owned(), format!("{file}:{line}:{column}")]
    } else {
        let uri = gio::File::for_path(path).uri();
        gtk::UriLauncher::new(&uri).launch(None::<&gtk::Window>, None::<&gio::Cancellable>, |_| {});
        return;
    };
    // In Flatpak the editor is a host program.
    let argv = sandbox::host_argv(argv, None, &mut Vec::new());
    let argv = argv.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>();
    // gio::Subprocess reaps the child, so no zombie stays behind.
    if let Err(error) = gio::Subprocess::newv(&argv, gio::SubprocessFlags::NONE) {
        eprintln!("TermiX: could not open the editor: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_and_launchers_are_runnable() {
        use std::os::unix::fs::PermissionsExt;
        let directory =
            std::env::temp_dir().join(format!("termix-runnable-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let script = directory.join("tool");
        std::fs::write(&script, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let notes = directory.join("notes.txt");
        std::fs::write(&notes, "text").unwrap();
        assert!(is_runnable(&script));
        assert!(!is_runnable(&notes));
        assert!(
            is_runnable(&directory.join("Setup.AppImage")),
            "by extension"
        );
        assert!(!is_runnable(&directory), "a directory opens in Files");
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn parses_file_locations_with_and_without_columns() {
        assert_eq!(
            parse_file_location("src/lib.rs:142:9"),
            Some(FileLocation {
                path: "src/lib.rs".to_owned(),
                line: 142,
                column: Some(9)
            })
        );
        assert_eq!(
            parse_file_location("README.md:12"),
            Some(FileLocation {
                path: "README.md".to_owned(),
                line: 12,
                column: None
            })
        );
        assert_eq!(parse_file_location(":12"), None);
        assert_eq!(parse_file_location("README.md:x"), None);
    }
}
