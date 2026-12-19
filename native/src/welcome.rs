//! First launch: a short welcome to pick a theme, a font size, and whether to
//! follow the desktop's light/dark style, and to learn the command palette.
//! Shown once, when TermiX starts without a config.ini.

use super::*;

/// The font size at the end of a Pango description ("JetBrains Mono 10" → 10).
fn font_size(font: &str) -> f64 {
    font.rsplit(' ')
        .next()
        .and_then(|size| size.parse().ok())
        .unwrap_or(11.0)
}

fn with_font_size(font: &str, size: f64) -> String {
    let family = match font.rsplit_once(' ') {
        Some((family, last)) if last.parse::<f64>().is_ok() => family,
        _ => font,
    };
    format!("{family} {size:.0}")
}

pub(crate) fn show_welcome(window: &ApplicationWindow, notebook: &Notebook, ui: &UiState) {
    let saved = ui.config.borrow().clone();
    let dialog = gtk::Window::builder()
        .transient_for(window)
        .modal(true)
        .destroy_with_parent(true)
        .title(tr("Welcome to TermiX"))
        .default_width(460)
        .build();
    dialog.add_css_class("termix-preferences");
    let body = GtkBox::new(Orientation::Vertical, 18);
    body.add_css_class("termix-preferences-body");

    let intro = Label::new(Some(tr(
        "A few choices to start; everything can be changed later in Preferences (Ctrl+,).",
    )));
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    body.append(&intro);

    let group = preferences_group();
    let theme_labels = config::Theme::ALL.map(|theme| tr(theme.label()));
    let theme = gtk::DropDown::from_strings(&theme_labels);
    theme.set_selected(
        config::Theme::ALL
            .iter()
            .position(|known| *known == saved.theme)
            .unwrap_or(0) as u32,
    );
    group.append(&preferences_row("Theme", None, &theme));
    let size = gtk::SpinButton::with_range(8.0, 24.0, 1.0);
    size.set_value(font_size(&saved.font));
    group.append(&preferences_row("Font size", None, &size));
    let follow = gtk::Switch::new();
    follow.set_active(saved.follow_system_style);
    group.append(&preferences_row(
        "Match system style",
        Some("Switch themes with the desktop's light/dark mode"),
        &follow,
    ));
    body.append(&group);

    let tips = Label::new(None);
    tips.set_markup(&format!(
        "<b>{}</b>\n{}",
        glib::markup_escape_text(tr("Good to know")),
        glib::markup_escape_text(tr(
            "Ctrl+Shift+P opens the command palette: every action, theme, and profile.\nCtrl+Shift+E and Ctrl+Shift+D split the pane; Alt+arrows move between panes.\nCtrl+Shift+Space picks a URL or path on screen; Ctrl+Alt+R searches your history."
        ))
    ));
    tips.set_wrap(true);
    tips.set_xalign(0.0);
    body.append(&tips);

    let start = Button::with_label(tr("Start"));
    start.add_css_class("suggested-action");
    start.set_halign(gtk::Align::End);
    body.append(&start);
    dialog.set_child(Some(&body));

    let (ui, notebook, dialog_for_start) = (ui.clone(), notebook.clone(), dialog.clone());
    start.connect_clicked(move |_| {
        let mut updated = ui.config.borrow().clone();
        if let Some(chosen) = config::Theme::ALL.get(theme.selected() as usize) {
            updated.theme = *chosen;
        }
        updated.font = with_font_size(&updated.font, size.value());
        updated.follow_system_style = follow.is_active();
        if let Err(error) = updated.save() {
            eprintln!("TermiX: could not save preferences: {error}");
        }
        if let Some(settings) = ui.system_style.as_ref() {
            apply_system_style(&mut updated, settings);
        }
        update_theme(&ui.theme_provider, &updated);
        apply_preferences_to_notebook(&notebook, &updated);
        *ui.config.borrow_mut() = updated;
        dialog_for_start.close();
    });
    dialog.present();
    start.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_the_font_size() {
        assert_eq!(font_size("JetBrains Mono 10"), 10.0);
        assert_eq!(
            with_font_size("JetBrains Mono 10", 14.0),
            "JetBrains Mono 14"
        );
        assert_eq!(with_font_size("Monospace", 12.0), "Monospace 12");
        assert_eq!(font_size("Monospace"), 11.0);
    }
}
