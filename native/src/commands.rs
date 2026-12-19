//! Favorite commands in the palette: `[commands]` in config.ini (run at once)
//! and `.termix/commands` in a project or its parents (typed at the prompt
//! but not run, since a cloned repository could ship any command).

use super::*;
use std::path::Path;

/// How far up from the active directory `.termix/commands` is looked for.
const SEARCH_DEPTH: usize = 12;
/// Larger files are ignored.
const MAX_FILE_BYTES: u64 = 64 * 1024;
const MAX_COMMANDS: usize = 50;

/// `name = command` lines; comments (#) and invalid lines are skipped.
pub(crate) fn parse_commands(text: &str) -> Vec<(String, String)> {
    let mut commands: Vec<(String, String)> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, command)) = line.split_once('=') else {
            continue;
        };
        let (name, command) = (name.trim(), command.trim());
        let command = command
            .strip_prefix('"')
            .and_then(|inner| inner.strip_suffix('"'))
            .unwrap_or(command);
        if config::valid_command_name(name)
            && !command.is_empty()
            && command.len() <= 1000
            && !command.chars().any(char::is_control)
            && !commands.iter().any(|(known, _)| known == name)
        {
            commands.push((name.to_owned(), command.to_owned()));
        }
        if commands.len() == MAX_COMMANDS {
            break;
        }
    }
    commands
}

/// Commands from the nearest `.termix/commands` above `directory`.
pub(crate) fn project_commands(directory: &Path) -> Vec<(String, String)> {
    for folder in directory.ancestors().take(SEARCH_DEPTH) {
        let file = folder.join(".termix").join("commands");
        let Ok(metadata) = std::fs::metadata(&file) else {
            continue;
        };
        if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
            return Vec::new();
        }
        return std::fs::read_to_string(file)
            .map(|text| parse_commands(&text))
            .unwrap_or_default();
    }
    Vec::new()
}

/// win.run-command('run:…' or 'insert:…'): types the command into the
/// active pane, with Enter only for commands from config.ini.
pub(crate) fn run_favorite(ui: &UiState, target: &str) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let (command, run) = if let Some(command) = target.strip_prefix("run:") {
        (command, true)
    } else if let Some(command) = target.strip_prefix("insert:") {
        (command, false)
    } else {
        return;
    };
    let names = placeholders(command);
    if names.is_empty() {
        send_command(&terminal, command, run);
    } else {
        ask_placeholders(&terminal, command.to_owned(), names, run);
    }
}

fn send_command(terminal: &Terminal, command: &str, run: bool) {
    if run {
        terminal.feed_child(format!("{command}\n").as_bytes());
    } else {
        terminal.feed_child(command.as_bytes());
    }
    terminal.grab_focus();
}

/// The `{name}` fields of a command, each once, in order. Names are
/// letters, digits, `_` and `-`, so `${HOME}` or `{}` stay as they are.
pub(crate) fn placeholders(command: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut rest = command;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            break;
        };
        let name = &after[..end];
        let preceded_by_dollar = rest[..start].ends_with('$');
        let valid = !name.is_empty()
            && name.len() <= 32
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character));
        if valid && !preceded_by_dollar && !names.iter().any(|known| known == name) {
            names.push(name.to_owned());
        }
        rest = &after[end + 1..];
    }
    names
}

/// `command` with each `{name}` replaced by its value; control characters
/// are dropped from values, so a pasted newline cannot run it early.
pub(crate) fn fill_placeholders(command: &str, values: &[(String, String)]) -> String {
    let mut filled = command.to_owned();
    for (name, value) in values {
        let value: String = value
            .chars()
            .filter(|character| !character.is_control())
            .collect();
        filled = filled.replace(&format!("{{{name}}}"), &value);
    }
    filled
}

/// A small form over the pane: one field per placeholder; Enter in any
/// field sends the command, Escape cancels.
fn ask_placeholders(terminal: &Terminal, command: String, names: Vec<String>, run: bool) {
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_parent(terminal);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(terminal.width() / 2, 8, 1, 1)));
    popover.set_position(gtk::PositionType::Bottom);
    let content = GtkBox::new(Orientation::Vertical, 6);
    let title = Label::new(Some(&command));
    title.set_xalign(0.0);
    title.add_css_class("termix-subtitle");
    content.append(&title);
    let grid = gtk::Grid::new();
    grid.set_row_spacing(6);
    grid.set_column_spacing(10);
    let entries: Vec<(String, gtk::Entry)> = names
        .into_iter()
        .enumerate()
        .map(|(row, name)| {
            let label = Label::new(Some(&name));
            label.set_xalign(1.0);
            let entry = gtk::Entry::new();
            entry.set_width_chars(24);
            entry.update_property(&[gtk::accessible::Property::Label(&name)]);
            grid.attach(&label, 0, row as i32, 1, 1);
            grid.attach(&entry, 1, row as i32, 1, 1);
            (name, entry)
        })
        .collect();
    content.append(&grid);
    popover.set_child(Some(&content));

    for (_, entry) in &entries {
        let (entries, popover, terminal, command) = (
            entries.clone(),
            popover.clone(),
            terminal.clone(),
            command.clone(),
        );
        entry.connect_activate(move |_| {
            let values: Vec<(String, String)> = entries
                .iter()
                .map(|(name, entry)| (name.clone(), entry.text().to_string()))
                .collect();
            popover.popdown();
            send_command(&terminal, &fill_placeholders(&command, &values), run);
        });
    }
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
    if let Some((_, first)) = entries.first() {
        first.grab_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_fills_placeholders() {
        assert_eq!(
            placeholders("deploy {env} --tag {tag} && echo {env} ${HOME} {} {a b}"),
            vec!["env", "tag"]
        );
        assert_eq!(
            fill_placeholders(
                "deploy {env} {env}",
                &[("env".to_owned(), "prod\n; reboot".to_owned())]
            ),
            "deploy prod; reboot prod; reboot",
            "control characters are dropped, the rest is the user's own text"
        );
        assert!(placeholders("cargo test").is_empty());
    }

    #[test]
    fn reads_project_commands() {
        let text = "# project commands\nTests = cargo test\nServe = \"npm run dev -- --port 3000\"\n\
                    bad name! = x\nEmpty =\nTests = ignored duplicate\nno equals sign\n";
        assert_eq!(
            parse_commands(text),
            vec![
                ("Tests".to_owned(), "cargo test".to_owned()),
                ("Serve".to_owned(), "npm run dev -- --port 3000".to_owned()),
            ]
        );
    }

    #[test]
    fn random_files_give_only_valid_commands() {
        for input in crate::fuzz::inputs(8, 3000, &["Tests = ", "cargo test", "\n", "#", "\""]) {
            for (name, command) in parse_commands(&input) {
                assert!(config::valid_command_name(&name), "input: {input:?}");
                assert!(!command.chars().any(char::is_control), "input: {input:?}");
            }
        }
    }
}
