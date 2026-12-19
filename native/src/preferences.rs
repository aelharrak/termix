//! Preferences dialog.

use super::*;

/// Preferences dialog: theme swatches, custom palette, and appearance rows.
/// Theme and appearance changes preview live; Cancel restores the saved config.
pub(crate) fn show_preferences(window: &ApplicationWindow, notebook: &Notebook, ui: &UiState) {
    use std::{cell::RefCell, rc::Rc};

    let saved = ui.config.borrow().clone();
    let dialog = gtk::Window::builder()
        .transient_for(window)
        .modal(true)
        .title(tr("Preferences"))
        .default_width(640)
        .default_height(640)
        .build();
    dialog.add_css_class("termix-preferences");

    let header = HeaderBar::new();
    header.set_show_title_buttons(false);
    let cancel = Button::with_label(tr("Cancel"));
    let save = Button::with_label(tr("Save"));
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);
    dialog.set_titlebar(Some(&header));

    let body = GtkBox::new(Orientation::Vertical, 24);
    body.add_css_class("termix-preferences-body");
    // Search: keeps only the rows (and sections) whose text matches.
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(tr("Search preferences")));
    search.update_property(&[gtk::accessible::Property::Label(tr("Search preferences"))]);
    search.set_width_chars(24);
    header.set_title_widget(Some(&search));
    {
        let body = body.clone();
        search.connect_search_changed(move |search| {
            filter_preferences(&body, &search.text().to_lowercase());
        });
    }
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hscrollbar_policy(gtk::PolicyType::Never);
    scroller.set_child(Some(&body));
    dialog.set_child(Some(&scroller));

    // Theme swatches.
    let swatches = gtk::Grid::new();
    swatches.set_column_spacing(10);
    swatches.set_row_spacing(10);
    swatches.set_column_homogeneous(true);
    let mut theme_buttons: Vec<(config::Theme, gtk::ToggleButton)> = Vec::new();
    for (index, theme) in config::Theme::ALL.into_iter().enumerate() {
        let button = theme_swatch(theme, &saved.custom_palette);
        if let Some((_, first)) = theme_buttons.first() {
            button.set_group(Some(first));
        }
        button.set_active(theme == saved.theme);
        swatches.attach(&button, (index % 4) as i32, (index / 4) as i32, 1, 1);
        theme_buttons.push((theme, button));
    }
    body.append(&preferences_section("Theme", &swatches));

    // Custom palette.
    let palette = saved.theme.palette(&saved.custom_palette);
    let palette_group = preferences_group();
    let mut color_buttons = Vec::new();
    for (title, value) in [
        ("Background", &palette.background),
        ("Foreground", &palette.foreground),
        ("Accent", &palette.accent),
        ("Surface", &palette.surface),
        ("Border", &palette.border),
    ] {
        let button = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
        button.set_rgba(&color_from_hex(value, 1.0));
        let hex = Label::new(Some(&value.to_ascii_uppercase()));
        hex.add_css_class("termix-hex");
        let hex_for_change = hex.clone();
        button.connect_rgba_notify(move |button| {
            hex_for_change.set_text(&hex_from_rgba(&button.rgba()).to_ascii_uppercase());
        });
        let control = GtkBox::new(Orientation::Horizontal, 8);
        control.append(&button);
        control.append(&hex);
        palette_group.append(&preferences_row(title, None, &control));
        color_buttons.push(button);
    }
    body.append(&preferences_section("Custom palette", &palette_group));

    // The 16 terminal colors (used by the Custom theme), starting from the
    // colors in use now.
    let ansi_grid = gtk::Grid::new();
    ansi_grid.set_column_spacing(6);
    ansi_grid.set_row_spacing(6);
    let ansi_edited = Rc::new(std::cell::Cell::new(false));
    let ansi_buttons = terminal_palette(&saved)
        .iter()
        .enumerate()
        .map(|(index, color)| {
            let button = gtk::ColorDialogButton::new(Some(gtk::ColorDialog::new()));
            button.set_rgba(&color_from_hex(color, 1.0));
            let name = tr("Color {}").replacen("{}", &index.to_string(), 1);
            button.set_tooltip_text(Some(&name));
            button.update_property(&[gtk::accessible::Property::Label(&name)]);
            let edited = ansi_edited.clone();
            button.connect_rgba_notify(move |_| edited.set(true));
            ansi_grid.attach(&button, (index % 8) as i32, (index / 8) as i32, 1, 1);
            button
        })
        .collect::<Vec<_>>();
    let ansi_hint = Label::new(Some(tr(
        "Normal colors on the first row, bright on the second; used by the Custom theme.",
    )));
    ansi_hint.set_xalign(0.0);
    ansi_hint.set_wrap(true);
    ansi_hint.add_css_class("termix-subtitle");
    let ansi_box = GtkBox::new(Orientation::Vertical, 8);
    ansi_box.append(&ansi_grid);
    ansi_box.append(&ansi_hint);
    body.append(&preferences_section("Terminal colors", &ansi_box));

    let palette_message = Label::new(None);
    palette_message.set_xalign(0.0);
    palette_message.add_css_class("termix-error");
    body.append(&palette_io_row(
        dialog.upcast_ref(),
        color_buttons.clone(),
        ansi_buttons.clone(),
        &palette_message,
    ));
    body.append(&palette_message);

    // Appearance.
    let appearance = preferences_group();
    let font = gtk::FontDialogButton::new(Some(gtk::FontDialog::new()));
    font.set_font_desc(&gtk::pango::FontDescription::from_string(&saved.font));
    appearance.append(&preferences_row(
        "Font family",
        Some("Used for terminal content"),
        &font,
    ));

    let scrollback = gtk::SpinButton::with_range(100.0, 1_000_000.0, 100.0);
    scrollback.set_digits(0);
    scrollback.set_value(saved.scrollback_lines as f64);
    appearance.append(&preferences_row(
        "Scrollback lines",
        Some("100 – 1,000,000"),
        &scrollback,
    ));

    let transparency = gtk::Scale::with_range(Orientation::Horizontal, 0.0, 0.45, 0.01);
    transparency.set_draw_value(true);
    transparency.set_value_pos(gtk::PositionType::Left);
    transparency.set_format_value_func(|_, value| format!("{:.0} %", value * 100.0));
    transparency.set_size_request(220, -1);
    transparency.set_value(saved.transparency as f64);
    appearance.append(&preferences_row(
        "Background transparency",
        None,
        &transparency,
    ));

    let radius = gtk::Scale::with_range(Orientation::Horizontal, 0.0, 16.0, 1.0);
    radius.set_draw_value(true);
    radius.set_value_pos(gtk::PositionType::Left);
    radius.set_digits(0);
    radius.set_format_value_func(|_, value| format!("{value:.0} px"));
    radius.set_size_request(220, -1);
    radius.set_value(saved.border_radius as f64);
    appearance.append(&preferences_row("Corner radius", None, &radius));

    let interface_scale = gtk::Scale::with_range(Orientation::Horizontal, 0.75, 2.0, 0.05);
    interface_scale.set_draw_value(true);
    interface_scale.set_value_pos(gtk::PositionType::Left);
    interface_scale.set_format_value_func(|_, value| format!("{:.0} %", value * 100.0));
    interface_scale.set_size_request(220, -1);
    interface_scale.set_value(saved.interface_scale as f64);
    appearance.append(&preferences_row("Interface size", None, &interface_scale));

    let ligatures = gtk::Switch::new();
    ligatures.set_active(saved.ligatures);
    ligatures.set_valign(gtk::Align::Center);
    appearance.append(&preferences_row(
        "Font ligatures",
        Some("Render => != -> as glyphs"),
        &ligatures,
    ));
    let follow_system = gtk::Switch::new();
    follow_system.set_active(saved.follow_system_style);
    appearance.append(&preferences_row(
        "Match system style",
        Some("Switch themes with the desktop's light/dark mode"),
        &follow_system,
    ));
    let theme_labels = config::Theme::ALL.map(|theme| tr(theme.label()));
    let theme_dropdown = |selected: config::Theme| {
        let dropdown = gtk::DropDown::from_strings(&theme_labels);
        dropdown.set_selected(
            config::Theme::ALL
                .iter()
                .position(|theme| *theme == selected)
                .unwrap_or(0) as u32,
        );
        dropdown
    };
    let light_theme = theme_dropdown(saved.light_theme);
    appearance.append(&preferences_row("Light theme", None, &light_theme));
    let dark_theme = theme_dropdown(saved.dark_theme);
    appearance.append(&preferences_row("Dark theme", None, &dark_theme));
    body.append(&preferences_section("Appearance", &appearance));

    // Behavior.
    let behavior = preferences_group();
    let cursor_labels = config::CursorShape::ALL.map(|shape| tr(shape.label()));
    let cursor_shape = gtk::DropDown::from_strings(&cursor_labels);
    cursor_shape.set_selected(
        config::CursorShape::ALL
            .iter()
            .position(|shape| *shape == saved.cursor_shape)
            .unwrap_or(0) as u32,
    );
    behavior.append(&preferences_row("Cursor shape", None, &cursor_shape));
    let switch = |active: bool| {
        let switch = gtk::Switch::new();
        switch.set_active(active);
        switch
    };
    let cursor_blink = switch(saved.cursor_blink);
    behavior.append(&preferences_row("Blinking cursor", None, &cursor_blink));
    let copy_on_select = switch(saved.copy_on_select);
    behavior.append(&preferences_row(
        "Copy on select",
        Some("Selected text goes to the clipboard"),
        &copy_on_select,
    ));
    let restore_session = switch(saved.restore_session);
    behavior.append(&preferences_row(
        "Restore session",
        Some("Reopen tabs, splits, and directories at launch"),
        &restore_session,
    ));
    let confirm_close = switch(saved.confirm_close);
    behavior.append(&preferences_row(
        "Confirm before closing",
        Some("When a program still runs in the pane, tab, or window"),
        &confirm_close,
    ));
    let visual_bell = switch(saved.visual_bell);
    behavior.append(&preferences_row(
        "Visual bell",
        Some("Flash the pane instead of a sound"),
        &visual_bell,
    ));
    let status_items = GtkBox::new(Orientation::Horizontal, 8);
    let status_checks = config::STATUS_ITEMS
        .iter()
        .map(|item| {
            let label = match *item {
                "directory" => tr("Directory"),
                "git" => tr("Git"),
                "command" => tr("Last command"),
                "encoding" => tr("Encoding"),
                "shell" => tr("Shell"),
                _ => tr("Size"),
            };
            let check = gtk::CheckButton::with_label(label);
            check.set_active(
                saved
                    .status_bar
                    .split_whitespace()
                    .any(|shown| shown == *item),
            );
            status_items.append(&check);
            (*item, check)
        })
        .collect::<Vec<_>>();
    behavior.append(&preferences_row("Status bar", None, &status_items));
    let alert_pattern = gtk::Entry::new();
    alert_pattern.set_text(&saved.alert_pattern);
    alert_pattern.set_placeholder_text(Some("error|FAILED"));
    alert_pattern.set_width_chars(18);
    alert_pattern.update_property(&[gtk::accessible::Property::Label(tr("Alert pattern"))]);
    behavior.append(&preferences_row(
        "Alert pattern",
        Some("Regular expression; a match in a hidden pane marks its tab and notifies"),
        &alert_pattern,
    ));
    body.append(&preferences_section("Behavior", &behavior));

    let (shortcuts_editor, edited_shortcuts) = shortcuts_section(&saved);
    body.append(&preferences_section(
        "Keyboard shortcuts",
        &shortcuts_editor,
    ));
    let (profiles_editor, collect_profiles) = profiles_section(&saved);
    body.append(&preferences_section("Profiles", &profiles_editor));

    // The whole config.ini, to move settings to another computer.
    let committed = Rc::new(RefCell::new(false));
    body.append(&preferences_section(
        "Settings file",
        &settings_file_section(&dialog, &committed),
    ));

    let error = Label::new(None);
    error.set_xalign(0.0);
    error.set_wrap(true);
    error.add_css_class("termix-error");
    body.append(&error);

    // Reads every control into a config; Err carries a user-facing message.
    let collect: Rc<dyn Fn() -> Result<config::AppConfig, String>> = Rc::new({
        let saved = saved.clone();
        let theme_buttons = theme_buttons.clone();
        let font = font.clone();
        let scrollback = scrollback.clone();
        let transparency = transparency.clone();
        let radius = radius.clone();
        let interface_scale = interface_scale.clone();
        let ligatures = ligatures.clone();
        let follow_system = follow_system.clone();
        let light_theme = light_theme.clone();
        let dark_theme = dark_theme.clone();
        let cursor_shape = cursor_shape.clone();
        let cursor_blink = cursor_blink.clone();
        let copy_on_select = copy_on_select.clone();
        let restore_session = restore_session.clone();
        let confirm_close = confirm_close.clone();
        let alert_pattern = alert_pattern.clone();
        let visual_bell = visual_bell.clone();
        let status_checks = status_checks.clone();
        let (ansi_buttons, ansi_edited) = (ansi_buttons.clone(), ansi_edited.clone());
        let palette_message = palette_message.clone();
        let edited_shortcuts = edited_shortcuts.clone();
        let collect_profiles = collect_profiles.clone();
        move || {
            let mut updated = saved.clone();
            if let Some((theme, _)) = theme_buttons.iter().find(|(_, button)| button.is_active()) {
                updated.theme = *theme;
            }
            let font_value = font
                .font_desc()
                .map(|description| description.to_str().to_string())
                .unwrap_or_default();
            if !config::valid_font(&font_value) {
                return Err(tr("Choose a valid font family and size.").to_owned());
            }
            let colors = color_buttons
                .iter()
                .map(|button| hex_from_rgba(&button.rgba()))
                .collect::<Vec<_>>();
            if colors.iter().any(|color| !config::valid_color(color)) {
                return Err(tr("Theme colors must use the #RRGGBB format.").to_owned());
            }
            updated.font = font_value;
            updated.scrollback_lines = scrollback.value_as_int() as i64;
            updated.transparency = transparency.value() as f32;
            updated.border_radius = radius.value() as u8;
            updated.interface_scale = ((interface_scale.value() * 100.0).round() / 100.0) as f32;
            updated.ligatures = ligatures.is_active();
            updated.follow_system_style = follow_system.is_active();
            let theme_at = |dropdown: &gtk::DropDown| {
                config::Theme::ALL
                    .get(dropdown.selected() as usize)
                    .copied()
                    .unwrap_or_default()
            };
            updated.light_theme = theme_at(&light_theme);
            updated.dark_theme = theme_at(&dark_theme);
            updated.cursor_shape = config::CursorShape::ALL
                .get(cursor_shape.selected() as usize)
                .copied()
                .unwrap_or_default();
            updated.cursor_blink = cursor_blink.is_active();
            updated.copy_on_select = copy_on_select.is_active();
            updated.restore_session = restore_session.is_active();
            updated.confirm_close = confirm_close.is_active();
            updated.visual_bell = visual_bell.is_active();
            let pattern = alert_pattern.text().trim().to_owned();
            if pattern.len() > 200 || !valid_alert_pattern(&pattern) {
                return Err(tr("The alert pattern is not a valid regular expression.").to_owned());
            }
            updated.alert_pattern = pattern;
            updated.status_bar = status_checks
                .iter()
                .filter(|(_, check)| check.is_active())
                .map(|(item, _)| *item)
                .collect::<Vec<_>>()
                .join(" ");
            if ansi_edited.get() {
                updated.custom_ansi =
                    std::array::from_fn(|index| hex_from_rgba(&ansi_buttons[index].rgba()));
            }
            updated.keybindings = edited_shortcuts.borrow().clone();
            updated.profiles = collect_profiles()?;
            updated.custom_palette = config::Palette {
                background: colors[0].clone(),
                foreground: colors[1].clone(),
                accent: colors[2].clone(),
                surface: colors[3].clone(),
                border: colors[4].clone(),
            };
            // A warning, not an error: the user may want a low-contrast look.
            let palette = updated.theme.palette(&updated.custom_palette);
            let ratio = contrast_ratio(&palette.foreground, &palette.background);
            palette_message.set_text(&if ratio < 4.5 {
                tr("Low text contrast ({}:1); 4.5:1 or more is easier to read.").replacen(
                    "{}",
                    &format!("{ratio:.1}"),
                    1,
                )
            } else {
                String::new()
            });
            Ok(updated)
        }
    });

    let apply = {
        let ui = ui.clone();
        let notebook = notebook.clone();
        move |config: &config::AppConfig| {
            update_theme(&ui.theme_provider, config);
            apply_preferences_to_notebook(&notebook, config);
        }
    };

    // Live preview when a swatch or appearance control changes.
    let preview: Rc<dyn Fn()> = Rc::new({
        let collect = collect.clone();
        let apply = apply.clone();
        move || {
            if let Ok(config) = collect() {
                apply(&config);
            }
        }
    });
    for (_, button) in &theme_buttons {
        let preview = preview.clone();
        button.connect_toggled(move |button| {
            if button.is_active() {
                preview();
            }
        });
    }
    let preview_for_transparency = preview.clone();
    transparency.connect_value_changed(move |_| preview_for_transparency());
    let preview_for_scale = preview.clone();
    interface_scale.connect_value_changed(move |_| preview_for_scale());
    let preview_for_radius = preview.clone();
    radius.connect_value_changed(move |_| preview_for_radius());

    let committed_for_close = committed.clone();
    let apply_for_close = apply.clone();
    dialog.connect_close_request(move |_| {
        if !*committed_for_close.borrow() {
            apply_for_close(&saved);
        }
        glib::Propagation::Proceed
    });

    let dialog_for_cancel = dialog.clone();
    cancel.connect_clicked(move |_| dialog_for_cancel.close());

    let ui_for_save = ui.clone();
    let dialog_for_save = dialog.clone();
    save.connect_clicked(move |_| {
        let updated = match collect() {
            Ok(updated) => updated,
            Err(message) => {
                error.set_text(&message);
                return;
            }
        };
        if let Err(save_error) = updated.save() {
            error.set_text(&format!(
                "{}: {save_error}",
                tr("Could not save preferences")
            ));
            return;
        }
        let mut updated = updated;
        if let Some(settings) = ui_for_save.system_style.as_ref() {
            apply_system_style(&mut updated, settings);
        }
        apply(&updated);
        *ui_for_save.shortcuts.borrow_mut() = build_shortcut_table(&updated.keybindings);
        *ui_for_save.config.borrow_mut() = updated;
        *committed.borrow_mut() = true;
        dialog_for_save.close();
    });
    dialog.present();
}
