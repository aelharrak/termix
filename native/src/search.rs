use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
};

use gtk::{gdk, glib, prelude::*};
use vte::{Regex, Terminal, prelude::*};

use crate::{ntr, tr};

const MAX_HISTORY: usize = 100;

const PANEL_WIDTH: i32 = 330;

/// Floating search panel anchored to the top-right corner of the terminal pane.
pub fn show_search(terminal: &Terminal) -> gtk::Popover {
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-search");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_parent(terminal);
    let anchor_x = (terminal.width() - 10 - PANEL_WIDTH / 2).max(terminal.width() / 2);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(anchor_x, 6, 1, 1)));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.set_size_request(PANEL_WIDTH, -1);
    popover.set_child(Some(&content));

    let query_row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    let query = gtk::Entry::new();
    query.update_property(&[gtk::accessible::Property::Label(tr("Search the terminal"))]);
    query.set_placeholder_text(Some(tr("Find text or a regular expression")));
    query.set_hexpand(true);
    query.set_margin_end(4);
    query.set_primary_icon_name(Some("termix-search-symbolic"));
    query.set_secondary_icon_name(Some("termix-down-symbolic"));
    query.set_secondary_icon_tooltip_text(Some(tr("Recent searches")));
    query_row.append(&query);
    let icon_button = |icon: &str, tooltip: &'static str| {
        let tooltip = tr(tooltip);
        let button = gtk::Button::from_icon_name(icon);
        button.set_tooltip_text(Some(tooltip));
        button.update_property(&[gtk::accessible::Property::Label(tooltip)]);
        button.add_css_class("flat");
        button.add_css_class("termix-icon-button");
        query_row.append(&button);
        button
    };
    let previous = icon_button("termix-up-symbolic", "Previous match");
    let next = icon_button("termix-down-symbolic", "Next match");
    let close = icon_button("termix-close-symbolic", "Close search");
    content.append(&query_row);

    let options = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let regex = gtk::ToggleButton::with_label(tr(".* Regex"));
    regex.add_css_class("termix-toggle");
    let case_sensitive = gtk::ToggleButton::with_label(tr("Aa Match case"));
    case_sensitive.add_css_class("termix-toggle");
    options.append(&regex);
    options.append(&case_sensitive);
    let message = gtk::Label::new(None);
    message.set_xalign(1.0);
    message.set_hexpand(true);
    message.add_css_class("termix-search-count");
    options.append(&message);
    content.append(&options);

    let history_entries = std::rc::Rc::new(load_history());
    let recent = gtk::Box::new(gtk::Orientation::Vertical, 0);
    recent.add_css_class("termix-recent");
    let recent_title = gtk::Label::new(Some(tr("RECENT SEARCHES")));
    recent_title.set_xalign(0.0);
    recent_title.add_css_class("termix-recent-title");
    recent.append(&recent_title);
    let recent_list = gtk::ListBox::new();
    recent_list.set_selection_mode(gtk::SelectionMode::Single);
    recent_list.set_activate_on_single_click(true);
    recent_list.add_css_class("termix-recent");
    for entry in history_entries.iter() {
        let label = gtk::Label::new(Some(entry));
        label.set_xalign(0.0);
        label.set_ellipsize(gtk::pango::EllipsizeMode::End);
        recent_list.append(&label);
    }
    if history_entries.is_empty() {
        let empty = gtk::Label::new(Some(tr("No recent searches")));
        empty.set_xalign(0.0);
        empty.add_css_class("termix-search-count");
        recent.append(&empty);
    }
    recent.append(&recent_list);
    let revealer = gtk::Revealer::new();
    revealer.set_child(Some(&recent));
    content.append(&revealer);

    terminal.search_set_wrap_around(true);

    let revealer_for_icon = revealer.clone();
    query.connect_icon_press(move |_, position| {
        if position == gtk::EntryIconPosition::Secondary {
            revealer_for_icon.set_reveal_child(!revealer_for_icon.reveals_child());
        }
    });

    let query_for_history = query.clone();
    let revealer_for_history = revealer.clone();
    let terminal_for_history = terminal.clone();
    let regex_for_history = regex.clone();
    let case_for_history = case_sensitive.clone();
    let message_for_history = message.clone();
    let history_for_rows = history_entries.clone();
    recent_list.connect_row_activated(move |_, row| {
        if let Some(value) = history_for_rows.get(row.index() as usize) {
            query_for_history.set_text(value);
            revealer_for_history.set_reveal_child(false);
            search(
                &terminal_for_history,
                &query_for_history,
                &regex_for_history,
                &case_for_history,
                &message_for_history,
                false,
            );
        }
    });

    // Keyboard navigation in the recent searches list: Up/Down move the
    // selection, Enter activates it. The controller is on the query entry
    // so it works regardless of focus within the popover.
    let list_controller = gtk::EventControllerKey::new();
    let list_for_key = recent_list.clone();
    let query_for_key = query.clone();
    let terminal_for_key = terminal.clone();
    let regex_for_key = regex.clone();
    let case_for_key = case_sensitive.clone();
    let message_for_key = message.clone();
    let revealer_for_key = revealer.clone();
    let history_for_key = history_entries.clone();
    list_controller.connect_key_pressed(move |_, key, _, _| {
        if !revealer_for_key.reveals_child() {
            return glib::Propagation::Proceed;
        }
        let current = list_for_key.selected_row();
        let count = history_for_key.len() as i32;
        if count == 0 {
            return glib::Propagation::Proceed;
        }
        let next = match key {
            gdk::Key::Down => Some((current.map_or(0, |r| r.index()) + 1).min(count - 1)),
            gdk::Key::Up => Some((current.map_or(0, |r| r.index()) - 1).max(0)),
            gdk::Key::Return => {
                if let Some(row) = current {
                    row.activate();
                }
                return glib::Propagation::Stop;
            }
            _ => return glib::Propagation::Proceed,
        };
        if let Some(next) = next
            && let Some(row) = list_for_key.row_at_index(next)
        {
            list_for_key.select_row(Some(&row));
            if let Some(value) = history_for_key.get(next as usize) {
                query_for_key.set_text(value);
                revealer_for_key.set_reveal_child(false);
                search(
                    &terminal_for_key,
                    &query_for_key,
                    &regex_for_key,
                    &case_for_key,
                    &message_for_key,
                    false,
                );
            }
        }
        glib::Propagation::Stop
    });
    query.add_controller(list_controller);

    let terminal_for_activate = terminal.clone();
    let regex_for_activate = regex.clone();
    let case_for_activate = case_sensitive.clone();
    let message_for_activate = message.clone();
    let query_for_activate = query.clone();
    query.connect_activate(move |_| {
        search(
            &terminal_for_activate,
            &query_for_activate,
            &regex_for_activate,
            &case_for_activate,
            &message_for_activate,
            false,
        );
    });

    // The count follows the query and the options while typing, a moment
    // after the last change (counting reads the whole scrollback).
    let recount: std::rc::Rc<dyn Fn()> = std::rc::Rc::new({
        let (terminal, query, regex, case_sensitive, message) = (
            terminal.clone(),
            query.clone(),
            regex.clone(),
            case_sensitive.clone(),
            message.clone(),
        );
        let pending = std::rc::Rc::new(std::cell::Cell::new(None::<glib::SourceId>));
        move || {
            if let Some(source) = pending.take() {
                source.remove();
            }
            let (terminal, query, regex, case_sensitive, message, pending_for_run) = (
                terminal.clone(),
                query.clone(),
                regex.clone(),
                case_sensitive.clone(),
                message.clone(),
                pending.clone(),
            );
            pending.set(Some(glib::timeout_add_local_once(
                std::time::Duration::from_millis(200),
                move || {
                    pending_for_run.set(None);
                    show_count(&terminal, &query, &regex, &case_sensitive, &message);
                },
            )));
        }
    });
    {
        let recount = recount.clone();
        query.connect_changed(move |_| recount());
    }
    for toggle in [&regex, &case_sensitive] {
        let recount = recount.clone();
        toggle.connect_toggled(move |_| recount());
    }

    connect_search_button(
        &previous,
        terminal,
        &query,
        &regex,
        &case_sensitive,
        &message,
        true,
    );
    connect_search_button(
        &next,
        terminal,
        &query,
        &regex,
        &case_sensitive,
        &message,
        false,
    );

    let popover_for_close = popover.clone();
    close.connect_clicked(move |_| popover_for_close.popdown());

    let terminal_for_closed = terminal.downgrade();
    popover.connect_closed(move |popover| {
        let popover = popover.clone();
        let terminal = terminal_for_closed.clone();
        // Unparent after GTK finishes the close transition.
        glib::idle_add_local_once(move || {
            popover.unparent();
            if let Some(terminal) = terminal.upgrade() {
                terminal.grab_focus();
            }
        });
    });

    popover.popup();
    query.grab_focus();
    popover
}

fn connect_search_button(
    button: &gtk::Button,
    terminal: &Terminal,
    query: &gtk::Entry,
    regex: &gtk::ToggleButton,
    case_sensitive: &gtk::ToggleButton,
    message: &gtk::Label,
    backwards: bool,
) {
    let terminal = terminal.clone();
    let query = query.clone();
    let regex = regex.clone();
    let case_sensitive = case_sensitive.clone();
    let message = message.clone();
    button.connect_clicked(move |_| {
        search(
            &terminal,
            &query,
            &regex,
            &case_sensitive,
            &message,
            backwards,
        );
    });
}

fn search(
    terminal: &Terminal,
    query: &gtk::Entry,
    regex_mode: &gtk::ToggleButton,
    case_sensitive: &gtk::ToggleButton,
    message: &gtk::Label,
    backwards: bool,
) {
    let value = query.text().trim().to_owned();
    if value.is_empty() {
        message.set_text(tr("Enter text to search."));
        return;
    }

    let pattern = search_pattern(&value, regex_mode);
    // VTE rejects search regexes compiled without PCRE2 MULTILINE.
    let flags = if case_sensitive.is_active() {
        crate::PCRE2_MULTILINE
    } else {
        crate::PCRE2_MULTILINE | crate::PCRE2_CASELESS
    };
    let compiled = match Regex::for_search(&pattern, flags) {
        Ok(regex) => regex,
        Err(error) => {
            message.set_text(&format!("{}: {error}", tr("Invalid search pattern")));
            return;
        }
    };
    terminal.search_set_regex(Some(&compiled), 0);
    remember(&value);
    if backwards {
        terminal.search_find_previous();
    } else {
        terminal.search_find_next();
    }
    // VTE finds matches but does not count them: count in the whole
    // scrollback with the same pattern and options.
    message.set_text(&count_message(count_matches(
        &buffer_text(terminal),
        &pattern,
        !case_sensitive.is_active(),
    )));
}

/// The search pattern for the query: escaped unless Regex is on.
fn search_pattern(value: &str, regex_mode: &gtk::ToggleButton) -> String {
    if regex_mode.is_active() {
        value.to_owned()
    } else {
        glib::Regex::escape_string(value).to_string()
    }
}

/// "12 matches" for the current query, without moving the selection.
fn show_count(
    terminal: &Terminal,
    query: &gtk::Entry,
    regex_mode: &gtk::ToggleButton,
    case_sensitive: &gtk::ToggleButton,
    message: &gtk::Label,
) {
    let value = query.text().trim().to_owned();
    if value.is_empty() {
        message.set_text("");
        return;
    }
    let pattern = search_pattern(&value, regex_mode);
    message.set_text(&count_message(count_matches(
        &buffer_text(terminal),
        &pattern,
        !case_sensitive.is_active(),
    )));
}

/// What the panel says for a count: "12 matches", "No match found.", or
/// nothing while a regular expression is still incomplete.
fn count_message(count: Option<usize>) -> String {
    match count {
        None => String::new(),
        Some(0) => tr("No match found.").to_owned(),
        Some(count) if count >= MAX_COUNTED => {
            tr("More than {} matches").replacen("{}", &MAX_COUNTED.to_string(), 1)
        }
        Some(count) => ntr("{} match", "{} matches", count),
    }
}

/// Counting stops here, so a huge scrollback cannot freeze the window.
const MAX_COUNTED: usize = 10_000;

/// Everything in the terminal: scrollback and screen.
fn buffer_text(terminal: &Terminal) -> String {
    let (first, last) = terminal
        .vadjustment()
        .map_or((0, terminal.row_count()), |adjustment| {
            (adjustment.lower() as i64, adjustment.upper() as i64)
        });
    terminal
        .text_range_format(
            vte::Format::Text,
            first as _,
            0,
            (last - 1).max(first) as _,
            terminal.column_count(),
        )
        .0
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Matches of `pattern` in `text` (up to MAX_COUNTED), or None when the
/// pattern does not compile.
pub(crate) fn count_matches(text: &str, pattern: &str, caseless: bool) -> Option<usize> {
    let mut flags = glib::RegexCompileFlags::MULTILINE;
    if caseless {
        flags |= glib::RegexCompileFlags::CASELESS;
    }
    let regex = glib::Regex::new(pattern, flags, glib::RegexMatchFlags::DEFAULT)
        .ok()
        .flatten()?;
    let text = glib::GString::from(text);
    let Ok(found) = regex.match_(text.as_gstr(), glib::RegexMatchFlags::NOTEMPTY) else {
        return Some(0);
    };
    let mut count = 0;
    while found.matches() && count < MAX_COUNTED {
        count += 1;
        if !matches!(found.next(), Ok(true)) {
            break;
        }
    }
    Some(count)
}

fn history_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("termix").join("search-history"))
}

fn load_history() -> Vec<String> {
    let Some(path) = history_path() else {
        return Vec::new();
    };
    fs::read_to_string(path)
        .map(|contents| {
            contents
                .lines()
                .rev()
                .take(MAX_HISTORY)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn remember(query: &str) {
    let Some(path) = history_path() else {
        return;
    };
    let mut history = load_history();
    history.retain(|item| item != query);
    history.insert(0, query.to_owned());
    history.truncate(MAX_HISTORY);

    let Some(parent) = path.parent() else {
        return;
    };
    if let Err(error) = fs::create_dir_all(parent) {
        eprintln!("TermiX: could not create search history directory: {error}");
        return;
    }

    let temporary = path.with_extension("tmp");
    let result = (|| {
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?;
        for item in history.iter().rev() {
            writeln!(file, "{item}")?;
        }
        file.sync_all()?;
        fs::rename(&temporary, &path)
    })();
    if let Err(error) = result {
        eprintln!("TermiX: could not save search history: {error}");
        let _ = fs::remove_file(temporary);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_matches_like_the_search() {
        let text = "cat README.\nREADME.ar.md README.de.md\nreadme\n";
        let literal = glib::Regex::escape_string("README").to_string();
        assert_eq!(
            count_matches(text, &literal, false),
            Some(3),
            "case sensitive"
        );
        assert_eq!(
            count_matches(text, &literal, true),
            Some(4),
            "ignoring case"
        );
        assert_eq!(
            count_matches(text, r"README\.\w\w\.md", false),
            Some(2),
            "regex"
        );
        assert_eq!(count_matches(text, "absent", true), Some(0));
        assert_eq!(count_matches(text, "(", false), None, "invalid pattern");
        // Empty matches are skipped, so this cannot loop forever.
        assert_eq!(count_matches(text, "x*", false), Some(0));
    }

    #[test]
    fn says_how_many_matches() {
        assert_eq!(count_message(Some(1)), "1 match");
        assert_eq!(count_message(Some(12)), "12 matches");
        assert_eq!(count_message(Some(0)), "No match found.");
        assert_eq!(
            count_message(None),
            "",
            "an incomplete regex says nothing yet"
        );
        assert_eq!(count_message(Some(MAX_COUNTED)), "More than 10000 matches");
    }
}
