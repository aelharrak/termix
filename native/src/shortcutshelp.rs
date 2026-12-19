//! Keyboard Shortcuts (Ctrl+?): every action with the shortcut in use
//! (including [keybindings] overrides), plus the fixed ones, filterable.

use super::*;
use std::{cell::RefCell, rc::Rc};

/// Shortcuts that are not window actions, so they cannot be rebound.
const FIXED: [(&str, &str); 4] = [
    ("Previous or next tab", "Ctrl+Page Up / Ctrl+Page Down"),
    (
        "Move the tab left or right",
        "Ctrl+Shift+Page Up / Ctrl+Shift+Page Down",
    ),
    ("Move between panes", "Alt+←/→/↑/↓"),
    ("Open a link or file:line", "Ctrl+click"),
];

/// (action label, shortcut label) for every action, translated, in menu
/// order. `key_label` turns a GTK accelerator into text (accelerator_label).
pub(crate) fn shortcut_rows(
    overrides: &[(String, String)],
    key_label: impl Fn(&str) -> String,
) -> Vec<(String, String)> {
    ACTION_LABELS
        .iter()
        .map(|(label, action)| {
            let shortcut = accelerator_for(overrides, action)
                .map(|accelerator| key_label(&accelerator))
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| "—".to_owned());
            (tr(label).to_owned(), shortcut)
        })
        .chain(
            FIXED
                .iter()
                .map(|(label, shortcut)| (tr(label).to_owned(), (*shortcut).to_owned())),
        )
        .collect()
}

pub(crate) fn show_shortcuts_help(window: &ApplicationWindow, ui: &UiState) {
    let rows = Rc::new(shortcut_rows(
        &ui.config.borrow().keybindings,
        accelerator_label,
    ));
    let dialog = gtk::Window::builder()
        .transient_for(window)
        .title(tr("Keyboard Shortcuts"))
        .default_width(520)
        .default_height(600)
        .build();
    dialog.add_css_class("termix-preferences");
    let header = HeaderBar::new();
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(tr("Filter shortcuts")));
    search.update_property(&[gtk::accessible::Property::Label(tr("Filter shortcuts"))]);
    header.set_title_widget(Some(&search));
    dialog.set_titlebar(Some(&header));

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("termix-group");
    for (label, shortcut) in rows.iter() {
        let row = GtkBox::new(Orientation::Horizontal, 16);
        row.add_css_class("termix-row");
        let name = Label::new(Some(label));
        name.set_xalign(0.0);
        name.set_hexpand(true);
        let keys = Label::new(Some(shortcut));
        keys.add_css_class("termix-subtitle");
        row.append(&name);
        row.append(&keys);
        list.append(&row);
    }
    let query = Rc::new(RefCell::new(String::new()));
    {
        let (rows, query) = (rows.clone(), query.clone());
        list.set_filter_func(move |row| {
            rows.get(row.index() as usize)
                .is_some_and(|(label, shortcut)| {
                    palette_matches(&format!("{label} {shortcut}"), &query.borrow())
                })
        });
    }
    {
        let list = list.clone();
        search.connect_search_changed(move |search| {
            *query.borrow_mut() = search.text().to_string();
            list.invalidate_filter();
        });
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_child(Some(&list));
    scroller.set_margin_top(12);
    scroller.set_margin_bottom(12);
    scroller.set_margin_start(12);
    scroller.set_margin_end(12);
    dialog.set_child(Some(&scroller));
    // Escape closes it, like the palette.
    let keys = gtk::EventControllerKey::new();
    let dialog_for_keys = dialog.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            dialog_for_keys.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.add_controller(keys);
    dialog.present();
    search.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_every_action_with_its_shortcut() {
        let overrides = vec![("new-tab".to_owned(), "<Control>t".to_owned())];
        // GTK's accelerator_label needs a display; the raw accelerator stands in.
        let rows = shortcut_rows(&overrides, str::to_owned);
        assert_eq!(rows.len(), ACTION_LABELS.len() + FIXED.len());
        assert!(
            rows.contains(&("New Tab".to_owned(), "<Control>t".to_owned())),
            "overrides win"
        );
        assert!(
            rows.iter()
                .any(|(label, keys)| label == "Split Right" && keys == "<Control><Shift>e"),
            "defaults otherwise"
        );
        assert!(
            rows.iter()
                .any(|(label, keys)| label == "Move between panes" && keys.contains("Alt"))
        );
    }
}
