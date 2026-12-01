//! Preferences sections for keyboard shortcuts and profiles, so neither
//! needs hand-editing `config.ini`.

use super::*;
use std::{cell::RefCell, rc::Rc};

/// Shortcut overrides being edited: (action, accelerator), as in `[keybindings]`.
pub(crate) type EditedShortcuts = Rc<RefCell<Vec<(String, String)>>>;

fn shortcut_text(overrides: &[(String, String)], action: &str) -> String {
    accelerator_for(overrides, action)
        .map(|accelerator| accelerator_label(&accelerator))
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| tr("None").to_owned())
}

/// One row per action: click the shortcut, then press the new keys.
/// Escape cancels; Backspace restores the default.
pub(crate) fn shortcuts_section(saved: &config::AppConfig) -> (gtk::Widget, EditedShortcuts) {
    let edited: EditedShortcuts = Rc::new(RefCell::new(saved.keybindings.clone()));
    let group = preferences_group();
    for (label, action) in ACTION_LABELS
        .iter()
        .filter(|(_, action)| BINDABLE_ACTIONS.contains(action))
    {
        let button = Button::with_label(&shortcut_text(&edited.borrow(), action));
        button.add_css_class("termix-shortcut");
        button.set_tooltip_text(Some(tr(
            "Click, then press the new shortcut (Backspace: default, Escape: cancel)",
        )));
        let capturing = Rc::new(std::cell::Cell::new(false));
        {
            let capturing = capturing.clone();
            button.connect_clicked(move |button| {
                capturing.set(true);
                button.set_label(tr("Press keys…"));
            });
        }
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (edited, button_for_keys) = (edited.clone(), button.clone());
        let action = *action;
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            if !capturing.get() {
                return glib::Propagation::Proceed;
            }
            let modifiers = modifiers & gtk::accelerator_get_default_mod_mask();
            match key {
                gdk::Key::Shift_L
                | gdk::Key::Shift_R
                | gdk::Key::Control_L
                | gdk::Key::Control_R
                | gdk::Key::Alt_L
                | gdk::Key::Alt_R
                | gdk::Key::Super_L
                | gdk::Key::Super_R
                | gdk::Key::Meta_L
                | gdk::Key::Meta_R => return glib::Propagation::Stop,
                gdk::Key::Escape if modifiers.is_empty() => {}
                gdk::Key::BackSpace if modifiers.is_empty() => {
                    edited.borrow_mut().retain(|(name, _)| name != action);
                }
                _ => {
                    let accelerator = gtk::accelerator_name(key, modifiers).to_string();
                    let mut edited = edited.borrow_mut();
                    edited.retain(|(name, _)| name != action);
                    edited.push((action.to_owned(), accelerator));
                }
            }
            capturing.set(false);
            button_for_keys.set_label(&shortcut_text(&edited.borrow(), action));
            glib::Propagation::Stop
        });
        button.add_controller(keys);
        group.append(&preferences_row(label, None, &button));
    }
    let expander = gtk::Expander::new(Some(tr("Show all shortcuts")));
    expander.set_child(Some(&group));
    (expander.upcast(), edited)
}

/// Reads the profile rows; Err carries a user-facing message.
pub(crate) type CollectProfiles = Rc<dyn Fn() -> Result<Vec<config::Profile>, String>>;

/// Name, command, directory, and color entries for one profile.
type ProfileRow = (GtkBox, [gtk::Entry; 4], gtk::CheckButton);

fn profile_row(rows: &Rc<RefCell<Vec<ProfileRow>>>, list: &GtkBox, profile: &config::Profile) {
    let row = GtkBox::new(Orientation::Horizontal, 6);
    row.add_css_class("termix-row");
    let entry = |text: &str, placeholder: &'static str, chars: i32| {
        let entry = gtk::Entry::new();
        entry.set_text(text);
        entry.set_placeholder_text(Some(tr(placeholder)));
        entry.update_property(&[gtk::accessible::Property::Label(tr(placeholder))]);
        entry.set_width_chars(chars);
        entry
    };
    let entries = [
        entry(&profile.name, "Name", 8),
        entry(&profile.command, "Command", 14),
        entry(&profile.directory, "Directory", 10),
        entry(&profile.color, "#RRGGBB", 8),
    ];
    entries[1].set_hexpand(true);
    for entry in &entries {
        row.append(entry);
    }
    let sensitive = gtk::CheckButton::with_label(tr("Sensitive"));
    sensitive.set_active(profile.sensitive);
    sensitive.set_tooltip_text(Some(tr(
        "Red frame; confirm before pasting or broadcasting into the tab",
    )));
    row.append(&sensitive);
    let remove = Button::from_icon_name("termix-close-symbolic");
    remove.add_css_class("flat");
    remove.set_tooltip_text(Some(tr("Remove profile")));
    remove.update_property(&[gtk::accessible::Property::Label(tr("Remove profile"))]);
    row.append(&remove);
    list.append(&row);
    rows.borrow_mut().push((row.clone(), entries, sensitive));
    let (rows_for_remove, list) = (rows.clone(), list.clone());
    remove.connect_clicked(move |_| {
        list.remove(&row);
        rows_for_remove
            .borrow_mut()
            .retain(|(known, ..)| *known != row);
    });
}

/// Profile editor: one row per `[profile.NAME]`, plus Add Profile.
pub(crate) fn profiles_section(saved: &config::AppConfig) -> (gtk::Widget, CollectProfiles) {
    let rows: Rc<RefCell<Vec<ProfileRow>>> = Rc::default();
    let content = GtkBox::new(Orientation::Vertical, 6);
    let list = preferences_group();
    for profile in &saved.profiles {
        profile_row(&rows, &list, profile);
    }
    content.append(&list);
    let add = Button::with_label(tr("Add Profile"));
    add.set_halign(gtk::Align::Start);
    {
        let (rows, list) = (rows.clone(), list.clone());
        add.connect_clicked(move |_| {
            profile_row(&rows, &list, &config::Profile::default());
            if let Some((_, entries, _)) = rows.borrow().last() {
                entries[0].grab_focus();
            }
        });
    }
    content.append(&add);
    let collect: CollectProfiles = Rc::new(move || {
        let mut profiles: Vec<config::Profile> = Vec::new();
        for (_, entries, sensitive) in rows.borrow().iter() {
            let [name, command, directory, color] = entries
                .each_ref()
                .map(|entry| entry.text().trim().to_owned());
            if [&name, &command, &directory, &color]
                .iter()
                .all(|value| value.is_empty())
            {
                continue;
            }
            if !config::valid_profile_name(&name) {
                return Err(tr("Profile names use letters, digits, '-' and '_'.").to_owned());
            }
            if profiles.iter().any(|profile| profile.name == name) {
                return Err(tr("Two profiles have the same name: {}").replacen("{}", &name, 1));
            }
            if !color.is_empty() && !config::valid_color(&color) {
                return Err(tr("Theme colors must use the #RRGGBB format.").to_owned());
            }
            if [&command, &directory]
                .iter()
                .any(|value| value.chars().any(char::is_control) || value.len() > 200)
            {
                return Err(
                    tr("Profile commands and directories must be one short line.").to_owned(),
                );
            }
            profiles.push(config::Profile {
                name,
                command,
                directory,
                color,
                sensitive: sensitive.is_active(),
            });
        }
        Ok(profiles)
    });
    (content.upcast(), collect)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bindable_action_has_a_label() {
        for action in BINDABLE_ACTIONS {
            assert!(
                ACTION_LABELS.iter().any(|(_, known)| known == action),
                "no label for {action}"
            );
        }
    }
}
