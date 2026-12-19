//! Header tabs: creation, profiles, drag, session capture and restore.

use super::*;

/// New tab in the active pane's directory.
pub(crate) fn add_terminal_tab(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    add_terminal_tab_at(notebook, tabs, ui, active_working_directory(ui), None);
}

/// New tab in `directory` (None: the launch directory) that types `command`
/// into its shell once started.
pub(crate) fn add_terminal_tab_at(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    directory: Option<std::path::PathBuf>,
    command: Option<String>,
) {
    let page = new_tab_page();
    let page_widget = page.clone().upcast::<gtk::Widget>();
    let tab_slot: TabSlot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let terminal = create_terminal(&page_widget, tab_slot.clone(), ui, directory, command);
    page.append(&terminal);
    register_tab(notebook, tabs, ui, &page, tab_slot, &terminal);
}

/// Opens a tab from a `[profile.NAME]`: its directory (`~` allowed), its
/// command typed into the new shell, and its color on the header tab.
pub(crate) fn open_profile(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState, name: &str) {
    let Some(profile) = ui
        .config
        .borrow()
        .profiles
        .iter()
        .find(|profile| profile.name == name)
        .cloned()
    else {
        return;
    };
    let directory = match profile.directory.strip_prefix('~') {
        Some(rest) => Some(glib::home_dir().join(rest.trim_start_matches('/'))),
        None if !profile.directory.is_empty() => Some(std::path::PathBuf::from(&profile.directory)),
        None => None,
    }
    .filter(|directory| directory.is_dir())
    .or_else(|| active_working_directory(ui));

    let page = new_tab_page();
    let page_widget = page.clone().upcast::<gtk::Widget>();
    let tab_slot: TabSlot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let terminal = create_terminal(
        &page_widget,
        tab_slot.clone(),
        ui,
        directory,
        Some(profile.command.clone()),
    );
    page.append(&terminal);
    register_tab(notebook, tabs, ui, &page, tab_slot, &terminal);
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| *tab_page == page_widget)
    {
        // Names are [A-Za-z0-9_-], so they are safe in a CSS class.
        tab.root
            .add_css_class(&format!("termix-profile-{}", profile.name));
        tab.root
            .set_tooltip_text(Some(&tr("Profile: {}").replacen("{}", &profile.name, 1)));
        if profile.sensitive {
            tab.root.add_css_class("sensitive");
            page_widget.add_css_class("sensitive");
        }
    }
}

/// Marks the current tab sensitive, as a sensitive profile does.
pub(crate) fn mark_current_tab_sensitive(notebook: &Notebook, ui: &UiState) {
    let Some(page) = current_page_widget(notebook) else {
        return;
    };
    page.add_css_class("sensitive");
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| *tab_page == page)
    {
        tab.root.add_css_class("sensitive");
    }
}

pub(crate) fn new_tab_page() -> GtkBox {
    let page = GtkBox::new(Orientation::Vertical, 0);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page
}

/// Directory of the active pane, where new tabs and splits start.
pub(crate) fn active_working_directory(ui: &UiState) -> Option<std::path::PathBuf> {
    active_terminal(ui)
        .and_then(|active| terminal_directory(&active))
        .filter(|directory| directory.is_dir())
}

/// Adds a filled page to the notebook with its header tab, and focuses `terminal`.
pub(crate) fn register_tab(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    page: &GtkBox,
    tab_slot: TabSlot,
    terminal: &Terminal,
) {
    let page_widget = page.clone().upcast::<gtk::Widget>();
    let tab = GtkBox::new(Orientation::Horizontal, 8);
    tab.add_css_class("termix-tab");
    let title = Label::new(Some(tr("Terminal")));
    title.set_ellipsize(gtk::pango::EllipsizeMode::Start);
    title.set_width_chars(8);
    title.set_max_width_chars(24);
    title.set_xalign(0.0);
    let close = Button::from_icon_name("termix-close-symbolic");
    close.set_tooltip_text(Some(tr("Close terminal tab")));
    close.update_property(&[gtk::accessible::Property::Label(tr("Close terminal tab"))]);
    close.add_css_class("flat");
    close.add_css_class("termix-tab-close");
    close.set_valign(gtk::Align::Center);
    // The title is a flat button, so header-bar window dragging never swallows the click.
    let select = Button::new();
    select.set_child(Some(&title));
    select.add_css_class("flat");
    select.add_css_class("termix-tab-select");
    let indicator = Label::new(Some("●"));
    indicator.update_property(&[gtk::accessible::Property::Label(tr("New output"))]);
    indicator.add_css_class("termix-tab-indicator");
    indicator.set_visible(false);
    let spinner = gtk::Spinner::new();
    spinner.add_css_class("termix-tab-spinner");
    spinner.update_property(&[gtk::accessible::Property::Label(tr("Command running"))]);
    spinner.set_visible(false);
    tab.append(&indicator);
    tab.append(&spinner);
    tab.append(&select);
    tab.append(&close);
    ui.tab_strip.append(&tab);

    let notebook_for_select = notebook.downgrade();
    let page_for_select = page_widget.downgrade();
    select.connect_clicked(move |_| {
        if let (Some(notebook), Some(page)) =
            (notebook_for_select.upgrade(), page_for_select.upgrade())
            && let Some(page_number) = notebook.page_num(&page)
        {
            notebook.set_current_page(Some(page_number));
        }
    });

    // Double-click the title to rename the tab.
    let rename_click = gtk::GestureClick::new();
    rename_click.set_button(gdk::BUTTON_PRIMARY);
    rename_click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let ui_for_rename = ui.clone();
    let page_for_rename = page_widget.downgrade();
    rename_click.connect_pressed(move |_, presses, _, _| {
        if presses == 2
            && let Some(page) = page_for_rename.upgrade()
        {
            let ui = ui_for_rename.clone();
            glib::idle_add_local_once(move || rename_tab(&ui, &page));
        }
    });
    select.add_controller(rename_click);

    ui.header_tabs.borrow_mut().push((
        page_widget.clone(),
        HeaderTab {
            root: tab.clone(),
            title,
            indicator,
            spinner,
            custom_title: std::rc::Rc::new(std::cell::RefCell::new(None)),
        },
    ));
    tabs.borrow_mut()
        .push((page_widget.clone(), tab_slot.clone()));
    let page_number = notebook.append_page(page, None::<&gtk::Widget>);
    notebook.set_current_page(Some(page_number));

    // Close this tab, not whichever tab happens to be current: × button and middle click.
    let close_this_tab = {
        let notebook = notebook.clone();
        let tabs = tabs.clone();
        let ui = ui.clone();
        let page = page_widget.downgrade();
        move || {
            if let Some(page) = page.upgrade()
                && let Some(page_number) = notebook.page_num(&page)
            {
                notebook.set_current_page(Some(page_number));
                close_current_tab(&notebook, &tabs, &ui);
            }
        }
    };
    let close_for_button = close_this_tab.clone();
    close.connect_clicked(move |_| close_for_button());
    let middle_click = gtk::GestureClick::new();
    middle_click.set_button(gdk::BUTTON_MIDDLE);
    middle_click.connect_released(move |gesture, _, _, _| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        close_this_tab();
    });
    tab.add_controller(middle_click);

    install_tab_drag(notebook, ui, &tab, &select, &page_widget);

    update_tab_title(ui, &page_widget, terminal);
    set_active_terminal(Some(terminal.clone()), Some(&tab_slot), ui);
    terminal.grab_focus();
}

/// Drag a header tab onto another to move it there. The drag carries the
/// dragged page's index; Capture phase lets it start over the title button.
pub(crate) fn install_tab_drag(
    notebook: &Notebook,
    ui: &UiState,
    tab: &GtkBox,
    handle: &Button,
    page: &gtk::Widget,
) {
    let source = gtk::DragSource::new();
    source.set_actions(gdk::DragAction::MOVE);
    source.set_propagation_phase(gtk::PropagationPhase::Capture);
    let notebook_for_source = notebook.downgrade();
    let page_for_source = page.downgrade();
    source.connect_prepare(move |_, _, _| {
        let notebook = notebook_for_source.upgrade()?;
        let page = page_for_source.upgrade()?;
        let index = notebook.page_num(&page)?;
        // The index only means something in this window; the page itself
        // lets a drop on another window's tab take it there.
        DRAGGED_PAGE.with_borrow_mut(|dragged| *dragged = Some(page.downgrade()));
        Some(gdk::ContentProvider::for_value(&index.to_value()))
    });
    handle.add_controller(source);

    let target = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
    let notebook_for_target = notebook.downgrade();
    let page_for_target = page.downgrade();
    let ui_for_target = ui.clone();
    target.connect_drop(move |_, value, _, _| {
        let (Some(notebook), Some(target_page), Ok(from)) = (
            notebook_for_target.upgrade(),
            page_for_target.upgrade(),
            value.get::<u32>(),
        ) else {
            return false;
        };
        let Some(to) = notebook.page_num(&target_page) else {
            return false;
        };
        let dragged = DRAGGED_PAGE
            .with_borrow_mut(Option::take)
            .and_then(|weak| weak.upgrade());
        match dragged {
            // From another window: the tab and its shells move here.
            Some(dragged) if notebook.page_num(&dragged).is_none() => {
                match window_context(&target_page) {
                    Some(target) => {
                        move_tab_to_window(&dragged, &target, to);
                        true
                    }
                    None => false,
                }
            }
            _ => match notebook.nth_page(Some(from)) {
                Some(dragged) => {
                    move_tab(&notebook, &ui_for_target, &dragged, to);
                    true
                }
                None => false,
            },
        }
    });
    tab.add_controller(target);
}

thread_local! {
    /// The page of the header tab being dragged, set when a drag starts.
    static DRAGGED_PAGE: std::cell::RefCell<Option<glib::WeakRef<gtk::Widget>>> =
        std::cell::RefCell::default();
}

/// Moves `page` to `index` and keeps the header tabs in notebook order.
pub(crate) fn move_tab(notebook: &Notebook, ui: &UiState, page: &gtk::Widget, index: u32) {
    notebook.reorder_child(page, Some(index.min(notebook.n_pages().saturating_sub(1))));
    let header_tabs = ui.header_tabs.borrow();
    let mut previous: Option<GtkBox> = None;
    for position in 0..notebook.n_pages() {
        let Some(current) = notebook.nth_page(Some(position)) else {
            continue;
        };
        if let Some((_, tab)) = header_tabs
            .iter()
            .find(|(tab_page, _)| *tab_page == current)
        {
            ui.tab_strip
                .reorder_child_after(&tab.root, previous.as_ref());
            previous = Some(tab.root.clone());
        }
    }
}

/// Split tree (orientation, divider position) and pane directories under `widget`.
pub(crate) fn capture_node(widget: &gtk::Widget) -> Option<session::Node> {
    if let Ok(terminal) = widget.clone().downcast::<Terminal>() {
        return Some(session::Node::Pane(terminal_directory(&terminal)));
    }
    if let Ok(paned) = widget.clone().downcast::<Paned>() {
        let start = paned.start_child().as_ref().and_then(capture_node);
        let end = paned.end_child().as_ref().and_then(capture_node);
        return match (start, end) {
            (Some(start), Some(end)) => Some(session::Node::Split {
                horizontal: paned.orientation() == Orientation::Horizontal,
                position: paned.position(),
                start: Box::new(start),
                end: Box::new(end),
            }),
            (Some(only), None) | (None, Some(only)) => Some(only),
            (None, None) => None,
        };
    }
    // A tab page is a box holding its root pane or split.
    widget.first_child().as_ref().and_then(capture_node)
}

/// Builds terminals and splits for a saved node; panes whose directory no
/// longer exists start in the launch directory.
pub(crate) fn build_node(
    node: &session::Node,
    page: &gtk::Widget,
    slot: &TabSlot,
    ui: &UiState,
) -> gtk::Widget {
    match node {
        session::Node::Pane(directory) => {
            let directory = directory.clone().filter(|directory| directory.is_dir());
            create_terminal(page, slot.clone(), ui, directory, None).upcast()
        }
        session::Node::Split {
            horizontal,
            start,
            end,
            position,
        } => {
            let orientation = if *horizontal {
                Orientation::Horizontal
            } else {
                Orientation::Vertical
            };
            let paned = Paned::new(orientation);
            paned.set_wide_handle(true);
            paned.set_resize_start_child(true);
            paned.set_resize_end_child(true);
            // Panes never shrink below their minimum size, even from a
            // saved position or a dragged divider.
            paned.set_shrink_start_child(false);
            paned.set_shrink_end_child(false);
            crate::panes::reset_divider_on_double_click(&paned);
            paned.set_start_child(Some(&build_node(start, page, slot, ui)));
            paned.set_end_child(Some(&build_node(end, page, slot, ui)));
            // Restored splits start equal unless the user keeps pane sizes;
            // a kept position is still clamped to the panes' minimum size.
            if ui.config.borrow().keep_pane_sizes {
                paned.set_position(*position);
            } else {
                crate::panes::equalize_once_sized(&paned);
            }
            paned.upcast()
        }
    }
}

/// Adds a tab rebuilt from a saved node and makes it current.
pub(crate) fn restore_tab(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    node: &session::Node,
) {
    let page = new_tab_page();
    let page_widget = page.clone().upcast::<gtk::Widget>();
    let slot: TabSlot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let root = build_node(node, &page_widget, &slot, ui);
    page.append(&root);
    if let Some(first) = first_terminal(&root) {
        register_tab(notebook, tabs, ui, &page, slot, &first);
    }
}

/// Current tabs, split trees (orientation, divider position), pane
/// directories, and each tab's name, pin, and color.
pub(crate) fn capture_session(notebook: &Notebook, ui: &UiState) -> session::Session {
    let (tabs, meta) = (0..notebook.n_pages())
        .filter_map(|index| notebook.nth_page(Some(index)))
        .filter_map(|page| Some((capture_node(&page)?, tab_meta(ui, &page))))
        .unzip();
    session::Session {
        tabs,
        meta,
        current: notebook.current_page().unwrap_or(0) as usize,
    }
}

/// The terminals of a page in the order `capture_node` saves them.
fn terminals_in_order(widget: &gtk::Widget, found: &mut Vec<Terminal>) {
    if let Ok(terminal) = widget.clone().downcast::<Terminal>() {
        found.push(terminal);
    } else if let Ok(paned) = widget.clone().downcast::<Paned>() {
        for child in [paned.start_child(), paned.end_child()]
            .into_iter()
            .flatten()
        {
            terminals_in_order(&child, &mut *found);
        }
    } else if let Some(child) = widget.first_child() {
        terminals_in_order(&child, found);
    }
}

/// The last lines of every pane, in session order; empty for sensitive tabs.
pub(crate) fn capture_contents(notebook: &Notebook) -> Vec<String> {
    let mut contents = Vec::new();
    for page in (0..notebook.n_pages()).filter_map(|index| notebook.nth_page(Some(index))) {
        let mut terminals = Vec::new();
        terminals_in_order(&page, &mut terminals);
        let sensitive = page.has_css_class("sensitive");
        contents.extend(terminals.iter().map(|terminal| {
            if sensitive {
                String::new()
            } else {
                last_lines(terminal, session::MAX_CONTENT_LINES)
            }
        }));
    }
    contents
}

/// Up to `count` lines ending at the cursor's row, without trailing blanks.
fn last_lines(terminal: &Terminal, count: usize) -> String {
    let (_, cursor_row) = terminal.cursor_position();
    let first = (cursor_row - count as i64 + 1).max(
        terminal
            .vadjustment()
            .map_or(0, |adjustment| adjustment.lower() as i64),
    );
    let text = terminal
        .text_range_format(
            vte::Format::Text,
            first as _,
            0,
            cursor_row as _,
            terminal.column_count(),
        )
        .0
        .map(|text| text.to_string())
        .unwrap_or_default();
    without_markers(text.trim_end(), &restored_marker())
}

/// The line that separates restored lines from the new shell's output.
fn restored_marker() -> String {
    format!("── {} ──", tr("restored from the previous session"))
}

/// `text` without restored-session marker lines, so restoring again keeps
/// the older lines once and does not stack markers.
pub(crate) fn without_markers(text: &str, marker: &str) -> String {
    text.lines()
        .filter(|line| line.trim() != marker)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Shows saved lines in a restored pane, dimmed, above its new prompt.
fn show_restored_contents(terminal: &Terminal, contents: &str) {
    if contents.is_empty() {
        return;
    }
    // Only printable text goes back in: no escape sequence from the file.
    let lines: Vec<String> = contents
        .lines()
        .map(|line| {
            line.chars()
                .filter(|character| !character.is_control())
                .collect()
        })
        .collect();
    let text = format!(
        "\x1b[2m{}\r\n{}\x1b[0m\r\n",
        lines.join("\r\n"),
        restored_marker()
    );
    terminal.feed(text.as_bytes());
}

/// Saves the layout and, when enabled, each pane's last lines.
pub(crate) fn save_session_now(notebook: &Notebook, ui: &UiState) -> std::io::Result<()> {
    session::save(&capture_session(notebook, ui))?;
    let contents = if ui.config.borrow().restore_contents {
        capture_contents(notebook)
    } else {
        Vec::new()
    };
    session::save_contents(&contents)
}

/// Rebuilds saved tabs; panes whose directory no longer exists start in the
/// launch directory. Returns false when there was nothing to restore.
pub(crate) fn restore_session(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    saved: &session::Session,
) -> bool {
    let first_page = notebook.n_pages();
    for (index, node) in saved.tabs.iter().enumerate() {
        restore_tab(notebook, tabs, ui, node);
        if let (Some(meta), Some(page)) = (saved.meta.get(index), current_page_widget(notebook)) {
            apply_tab_meta(notebook, ui, &page, meta);
        }
    }
    if ui.config.borrow().restore_contents {
        let mut contents = session::load_contents().into_iter();
        for page in
            (first_page..notebook.n_pages()).filter_map(|index| notebook.nth_page(Some(index)))
        {
            let mut terminals = Vec::new();
            terminals_in_order(&page, &mut terminals);
            for terminal in terminals {
                if let Some(text) = contents.next() {
                    show_restored_contents(&terminal, &text);
                }
            }
        }
    }
    if notebook.n_pages() == 0 {
        return false;
    }
    notebook.set_current_page(Some(
        saved.current.min(notebook.n_pages() as usize - 1) as u32
    ));
    true
}

/// Ctrl+Shift+Page Up/Down: move the current tab one place left or right.
pub(crate) fn move_current_tab(notebook: &Notebook, ui: &UiState, step: i32) {
    let (Some(page), Some(index)) = (current_page_widget(notebook), notebook.current_page()) else {
        return;
    };
    let target = index as i32 + step;
    if target < 0 || target >= notebook.n_pages() as i32 {
        return;
    }
    move_tab(notebook, ui, &page, target as u32);
}

/// Shows the dot on the header tab of `page`; a bell also tints it.
pub(crate) fn mark_tab(ui: &UiState, page: &gtk::Widget, bell: bool) {
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| tab_page == page)
    {
        tab.indicator.set_visible(true);
        if bell {
            tab.indicator.add_css_class("bell");
        }
    }
}

/// How many closed tabs Ctrl+Shift+Z can reopen.
pub(crate) const CLOSED_TAB_HISTORY: usize = 10;

/// Removes `page` from the notebook, the tab registry, and the header.
pub(crate) fn forget_page(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    page: &gtk::Widget,
) {
    if let Some(page_number) = notebook.page_num(page) {
        notebook.remove_page(Some(page_number));
    }
    tabs.borrow_mut()
        .retain(|(registered_page, _)| registered_page != page);
    ui.header_tabs.borrow_mut().retain(|(tab_page, tab)| {
        let keep = tab_page != page;
        if !keep {
            ui.tab_strip.remove(&tab.root);
        }
        keep
    });
}

/// Closes the current tab, asking first while a program runs in it.
pub(crate) fn close_current_tab(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let Some(page) = current_page_widget(notebook) else {
        return;
    };
    if is_pinned(ui, &page) {
        page.error_bell();
        announce(&page, tr("Unpin the tab to close it"));
        return;
    }
    let (notebook_for_close, tabs, ui_for_close) = (notebook.clone(), tabs.clone(), ui.clone());
    let page_for_close = page.downgrade();
    confirm_close(ui, &page, "Close this tab?", move || {
        let Some(page) = page_for_close.upgrade() else {
            return;
        };
        if let Some(page_number) = notebook_for_close.page_num(&page) {
            notebook_for_close.set_current_page(Some(page_number));
            close_current_tab_now(&notebook_for_close, &tabs, &ui_for_close);
        }
    });
}

pub(crate) fn close_current_tab_now(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let Some(page) = current_page_widget(notebook) else {
        return;
    };
    if let Some(layout) = capture_node(&page) {
        let mut closed = ui.closed_tabs.borrow_mut();
        closed.push(layout);
        let overflow = closed.len().saturating_sub(CLOSED_TAB_HISTORY);
        closed.drain(..overflow);
    }
    forget_page(notebook, tabs, ui, &page);
    // Like other terminals, closing the last tab closes the window.
    if notebook.n_pages() == 0 {
        if let Some(window) = notebook.root().and_downcast::<gtk::Window>() {
            window.close();
        }
        return;
    }
    activate_current_page(notebook, tabs, ui);
}

pub(crate) fn activate_current_page(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let Some(page) = current_page_widget(notebook) else {
        *ui.active_tab.borrow_mut() = None;
        set_active_terminal(None, None, ui);
        return;
    };

    if let Some((_, slot)) = tabs
        .borrow()
        .iter()
        .find(|(registered_page, _)| registered_page == &page)
    {
        let slot = slot.clone();
        *ui.active_tab.borrow_mut() = Some(slot.clone());
        let terminal = slot.borrow().as_ref().and_then(glib::WeakRef::upgrade);
        set_active_terminal(terminal, Some(&slot), ui);
    }
}

/// Labels a tab with the directory of the terminal the user last worked in.
/// Titles a tab with the foreground program (htop, npm, vim) while one runs,
/// otherwise with the directory; the tooltip always shows the directory.
pub(crate) fn update_tab_title(ui: &UiState, page: &gtk::Widget, terminal: &Terminal) {
    let directory = terminal_directory(terminal).map(|path| {
        if is_presenting() {
            folder_name(&path)
        } else {
            display_directory(&path)
        }
    });
    let program = ui
        .shell_pids
        .borrow()
        .iter()
        .find(|(weak, _)| weak.upgrade().is_some_and(|known| known == *terminal))
        .and_then(|(_, pid)| process::foreground_program_of(terminal, *pid));
    let running = program.is_some();
    let failed = !running && last_command(terminal).is_some_and(|result| result.status != 0);
    let Some(title) = program.or_else(|| directory.clone()) else {
        return;
    };
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| tab_page == page)
    {
        // Each SSH host gets one of eight colors under its tab, the same every time.
        let ssh_color = title.strip_prefix("ssh ").map(|host| {
            host.bytes().fold(0_u32, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(byte.into())
            }) % SSH_COLORS
        });
        for color in 0..SSH_COLORS {
            let class = format!("termix-ssh-{color}");
            if ssh_color == Some(color) {
                tab.root.add_css_class(&class);
            } else {
                tab.root.remove_css_class(&class);
            }
        }
        // A name chosen with Rename Tab wins over the automatic title.
        let title = tab.custom_title.borrow().clone().unwrap_or(title);
        if tab.title.text() != title {
            tab.title.set_text(&title);
        }
        tab.title.set_tooltip_text(directory.as_deref());
        if tab.spinner.is_visible() != running {
            tab.spinner.set_visible(running);
            tab.spinner.set_spinning(running);
        }
        if failed {
            tab.root.add_css_class("failed");
        } else {
            tab.root.remove_css_class("failed");
        }
    }
}

/// Colors for SSH tabs; theme.rs defines `termix-ssh-0` to `termix-ssh-7`.
pub(crate) const SSH_COLORS: u32 = 8;

/// Rename Tab: a small entry under the tab. Enter applies the name; an empty
/// name goes back to the automatic title (program or directory).
pub(crate) fn rename_tab(ui: &UiState, page: &gtk::Widget) {
    let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| tab_page == page)
        .cloned()
    else {
        return;
    };
    let popover = gtk::Popover::new();
    popover.add_css_class("termix-palette");
    popover.set_parent(&tab.root);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(tr("Tab name (empty: automatic)")));
    entry.set_text(&tab.custom_title.borrow().clone().unwrap_or_default());
    entry.set_width_chars(28);
    popover.set_child(Some(&entry));

    let popover_for_entry = popover.clone();
    let (ui_for_entry, page_for_entry) = (ui.clone(), page.clone());
    entry.connect_activate(move |entry| {
        let name = entry.text().trim().to_owned();
        *tab.custom_title.borrow_mut() = (!name.is_empty()).then_some(name.clone());
        if name.is_empty() {
            // Show the automatic title again right away.
            if let Some(terminal) = first_terminal_of_page(&page_for_entry) {
                update_tab_title(&ui_for_entry, &page_for_entry, &terminal);
            }
        } else {
            tab.title.set_text(&name);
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

/// Rename Tab for the current tab (shortcut, palette, menu).
pub(crate) fn rename_current_tab(notebook: &Notebook, ui: &UiState) {
    if let Some(page) = current_page_widget(notebook) {
        rename_tab(ui, &page);
    }
}

fn first_terminal_of_page(page: &gtk::Widget) -> Option<Terminal> {
    let mut terminals = Vec::new();
    collect_terminals(page, &mut terminals);
    terminals.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_restored_markers_but_keeps_the_lines() {
        let marker = "── restored ──";
        assert_eq!(
            without_markers("old\n── restored ──\nnew\n  ── restored ──  \n$", marker),
            "old\nnew\n$"
        );
        assert_eq!(without_markers("plain", marker), "plain");
    }
}
