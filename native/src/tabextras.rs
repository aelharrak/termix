//! Pinned tabs, tab colors, and the tab overview.

use super::*;

/// Tab colors offered in the palette; theme.rs styles `termix-color-0` to `-7`.
pub(crate) const TAB_COLORS: [&str; 8] = [
    "Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Pink",
];

fn current_header_tab(notebook: &Notebook, ui: &UiState) -> Option<(gtk::Widget, HeaderTab)> {
    let page = current_page_widget(notebook)?;
    ui.header_tabs
        .borrow()
        .iter()
        .find(|(known, _)| *known == page)
        .cloned()
}

pub(crate) fn is_pinned(ui: &UiState, page: &gtk::Widget) -> bool {
    ui.header_tabs
        .borrow()
        .iter()
        .any(|(known, tab)| known == page && tab.root.has_css_class("pinned"))
}

/// Pins or unpins the tab of `page`: a pinned tab sits left of unpinned
/// ones and has no close button.
fn set_pinned(
    notebook: &Notebook,
    ui: &UiState,
    page: &gtk::Widget,
    tab: &HeaderTab,
    pinned: bool,
) {
    if pinned {
        tab.root.add_css_class("pinned");
    } else {
        tab.root.remove_css_class("pinned");
    }
    // The close button is the last child of the header tab.
    if let Some(close) = tab.root.last_child() {
        close.set_visible(!pinned);
    }
    let pinned_before = (0..notebook.n_pages())
        .filter_map(|index| notebook.nth_page(Some(index)))
        .filter(|other| other != page && is_pinned(ui, other))
        .count() as u32;
    move_tab(notebook, ui, page, pinned_before);
}

/// Pin Tab: Close Tab leaves a pinned tab alone until it is unpinned (its
/// shell exiting still closes it).
pub(crate) fn toggle_pin_current_tab(notebook: &Notebook, ui: &UiState) {
    let Some((page, tab)) = current_header_tab(notebook, ui) else {
        return;
    };
    let pinned = !tab.root.has_css_class("pinned");
    set_pinned(notebook, ui, &page, &tab, pinned);
    announce(
        &tab.root,
        tr(if pinned { "Tab pinned" } else { "Tab unpinned" }),
    );
}

/// The color index of a header tab, from its `termix-color-N` class.
fn tab_color(tab: &HeaderTab) -> Option<u8> {
    (0..TAB_COLORS.len() as u8)
        .find(|index| tab.root.has_css_class(&format!("termix-color-{index}")))
}

/// What the session keeps of the tab of `page`.
pub(crate) fn tab_meta(ui: &UiState, page: &gtk::Widget) -> session::TabMeta {
    ui.header_tabs
        .borrow()
        .iter()
        .find(|(known, _)| known == page)
        .map(|(_, tab)| session::TabMeta {
            title: tab.custom_title.borrow().clone(),
            pinned: tab.root.has_css_class("pinned"),
            color: tab_color(tab),
        })
        .unwrap_or_default()
}

/// Restores a saved tab's name, pin, and color.
pub(crate) fn apply_tab_meta(
    notebook: &Notebook,
    ui: &UiState,
    page: &gtk::Widget,
    meta: &session::TabMeta,
) {
    let Some(tab) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(known, _)| known == page)
        .map(|(_, tab)| tab.clone())
    else {
        return;
    };
    if let Some(title) = &meta.title {
        *tab.custom_title.borrow_mut() = Some(title.clone());
        tab.title.set_text(title);
    }
    if let Some(color) = meta.color {
        tab.root.add_css_class(&format!("termix-color-{color}"));
    }
    if meta.pinned {
        set_pinned(notebook, ui, page, &tab, true);
    }
}

/// win.tab-color('0'…'7' or 'none'): a colored line under the current tab.
pub(crate) fn set_current_tab_color(notebook: &Notebook, ui: &UiState, color: &str) {
    let Some((_, tab)) = current_header_tab(notebook, ui) else {
        return;
    };
    for index in 0..TAB_COLORS.len() {
        tab.root.remove_css_class(&format!("termix-color-{index}"));
    }
    if let Ok(index) = color.parse::<usize>()
        && index < TAB_COLORS.len()
    {
        tab.root.add_css_class(&format!("termix-color-{index}"));
    }
}

/// The last non-empty lines on screen in `terminal`.
fn last_lines(terminal: &Terminal, count: usize) -> String {
    let (_, cursor_row) = terminal.cursor_position();
    let first = (cursor_row - terminal.row_count()).max(0);
    let text = terminal
        .text_range_format(
            vte::Format::Text,
            first,
            0,
            cursor_row,
            terminal.column_count(),
        )
        .0
        .map(|text| text.to_string())
        .unwrap_or_default();
    let lines = text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

/// Tab Overview: every tab of the window as a card with its last lines;
/// clicking a card switches to that tab.
pub(crate) fn show_tab_overview(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_has_arrow(false);
    popover.set_parent(&ui.tab_strip);
    let grid = gtk::FlowBox::new();
    grid.set_max_children_per_line(3);
    grid.set_selection_mode(gtk::SelectionMode::None);
    grid.set_column_spacing(8);
    grid.set_row_spacing(8);
    for (page, slot) in tabs.borrow().iter() {
        let title = ui
            .header_tabs
            .borrow()
            .iter()
            .find(|(known, _)| known == page)
            .map(|(_, tab)| tab.title.text().to_string())
            .unwrap_or_default();
        let preview = slot
            .borrow()
            .as_ref()
            .and_then(glib::WeakRef::upgrade)
            .map(|terminal| last_lines(&terminal, 6))
            .unwrap_or_default();
        let card = GtkBox::new(Orientation::Vertical, 4);
        let heading = Label::new(Some(&title));
        heading.set_xalign(0.0);
        heading.add_css_class("termix-section-title");
        heading.set_ellipsize(gtk::pango::EllipsizeMode::Start);
        let lines = Label::new(Some(&preview));
        lines.set_xalign(0.0);
        lines.set_yalign(0.0);
        lines.add_css_class("termix-overview-lines");
        lines.set_ellipsize(gtk::pango::EllipsizeMode::End);
        lines.set_size_request(240, 110);
        card.append(&heading);
        card.append(&lines);
        let button = Button::new();
        button.set_child(Some(&card));
        button.add_css_class("termix-overview-card");
        button.update_property(&[gtk::accessible::Property::Label(&title)]);
        let (notebook, page, popover) = (notebook.clone(), page.clone(), popover.clone());
        button.connect_clicked(move |_| {
            if let Some(index) = notebook.page_num(&page) {
                notebook.set_current_page(Some(index));
            }
            popover.popdown();
        });
        grid.insert(&button, -1);
    }
    popover.set_child(Some(&grid));
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    popover.popup();
}
