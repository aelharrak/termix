//! Building blocks of the Preferences window: sections, groups, rows,
//! theme swatches, and the search that filters them.

use super::*;

pub(crate) fn theme_swatch(theme: config::Theme, custom: &config::Palette) -> gtk::ToggleButton {
    let palette = theme.palette(custom);
    let ansi = theme.ansi(custom);
    let preview = Label::new(None);
    preview.set_xalign(0.0);
    preview.set_yalign(0.0);
    preview.set_markup(&format!(
        "<span foreground=\"{}\">❯</span><span foreground=\"{}\"> ls</span>\n<span foreground=\"{}\">●</span> <span foreground=\"{}\">●</span> <span foreground=\"{}\">●</span> <span foreground=\"{}\">●</span>",
        palette.accent, palette.foreground, ansi.red, ansi.green, ansi.yellow, ansi.blue
    ));
    preview.add_css_class("termix-swatch-preview");
    preview.add_css_class(&format!("swatch-{}", theme.name()));

    let content = GtkBox::new(Orientation::Vertical, 6);
    content.append(&preview);
    let name = Label::new(Some(theme.label()));
    name.set_xalign(0.0);
    content.append(&name);

    let button = gtk::ToggleButton::new();
    button.set_child(Some(&content));
    button.add_css_class("termix-swatch");
    button
}

/// Text of every label under `widget`, lowercased, for searching.
pub(crate) fn label_text(widget: &gtk::Widget) -> String {
    let mut text = widget
        .downcast_ref::<Label>()
        .map(|label| label.text().to_lowercase())
        .unwrap_or_default();
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        text.push(' ');
        text.push_str(&label_text(&current));
    }
    text
}

/// Shows the rows (`termix-row`) whose text contains `query` and the sections
/// holding them; a section whose title matches stays whole. Empty shows all.
pub(crate) fn filter_preferences(body: &GtkBox, query: &str) {
    fn rows(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
        if widget.has_css_class("termix-row") {
            found.push(widget.clone());
            return;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            rows(&current, found);
        }
    }
    let mut section = body.first_child();
    while let Some(current) = section {
        section = current.next_sibling();
        let heading = current
            .first_child()
            .map(|heading| label_text(&heading))
            .unwrap_or_default();
        let whole = query.is_empty() || heading.contains(query);
        let mut found = Vec::new();
        rows(&current, &mut found);
        let mut any = false;
        for row in &found {
            let shown = whole || label_text(row).contains(query);
            row.set_visible(shown);
            any |= shown;
        }
        // Sections without rows (swatches, colors) count as their title.
        current.set_visible(whole || any);
    }
}

pub(crate) fn preferences_section(title: &'static str, child: &impl IsA<gtk::Widget>) -> GtkBox {
    let section = GtkBox::new(Orientation::Vertical, 10);
    let heading = Label::new(Some(tr(title)));
    heading.set_xalign(0.0);
    heading.add_css_class("termix-section-title");
    section.append(&heading);
    section.append(child);
    section
}

pub(crate) fn preferences_group() -> GtkBox {
    let group = GtkBox::new(Orientation::Vertical, 0);
    group.add_css_class("termix-group");
    group.set_overflow(gtk::Overflow::Hidden);
    group
}

pub(crate) fn preferences_row(
    title: &'static str,
    subtitle: Option<&'static str>,
    control: &impl IsA<gtk::Widget>,
) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 16);
    row.add_css_class("termix-row");
    let text = GtkBox::new(Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let title = Label::new(Some(tr(title)));
    title.set_xalign(0.0);
    text.append(&title);
    if let Some(subtitle) = subtitle {
        let subtitle = Label::new(Some(tr(subtitle)));
        subtitle.set_xalign(0.0);
        subtitle.add_css_class("termix-subtitle");
        text.append(&subtitle);
    }
    row.append(&text);
    control.as_ref().set_valign(gtk::Align::Center);
    row.append(control);
    row
}
