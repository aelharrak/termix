//! config.ini: live reload when the file changes, and a banner for lines
//! that were ignored.

use super::*;

/// How many ignored lines the banner lists before "…and N more".
const LISTED_WARNINGS: usize = 3;

/// Shows (or hides, when there are none) the ignored-lines banner.
pub(crate) fn show_config_warnings(ui: &UiState, warnings: &[String]) {
    let (banner, message) = &ui.config_banner;
    if warnings.is_empty() {
        banner.set_visible(false);
        return;
    }
    let mut text = format!(
        "config.ini: {} — {}",
        ntr("{} line ignored", "{} lines ignored", warnings.len()),
        warnings
            .iter()
            .take(LISTED_WARNINGS)
            .cloned()
            .collect::<Vec<_>>()
            .join("; ")
    );
    if warnings.len() > LISTED_WARNINGS {
        text.push_str(&format!(
            "; {}",
            ntr(
                "…and {} more",
                "…and {} more",
                warnings.len() - LISTED_WARNINGS
            )
        ));
    }
    message.set_text(&text);
    banner.set_visible(true);
}

/// Watches config.ini (including atomic saves, which replace the file) and
/// re-applies it a moment after it changes.
pub(crate) fn watch_config_file(ui: &UiState, notebook: &Notebook) {
    let file = gio::File::for_path(config::AppConfig::path());
    let monitor =
        match file.monitor_file(gio::FileMonitorFlags::WATCH_MOVES, gio::Cancellable::NONE) {
            Ok(monitor) => monitor,
            Err(error) => {
                eprintln!("TermiX: config.ini changes will need a restart: {error}");
                return;
            }
        };
    let pending = std::rc::Rc::new(std::cell::Cell::new(false));
    let (ui_for_reload, notebook) = (ui.clone(), notebook.clone());
    monitor.connect_changed(move |_, _, _, event| {
        use gio::FileMonitorEvent as Event;
        if !matches!(
            event,
            Event::ChangesDoneHint
                | Event::Created
                | Event::MovedIn
                | Event::Renamed
                | Event::Changed
        ) || pending.replace(true)
        {
            return;
        }
        // Editors write in several steps: reload once, after they settle.
        let (ui, notebook, pending) = (ui_for_reload.clone(), notebook.clone(), pending.clone());
        glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
            pending.set(false);
            reload_config(&ui, &notebook);
        });
    });
    *ui.config_monitor.borrow_mut() = Some(monitor);
}

/// Re-reads config.ini and applies what changed: theme, terminal settings,
/// and shortcuts. Ignored lines are reported in the banner.
pub(crate) fn reload_config(ui: &UiState, notebook: &Notebook) {
    let (mut updated, warnings) = config::AppConfig::load_with_warnings();
    if let Some(settings) = ui.system_style.as_ref() {
        apply_system_style(&mut updated, settings);
    }
    show_config_warnings(ui, &warnings);
    if updated == *ui.config.borrow() {
        return;
    }
    update_theme(&ui.theme_provider, &updated);
    apply_preferences_to_notebook(notebook, &updated);
    *ui.shortcuts.borrow_mut() = build_shortcut_table(&updated.keybindings);
    *ui.config.borrow_mut() = updated;
}
