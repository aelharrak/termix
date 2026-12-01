//! Named layouts: a tab's splits and pane directories saved under
//! `$XDG_CONFIG_HOME/termix/layouts/NAME.layout` (session format) and opened
//! again from the command palette ("Layout: NAME").

use super::*;
use std::{fs, io, path::PathBuf};

const EXTENSION: &str = "layout";

fn layouts_directory() -> PathBuf {
    config::AppConfig::path()
        .parent()
        .map(|directory| directory.join("layouts"))
        .unwrap_or_default()
}

/// Letters, digits, spaces, '-', '_', and '.', not starting with '.'.
pub(crate) fn valid_layout_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || " -_.".contains(character))
}

/// Saved layout names, sorted.
pub(crate) fn layout_names() -> Vec<String> {
    let mut names = fs::read_dir(layouts_directory())
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let path = entry.path();
                    (path.extension()? == EXTENSION)
                        .then(|| path.file_stem()?.to_str().map(str::to_owned))?
                })
                .filter(|name| valid_layout_name(name))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn save_layout(name: &str, node: session::Node) -> io::Result<()> {
    let directory = layouts_directory();
    fs::create_dir_all(&directory)?;
    let text = session::serialize(&session::Session {
        tabs: vec![node],
        ..session::Session::default()
    });
    let path = directory.join(format!("{name}.{EXTENSION}"));
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(temporary, path)
}

fn load_layout(name: &str) -> Option<session::Node> {
    if !valid_layout_name(name) {
        return None;
    }
    let path = layouts_directory().join(format!("{name}.{EXTENSION}"));
    session::parse(&fs::read_to_string(path).ok()?)?
        .tabs
        .into_iter()
        .next()
}

/// win.open-layout('NAME'): a new tab with the saved splits and directories.
pub(crate) fn open_layout(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState, name: &str) {
    match load_layout(name) {
        Some(node) => restore_tab(notebook, tabs, ui, &node),
        None => eprintln!("TermiX: no layout named {name:?}"),
    }
}

/// Save Layout: asks for a name under the current tab, then saves its splits.
pub(crate) fn save_current_layout(notebook: &Notebook, ui: &UiState) {
    let Some(page) = current_page_widget(notebook) else {
        return;
    };
    let Some(anchor) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| *tab_page == page)
        .map(|(_, tab)| tab.root.clone())
    else {
        return;
    };
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_parent(&anchor);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(tr("Layout name")));
    entry.update_property(&[gtk::accessible::Property::Label(tr("Layout name"))]);
    entry.set_width_chars(28);
    popover.set_child(Some(&entry));
    let popover_for_entry = popover.clone();
    entry.connect_activate(move |entry| {
        let name = entry.text().trim().to_owned();
        if !valid_layout_name(&name) {
            entry.add_css_class("error");
            entry.error_bell();
            return;
        }
        if let Some(node) = capture_node(&page) {
            match save_layout(&name, node) {
                Ok(()) => announce(entry, tr("Layout saved")),
                Err(error) => eprintln!("TermiX: could not save the layout: {error}"),
            }
        }
        popover_for_entry.popdown();
    });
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
    fn layout_names_cannot_leave_the_directory() {
        assert!(valid_layout_name("work 2"));
        assert!(valid_layout_name("api_server-v1.2"));
        assert!(!valid_layout_name(""));
        assert!(!valid_layout_name("../x"));
        assert!(!valid_layout_name("a/b"));
        assert!(!valid_layout_name(".hidden"));
    }
}
