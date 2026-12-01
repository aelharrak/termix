//! Preferences: export the whole config.ini, or import one (applied by the
//! config.ini watcher as soon as it is saved).

use super::*;
use std::{cell::RefCell, rc::Rc};

/// Export… and Import… for config.ini. An import closes `dialog` as saved
/// (`committed`), so closing does not restore the previous settings.
pub(crate) fn settings_file_section(dialog: &gtk::Window, committed: &Rc<RefCell<bool>>) -> GtkBox {
    let settings_file = GtkBox::new(Orientation::Horizontal, 8);
    let export_settings = Button::with_label(tr("Export Settings…"));
    let import_settings = Button::with_label(tr("Import Settings…"));
    settings_file.append(&export_settings);
    settings_file.append(&import_settings);
    let settings_message = Label::new(None);
    settings_message.set_xalign(0.0);
    settings_message.set_wrap(true);
    settings_message.add_css_class("termix-subtitle");
    let settings_box = GtkBox::new(Orientation::Vertical, 8);
    settings_box.append(&settings_file);
    settings_box.append(&settings_message);
    {
        let (dialog, message) = (dialog.clone(), settings_message.clone());
        export_settings.connect_clicked(move |_| {
            let file_dialog = gtk::FileDialog::new();
            file_dialog.set_initial_name(Some("termix-config.ini"));
            let message = message.clone();
            file_dialog.save(Some(&dialog), gio::Cancellable::NONE, move |file| {
                let Ok(file) = file else {
                    return;
                };
                let result = std::fs::read(config::AppConfig::path())
                    .map_err(|error| error.to_string())
                    .and_then(|text| {
                        file.replace_contents(
                            &text,
                            None,
                            false,
                            gio::FileCreateFlags::PRIVATE,
                            gio::Cancellable::NONE,
                        )
                        .map(|_| ())
                        .map_err(|error| error.to_string())
                    });
                message.set_text(&match result {
                    Ok(()) => tr("Settings exported.").to_owned(),
                    Err(error) => format!("{}: {error}", tr("Could not export the settings")),
                });
            });
        });
    }
    {
        let (dialog, message, committed) =
            (dialog.clone(), settings_message.clone(), committed.clone());
        import_settings.connect_clicked(move |_| {
            let (message, dialog_for_import, committed) =
                (message.clone(), dialog.clone(), committed.clone());
            gtk::FileDialog::new().open(Some(&dialog), gio::Cancellable::NONE, move |file| {
                let Ok(file) = file else {
                    return;
                };
                let Ok((bytes, _)) = file.load_contents(gio::Cancellable::NONE) else {
                    message.set_text(tr("Could not read this file."));
                    return;
                };
                let (imported, warnings) =
                    config::AppConfig::parse_with_warnings(&String::from_utf8_lossy(&bytes));
                if let Err(error) = imported.save() {
                    message.set_text(&format!("{}: {error}", tr("Could not save preferences")));
                    return;
                }
                if !warnings.is_empty() {
                    eprintln!(
                        "TermiX: imported settings, ignored lines: {}",
                        warnings.join("; ")
                    );
                }
                // config.ini changed: the file watcher applies it everywhere.
                *committed.borrow_mut() = true;
                dialog_for_import.close();
            });
        });
    }
    settings_box
}
