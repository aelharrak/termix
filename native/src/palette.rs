//! Command palette (Ctrl+Shift+P).

use super::*;

/// One command palette row: label, `win.` action, optional action target,
/// and the GTK accelerator from the active shortcut table.
pub(crate) type PaletteEntry = (String, &'static str, Option<String>, Option<String>);

/// Every bindable action with its English label, in menu order.
pub(crate) const ACTION_LABELS: &[(&str, &str)] = &[
    ("New Tab", "new-tab"),
    ("New Window", "new-window"),
    ("Rename Tab", "rename-tab"),
    ("Move Tab to New Window", "move-tab-to-window"),
    ("Close Tab", "close-tab"),
    ("Reopen Closed Tab", "reopen-tab"),
    ("Reopen Closed Pane", "reopen-pane"),
    ("Split Right", "split-right"),
    ("Split Down", "split-down"),
    ("Close Pane", "close-pane"),
    ("Zoom Pane", "zoom-pane"),
    ("Equalize Panes", "equalize-panes"),
    ("Swap Panes", "swap-panes"),
    ("Lock or Unlock Pane", "lock-pane"),
    ("Save Layout…", "save-layout"),
    ("Move Divider Left", "resize-left"),
    ("Move Divider Right", "resize-right"),
    ("Move Divider Up", "resize-up"),
    ("Move Divider Down", "resize-down"),
    ("Broadcast Input to Tab", "broadcast"),
    ("Previous Prompt", "previous-prompt"),
    ("Next Prompt", "next-prompt"),
    ("Search", "search"),
    ("Copy", "copy"),
    ("Copy as HTML", "copy-html"),
    ("Copy Last Output", "copy-last-output"),
    ("Quick Select", "quick-select"),
    ("Search Command History", "search-history"),
    ("Search in All Tabs", "search-all-tabs"),
    ("Record Session", "record-session"),
    ("Pin or Unpin Tab", "pin-tab"),
    ("Tab Overview", "tab-overview"),
    ("Presentation Mode", "presentation-mode"),
    ("Open Scrollback in Editor", "open-scrollback"),
    ("Paste", "paste"),
    ("Select All", "select-all"),
    ("Zoom In", "zoom-in"),
    ("Zoom Out", "zoom-out"),
    ("Reset Zoom", "zoom-reset"),
    ("Preferences", "preferences"),
    ("Command Palette", "command-palette"),
    ("Keyboard Shortcuts", "shortcuts-help"),
    ("About TermiX", "about"),
    ("Focus Tabs and Header", "focus-header"),
];

pub(crate) fn palette_entries(
    settings: &config::AppConfig,
    layouts: &[String],
    project: &[(String, String)],
    directories: &[std::path::PathBuf],
    hosts: &[String],
) -> Vec<PaletteEntry> {
    let mut entries = ACTION_LABELS
        .iter()
        .filter(|(_, action)| *action != "command-palette")
        .copied()
        .map(|(label, action)| {
            (
                tr(label).to_owned(),
                action,
                None,
                accelerator_for(&settings.keybindings, action),
            )
        })
        .collect::<Vec<_>>();
    for (index, color) in TAB_COLORS.iter().enumerate() {
        entries.push((
            tr("Tab Color: {}").replacen("{}", tr(color), 1),
            "tab-color",
            Some(index.to_string()),
            None,
        ));
    }
    entries.push((
        tr("Tab Color: {}").replacen("{}", tr("None"), 1),
        "tab-color",
        Some("none".to_owned()),
        None,
    ));
    for theme in config::Theme::ALL {
        entries.push((
            tr("Theme: {}").replacen("{}", tr(theme.label()), 1),
            "theme",
            Some(theme.name().to_owned()),
            None,
        ));
    }
    for profile in &settings.profiles {
        entries.push((
            tr("Profile: {}").replacen("{}", &profile.name, 1),
            "open-profile",
            Some(profile.name.clone()),
            None,
        ));
    }
    for name in layouts {
        entries.push((
            tr("Layout: {}").replacen("{}", name, 1),
            "open-layout",
            Some(name.clone()),
            None,
        ));
    }
    for directory in directories {
        entries.push((
            tr("Go to: {}").replacen("{}", &display_directory(directory), 1),
            "open-directory",
            Some(directory.to_string_lossy().into_owned()),
            None,
        ));
    }
    for host in hosts {
        entries.push((
            tr("SSH: {}").replacen("{}", host, 1),
            "open-ssh",
            Some(host.clone()),
            None,
        ));
    }
    // The command itself is in the label, so it is seen before it runs.
    for (name, command) in &settings.commands {
        entries.push((
            format!("{}{name} — {command}", tr("Run: ")),
            "run-command",
            Some(format!("run:{command}")),
            None,
        ));
    }
    for (name, command) in project {
        entries.push((
            format!("{}{name} — {command}", tr("Type (project): ")),
            "run-command",
            Some(format!("insert:{command}")),
            None,
        ));
    }
    entries
}

/// "Shift+Ctrl+T" style label for a GTK accelerator; empty when unparsable.
pub(crate) fn accelerator_label(accelerator: &str) -> String {
    gtk::accelerator_parse(accelerator)
        .map(|(key, modifiers)| gtk::accelerator_get_label(key, modifiers).to_string())
        .unwrap_or_default()
}

/// How well `query` matches `label`, ignoring case: 2 when every word of the
/// query appears in it, 1 when its letters appear in order ("spr" finds
/// "Split Right"), None otherwise.
pub(crate) fn palette_score(label: &str, query: &str) -> Option<u8> {
    let (label, query) = (label.to_lowercase(), query.to_lowercase());
    if query.split_whitespace().all(|word| label.contains(word)) {
        return Some(2);
    }
    let mut letters = label.chars();
    query
        .chars()
        .filter(|character| !character.is_whitespace())
        .all(|wanted| letters.any(|character| character == wanted))
        .then_some(1)
}

pub(crate) fn palette_matches(label: &str, query: &str) -> bool {
    palette_score(label, query).is_some()
}

/// Labels of the palette entries run last, most recent first.
const RECENT_ENTRIES: usize = 8;

thread_local! {
    static RECENT: std::cell::RefCell<Vec<String>> = std::cell::RefCell::default();
}

fn remember_entry(label: &str) {
    RECENT.with_borrow_mut(|recent| {
        recent.retain(|known| known != label);
        recent.insert(0, label.to_owned());
        recent.truncate(RECENT_ENTRIES);
    });
}

/// Rank of a recently run entry (0 = last run), or None.
fn recent_rank(label: &str) -> Option<usize> {
    RECENT.with_borrow(|recent| recent.iter().position(|known| known == label))
}

/// Display order: better matches first, then recently run entries, then the
/// usual order.
pub(crate) fn palette_order(
    (first, first_index): (&str, usize),
    (second, second_index): (&str, usize),
    query: &str,
    rank: impl Fn(&str) -> Option<usize>,
) -> std::cmp::Ordering {
    let score = |label| palette_score(label, query).unwrap_or(0);
    score(second)
        .cmp(&score(first))
        .then_with(|| {
            let rank = |label| rank(label).unwrap_or(usize::MAX);
            rank(first).cmp(&rank(second))
        })
        .then(first_index.cmp(&second_index))
}

/// The entry index stored in a row's child (rows move when sorted).
fn entry_index(row: &gtk::ListBoxRow) -> Option<usize> {
    row.child()?.widget_name().parse().ok()
}

/// Ctrl+Shift+P: a searchable list of every window action and theme, recent
/// ones first. Enter runs the first match; Escape or a click outside closes it.
pub(crate) fn show_command_palette(
    window: &ApplicationWindow,
    anchor: &GtkBox,
    settings: &config::AppConfig,
    project: &[(String, String)],
) {
    use std::{cell::RefCell, rc::Rc};

    let entries = Rc::new(palette_entries(
        settings,
        &layout_names(),
        project,
        &recent_directories(PALETTE_ENTRIES),
        &ssh::ssh_hosts(),
    ));
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Bottom);
    popover.set_parent(anchor);
    popover.set_pointing_to(Some(&gdk::Rectangle::new(anchor.width() / 2, 8, 1, 1)));

    let content = GtkBox::new(Orientation::Vertical, 6);
    content.set_size_request(460, -1);
    let entry = gtk::SearchEntry::new();
    entry.update_property(&[gtk::accessible::Property::Label(tr("Command palette"))]);
    entry.set_placeholder_text(Some(tr("Type a command or a theme")));
    content.append(&entry);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_activate_on_single_click(true);
    for (index, (label, _, _, accel)) in entries.iter().enumerate() {
        let row = GtkBox::new(Orientation::Horizontal, 12);
        row.set_widget_name(&index.to_string());
        row.add_css_class("termix-palette-row");
        let name = Label::new(Some(label));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        row.append(&name);
        let shortcut = Label::new(Some(
            &accel.as_deref().map(accelerator_label).unwrap_or_default(),
        ));
        shortcut.add_css_class("termix-subtitle");
        row.append(&shortcut);
        list.append(&row);
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_max_content_height(360);
    scroller.set_propagate_natural_height(true);
    scroller.set_child(Some(&list));
    content.append(&scroller);
    popover.set_child(Some(&content));

    let query = Rc::new(RefCell::new(String::new()));
    {
        let (entries, query) = (entries.clone(), query.clone());
        list.set_filter_func(move |row| {
            entry_index(row)
                .and_then(|index| entries.get(index))
                .is_some_and(|(label, ..)| palette_matches(label, &query.borrow()))
        });
    }
    {
        let (entries, query) = (entries.clone(), query.clone());
        list.set_sort_func(move |first, second| {
            let label = |row| {
                entry_index(row)
                    .and_then(|index| Some((entries.get(index)?.0.as_str(), index)))
                    .unwrap_or(("", usize::MAX))
            };
            palette_order(label(first), label(second), &query.borrow(), recent_rank).into()
        });
    }
    {
        let (list, query) = (list.clone(), query.clone());
        entry.connect_search_changed(move |entry| {
            *query.borrow_mut() = entry.text().to_string();
            list.invalidate_filter();
            list.invalidate_sort();
        });
    }

    let run: Rc<dyn Fn(usize)> = Rc::new({
        let (window, popover, entries) = (window.clone(), popover.clone(), entries.clone());
        move |index| {
            let Some((label, action, target, _)) = entries.get(index) else {
                return;
            };
            remember_entry(label);
            popover.popdown();
            let parameter = target.as_ref().map(|target| target.to_variant());
            gio::prelude::ActionGroupExt::activate_action(&window, action, parameter.as_ref());
        }
    });
    {
        let run = run.clone();
        list.connect_row_activated(move |_, row| {
            if let Some(index) = entry_index(row) {
                run(index);
            }
        });
    }
    {
        let list = list.clone();
        entry.connect_activate(move |_| {
            // The first row shown, in display order.
            let first = (0..)
                .map_while(|position| list.row_at_index(position))
                .find(|row| row.is_child_visible())
                .and_then(|row| entry_index(&row));
            if let Some(index) = first {
                run(index);
            }
        });
    }
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
    entry.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_matches_every_word_in_any_order() {
        assert!(palette_matches("Split Right", "split"));
        assert!(palette_matches("Theme: Tokyo Night", "night tok"));
        assert!(palette_matches("Reopen Closed Tab", ""));
        assert!(!palette_matches("Split Right", "split left"));
        assert!(palette_matches("Split Right", "sprt"), "letters in order");
        assert!(
            !palette_matches("Split Right", "rs"),
            "letters out of order"
        );
        assert!(
            palette_entries(&config::AppConfig::default(), &[], &[], &[], &[])
                .iter()
                .any(|(label, action, target, _)| label == "Theme: Nord"
                    && *action == "theme"
                    && target.as_deref() == Some("nord"))
        );
    }

    #[test]
    fn whole_words_rank_above_letters_and_recent_breaks_ties() {
        use std::cmp::Ordering;
        let never = |_: &str| None;
        // "split" is a whole word of the second label, only letters of the first.
        assert_eq!(
            palette_order(
                ("Swap Panes Left It", 0),
                ("Split Right", 1),
                "split",
                never
            ),
            Ordering::Greater
        );
        // Same score: the recently run entry comes first.
        let recent = |label: &str| (label == "Zoom In").then_some(0);
        assert_eq!(
            palette_order(("New Tab", 0), ("Zoom In", 9), "", recent),
            Ordering::Greater
        );
        assert_eq!(palette_order(("A", 0), ("B", 1), "", never), Ordering::Less);
    }
}
