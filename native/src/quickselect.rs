//! Quick select (Ctrl+Shift+Space): lists the URLs, paths, and Git hashes
//! visible in the active pane, newest first, to copy (Enter), open
//! (Ctrl+Enter), or insert at the prompt (Alt+Enter) without the mouse.

use super::*;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ItemKind {
    Url,
    Path,
    Hash,
}

impl ItemKind {
    fn label(self) -> &'static str {
        match self {
            Self::Url => tr("URL"),
            Self::Path => tr("Path"),
            Self::Hash => tr("Hash"),
        }
    }
}

/// Characters that end a token: spaces, quotes, and brackets around it.
fn is_separator(character: char) -> bool {
    character.is_whitespace() || "\"'`()[]{}<>|,;".contains(character)
}

fn classify(token: &str) -> Option<ItemKind> {
    let lower = token.to_ascii_lowercase();
    if OPENABLE_SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme) && token.len() > scheme.len())
    {
        return Some(ItemKind::Url);
    }
    let is_path = ["/", "~/", "./", "../"]
        .iter()
        .any(|start| token.starts_with(start))
        && token.len() > 1;
    if is_path || parse_file_location(token).is_some() {
        return Some(ItemKind::Path);
    }
    // Abbreviated or full commit hashes; a digit avoids words like "deadbeef"… mostly.
    if (7..=40).contains(&token.len())
        && token.chars().all(|character| character.is_ascii_hexdigit())
        && token.chars().any(|character| character.is_ascii_digit())
        && token
            .chars()
            .any(|character| character.is_ascii_alphabetic())
    {
        return Some(ItemKind::Hash);
    }
    None
}

/// Tokens of `text`, cut on separators but keeping backslash-escaped
/// characters (`ls` prints `My\ Documents` for a directory with a space).
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut characters = text.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if character == '\\' {
            // The escaped character joins the token, even a separator.
            if start.is_none() {
                start = Some(index);
            }
            characters.next();
        } else if is_separator(character) {
            if let Some(begin) = start.take() {
                out.push(&text[begin..index]);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(begin) = start {
        out.push(&text[begin..]);
    }
    out
}

/// `My\ Documents` becomes `My Documents`. A lone trailing backslash stays.
pub(crate) fn unescape(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    let mut characters = token.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            match characters.next() {
                Some(escaped) => out.push(escaped),
                None => out.push('\\'),
            }
        } else {
            out.push(character);
        }
    }
    out
}

/// True when the token ends with an escaped character (`file\.`).
fn ends_with_escape(token: &str) -> bool {
    token.chars().rev().nth(1) == Some('\\')
}

/// Items found in `text`, last occurrence first, without duplicates.
pub(crate) fn quick_select_items(text: &str) -> Vec<(ItemKind, String)> {
    let mut items: Vec<(ItemKind, String)> = Vec::new();
    for token in tokens(text).into_iter().rev() {
        // Sentence punctuation after a URL or path is not part of it, but
        // a punctuation character printed by the shell is escaped, so kept.
        let token = if ends_with_escape(token) {
            token
        } else {
            token.trim_end_matches(['.', ':', '!', '?'])
        };
        if let Some(kind) = classify(token)
            && !items.iter().any(|(_, known)| known == token)
        {
            items.push((kind, token.to_owned()));
        }
    }
    items
}

/// Text of the rows currently on screen.
fn visible_text(terminal: &Terminal) -> String {
    let top = terminal
        .vadjustment()
        .map_or(0.0, |adjustment| adjustment.value()) as i64;
    let bottom = top + terminal.row_count() - 1;
    terminal
        .text_range_format(
            vte::Format::Text,
            top as _,
            0,
            bottom as _,
            terminal.column_count(),
        )
        .0
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Opens a URL in the browser and a path or `file:line` in the editor.
fn open_item(terminal: &Terminal, kind: ItemKind, item: &str) {
    let window = terminal.root().and_downcast::<gtk::Window>();
    let launch = |uri: &str| {
        gtk::UriLauncher::new(uri).launch(window.as_ref(), gio::Cancellable::NONE, |_| {});
    };
    match kind {
        // A file:// link to a program asks first, as with Ctrl+click.
        ItemKind::Url => open_link(terminal, item),
        ItemKind::Path => {
            // The token is shell-escaped on screen (`My\ Documents`); the
            // real path is what the editor or file manager needs.
            let (path, line, column) = match parse_file_location(&unescape(item)) {
                Some(location) => (location.path, location.line, location.column),
                None => (unescape(item), 1, None),
            };
            let path = match path.strip_prefix("~/") {
                Some(rest) => glib::home_dir().join(rest),
                None => terminal_directory(terminal).unwrap_or_default().join(path),
            };
            if !path.is_absolute() {
                return;
            }
            if path.is_file() {
                let editor = window_context(terminal)
                    .map(|context| context.ui.config.borrow().editor.clone())
                    .unwrap_or_default();
                open_in_editor(&path, line, column, &editor);
            } else if path.is_dir() {
                launch(&gio::File::for_path(&path).uri());
            }
        }
        ItemKind::Hash => {}
    }
}

/// How a picker row was chosen: Enter, Ctrl+Enter, or Alt+Enter (a click is Enter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Enter,
    Control,
    Alt,
}

/// A filterable list under the top of `terminal`, in the palette's style.
/// `rows` are (text, kind label); `on_pick` gets the row index and the keys.
pub(crate) fn show_picker(
    terminal: &Terminal,
    name: &'static str,
    placeholder: &'static str,
    rows: Vec<(String, String)>,
    on_pick: impl Fn(usize, Pick) + 'static,
) {
    let rows = Rc::new(rows);
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_parent(terminal);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(terminal.width() / 2, 8, 1, 1)));

    let content = GtkBox::new(Orientation::Vertical, 6);
    content.set_size_request(560, -1);
    let entry = gtk::SearchEntry::new();
    entry.update_property(&[gtk::accessible::Property::Label(tr(name))]);
    entry.set_placeholder_text(Some(tr(placeholder)));
    content.append(&entry);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_activate_on_single_click(true);
    for (text, kind) in rows.iter() {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.add_css_class("termix-palette-row");
        let label = Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_hexpand(true);
        label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        row.append(&label);
        let what = Label::new(Some(kind));
        what.add_css_class("termix-subtitle");
        row.append(&what);
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_max_content_height(400);
    scroller.set_propagate_natural_height(true);
    scroller.set_child(Some(&list));
    content.append(&scroller);
    popover.set_child(Some(&content));

    let query = Rc::new(RefCell::new(String::new()));
    let matches = {
        let query = query.clone();
        move |text: &str| palette_matches(text, &query.borrow())
    };
    {
        let (rows, matches) = (rows.clone(), matches.clone());
        list.set_filter_func(move |row| {
            rows.get(row.index() as usize)
                .is_some_and(|(text, _)| matches(text))
        });
    }
    {
        let (list, query) = (list.clone(), query.clone());
        entry.connect_search_changed(move |entry| {
            *query.borrow_mut() = entry.text().to_string();
            list.invalidate_filter();
        });
    }
    let pick: Rc<dyn Fn(usize, Pick)> = Rc::new({
        let popover = popover.clone();
        move |index, how| {
            popover.popdown();
            on_pick(index, how);
        }
    });
    {
        let pick = pick.clone();
        list.connect_row_activated(move |_, row| pick(row.index() as usize, Pick::Enter));
    }
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(move |_, key, _, modifiers| {
        if !matches!(key, gdk::Key::Return | gdk::Key::KP_Enter) {
            return glib::Propagation::Proceed;
        }
        let how = if modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
            Pick::Control
        } else if modifiers.contains(gdk::ModifierType::ALT_MASK) {
            Pick::Alt
        } else {
            Pick::Enter
        };
        if let Some(index) = rows.iter().position(|(text, _)| matches(text)) {
            pick(index, how);
        }
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
    entry.grab_focus();
}

/// Ctrl+Shift+Space: copy (Enter), open (Ctrl+Enter), or insert (Alt+Enter)
/// a URL, path, or hash from the screen.
pub(crate) fn show_quick_select(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let items = quick_select_items(&visible_text(&terminal));
    if items.is_empty() {
        terminal.error_bell();
        return;
    }
    let rows = items
        .iter()
        .map(|(kind, item)| (item.clone(), kind.label().to_owned()))
        .collect();
    let terminal_for_pick = terminal.clone();
    show_picker(
        &terminal,
        "Quick select",
        "Enter copies · Ctrl+Enter opens · Alt+Enter inserts",
        rows,
        move |index, how| {
            let Some((kind, item)) = items.get(index) else {
                return;
            };
            match how {
                Pick::Enter => {
                    terminal_for_pick.clipboard().set_text(item);
                    announce(&terminal_for_pick, tr("Copied"));
                }
                Pick::Control => open_item(&terminal_for_pick, *kind, item),
                // Through paste, so the text is never run on its own.
                Pick::Alt => terminal_for_pick.paste_text(item),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_screens_give_only_classified_items() {
        let fragments = [
            "https://",
            "http://x.y/",
            "./",
            "~/",
            "/usr/",
            "a.rs:12",
            "3f2a9c1",
            " ",
            "\n",
        ];
        for input in crate::fuzz::inputs(4, 3000, &fragments) {
            for (kind, item) in quick_select_items(&input) {
                assert_eq!(classify(&item), Some(kind), "input: {input:?}");
            }
        }
    }

    #[test]
    fn finds_urls_paths_and_hashes_newest_first() {
        let text = "see https://example.com/a. and (./src/main.rs:12)\n\
                    commit 3f2a9c1 then ~/notes/todo.md, again https://example.com/a";
        assert_eq!(
            quick_select_items(text),
            vec![
                (ItemKind::Url, "https://example.com/a".to_owned()),
                (ItemKind::Path, "~/notes/todo.md".to_owned()),
                (ItemKind::Hash, "3f2a9c1".to_owned()),
                (ItemKind::Path, "./src/main.rs:12".to_owned()),
            ]
        );
    }

    #[test]
    fn ignores_plain_words_and_numbers() {
        assert!(quick_select_items("hello 1234567 facade / ok").is_empty());
    }

    #[test]
    fn escaped_spaces_stay_in_the_token() {
        assert_eq!(
            quick_select_items("report /data/My\\ Reports/q3.csv done"),
            vec![(ItemKind::Path, "/data/My\\ Reports/q3.csv".to_owned())]
        );
        // Printed punctuation is escaped, so kept; sentence punctuation is not.
        assert_eq!(
            quick_select_items("/data/my\\ file\\. and /data/my\\ file."),
            vec![
                (ItemKind::Path, "/data/my\\ file".to_owned()),
                (ItemKind::Path, "/data/my\\ file\\.".to_owned()),
            ]
        );
    }

    #[test]
    fn unescape_restores_escaped_characters() {
        assert_eq!(unescape("/data/My\\ Reports"), "/data/My Reports");
        assert_eq!(unescape("a\\\\b"), "a\\b");
        assert_eq!(unescape("trailing\\"), "trailing\\");
        assert_eq!(unescape("/plain/path"), "/plain/path");
    }
}
