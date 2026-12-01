//! Split panes: split, close, zoom, broadcast, and keyboard navigation.

use super::*;

thread_local! {
    /// Recently closed panes (directory, split orientation), newest last.
    static CLOSED_PANES: std::cell::RefCell<Vec<(Option<std::path::PathBuf>, Orientation)>> =
        std::cell::RefCell::default();
}

/// How many closed panes Reopen Pane remembers.
const CLOSED_PANE_HISTORY: usize = 10;

/// Reopen Pane (Ctrl+Alt+Z): the last closed pane comes back, split next to
/// the active pane the way it was split, in the directory it was in.
pub(crate) fn reopen_pane(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let Some((directory, orientation)) = CLOSED_PANES.with_borrow_mut(Vec::pop) else {
        if let Some(terminal) = active_terminal(ui) {
            terminal.error_bell();
        }
        return;
    };
    let directory = directory.filter(|directory| directory.is_dir());
    split_active_pane_in(notebook, tabs, ui, orientation, directory);
}

pub(crate) fn split_active_pane(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    orientation: Orientation,
) {
    // New splits start where the user is working (reported by OSC 7).
    split_active_pane_in(
        notebook,
        tabs,
        ui,
        orientation,
        active_working_directory(ui),
    );
}

fn split_active_pane_in(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    orientation: Orientation,
    directory: Option<std::path::PathBuf>,
) {
    let Some(terminal) = ui
        .active_terminal
        .borrow()
        .as_ref()
        .and_then(glib::WeakRef::upgrade)
    else {
        return;
    };
    let Some(page) = current_page_widget(notebook) else {
        return;
    };
    let Some(slot) = ui.active_tab.borrow().clone() else {
        return;
    };
    let Some(parent) = terminal.parent() else {
        return;
    };
    let terminal_widget = terminal.clone().upcast::<gtk::Widget>();
    let Some(parent_slot) = ParentSlot::for_child(&parent, &terminal_widget) else {
        return;
    };
    let registered = tabs
        .borrow()
        .iter()
        .any(|(registered_page, registered_slot)| {
            registered_page == &page && std::rc::Rc::ptr_eq(registered_slot, &slot)
        });
    if !registered {
        return;
    }
    // A zoomed tab shows its whole layout again before it changes.
    show_all_panes(&page);
    invalidate_terminal_cache(&page);

    // Half of the space the pane has now, set before the first layout: left
    // unset, GTK first gives the new pane a provisional (sometimes tiny)
    // size, and the shells resized through it lose a prompt line.
    let size = if orientation == Orientation::Horizontal {
        terminal.width()
    } else {
        terminal.height()
    };
    parent_slot.detach(&terminal_widget);

    let paned = Paned::new(orientation);
    paned.set_wide_handle(true);
    paned.set_resize_start_child(true);
    paned.set_resize_end_child(true);
    // Panes never shrink below their minimum size, even from a
    // saved position or a dragged divider.
    paned.set_shrink_start_child(false);
    paned.set_shrink_end_child(false);
    reset_divider_on_double_click(&paned);
    if size > 0 {
        paned.set_position(size / 2);
    }

    let new_terminal = create_terminal(&page, slot.clone(), ui, directory, None);
    paned.set_start_child(Some(&terminal));
    paned.set_end_child(Some(&new_terminal));
    parent_slot.attach(paned.upcast_ref());

    set_active_terminal(Some(new_terminal.clone()), Some(&slot), ui);
    new_terminal.grab_focus();
}

/// Closes the active pane, asking first while a program runs in it.
pub(crate) fn close_active_pane(ui: &UiState) {
    let (Some(terminal), Some(slot)) = (active_terminal(ui), ui.active_tab.borrow().clone()) else {
        return;
    };
    let (ui_for_close, terminal_for_close) = (ui.clone(), terminal.clone());
    confirm_close(ui, terminal.upcast_ref(), "Close this pane?", move || {
        set_active_terminal(Some(terminal_for_close), Some(&slot), &ui_for_close);
        close_active_pane_now(&ui_for_close);
    });
}

pub(crate) fn close_active_pane_now(ui: &UiState) {
    let Some(terminal) = ui
        .active_terminal
        .borrow()
        .as_ref()
        .and_then(glib::WeakRef::upgrade)
    else {
        return;
    };
    let Some(slot) = ui.active_tab.borrow().clone() else {
        return;
    };
    let Some(parent) = terminal.parent() else {
        return;
    };
    if let Some(page) = tab_page_of(terminal.upcast_ref()) {
        show_all_panes(&page);
        invalidate_terminal_cache(&page);
    }
    let Ok(paned) = parent.downcast::<Paned>() else {
        return;
    };
    let terminal_widget = terminal.clone().upcast::<gtk::Widget>();
    let is_start = paned
        .start_child()
        .as_ref()
        .is_some_and(|child| child == &terminal_widget);
    let sibling = if is_start {
        paned.end_child()
    } else {
        paned.start_child()
    };
    let Some(sibling) = sibling else {
        return;
    };
    let paned_widget = paned.clone().upcast::<gtk::Widget>();
    let Some(grandparent) = paned_widget.parent() else {
        return;
    };
    let Some(grandparent_slot) = ParentSlot::for_child(&grandparent, &paned_widget) else {
        return;
    };
    let Some(sibling_terminal) = first_terminal(&sibling) else {
        return;
    };

    CLOSED_PANES.with_borrow_mut(|closed| {
        closed.push((terminal_directory(&terminal), paned.orientation()));
        let overflow = closed.len().saturating_sub(CLOSED_PANE_HISTORY);
        closed.drain(..overflow);
    });
    if let Some(page) = tab_page_of(terminal.upcast_ref()) {
        invalidate_terminal_cache(&page);
    }
    paned.set_start_child(None::<&gtk::Widget>);
    paned.set_end_child(None::<&gtk::Widget>);
    grandparent_slot.detach(&paned_widget);
    grandparent_slot.attach(&sibling);

    set_active_terminal(Some(sibling_terminal.clone()), Some(&slot), ui);
    sibling_terminal.grab_focus();
}

/// The tab page (the notebook's GtkBox) that contains `widget`.
pub(crate) fn tab_page_of(widget: &gtk::Widget) -> Option<gtk::Widget> {
    widget.ancestor(GtkBox::static_type())
}

/// Shows every pane of a page again (undoes a zoom).
pub(crate) fn show_all_panes(widget: &gtk::Widget) {
    if let Ok(paned) = widget.clone().downcast::<Paned>() {
        for child in [paned.start_child(), paned.end_child()]
            .into_iter()
            .flatten()
        {
            child.set_visible(true);
            show_all_panes(&child);
        }
        return;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        show_all_panes(&current);
    }
}

/// True when some pane of the page is hidden by a zoom.
pub(crate) fn page_is_zoomed(widget: &gtk::Widget) -> bool {
    if let Ok(paned) = widget.clone().downcast::<Paned>() {
        return [paned.start_child(), paned.end_child()]
            .into_iter()
            .flatten()
            .any(|child| !child.is_visible() || page_is_zoomed(&child));
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if page_is_zoomed(&current) {
            return true;
        }
        child = current.next_sibling();
    }
    false
}

/// Ctrl+Shift+Enter: the active pane fills its tab, or the layout comes back.
/// Hiding the other child of each enclosing split gives the pane all the space
/// without recreating any terminal.
pub(crate) fn toggle_pane_zoom(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let Some(page) = tab_page_of(terminal.upcast_ref()) else {
        return;
    };
    if page_is_zoomed(&page) {
        show_all_panes(&page);
    } else {
        let mut child = terminal.clone().upcast::<gtk::Widget>();
        while let Some(paned) = child
            .parent()
            .and_then(|parent| parent.downcast::<Paned>().ok())
        {
            let sibling = if paned.start_child().as_ref() == Some(&child) {
                paned.end_child()
            } else {
                paned.start_child()
            };
            if let Some(sibling) = sibling {
                sibling.set_visible(false);
            }
            child = paned.upcast();
        }
    }
    terminal.grab_focus();
}

/// Panes along `orientation` under `widget`: nested splits of the same
/// orientation add up, anything else counts as one.
fn panes_along(widget: &gtk::Widget, orientation: Orientation) -> i32 {
    match widget.clone().downcast::<Paned>() {
        Ok(paned) if paned.orientation() == orientation => {
            paned
                .start_child()
                .map_or(0, |child| panes_along(&child, orientation))
                + paned
                    .end_child()
                    .map_or(0, |child| panes_along(&child, orientation))
        }
        _ => 1,
    }
}

/// Places every divider under `widget` so panes in a row or column get equal space.
fn equalize(widget: &gtk::Widget) {
    if let Ok(paned) = widget.clone().downcast::<Paned>() {
        let (Some(start), Some(end)) = (paned.start_child(), paned.end_child()) else {
            return;
        };
        equalize_split(&paned);
        equalize(&start);
        equalize(&end);
        return;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        equalize(&current);
    }
}

/// Equalize Panes: same size for every pane of the current tab.
pub(crate) fn equalize_panes(notebook: &Notebook) {
    if let Some(page) = current_page_widget(notebook) {
        equalize(&page);
    }
}

/// Puts one divider where each pane along it gets the same space.
/// False while the split has no size or lacks a side.
fn equalize_split(paned: &Paned) -> bool {
    let (Some(start), Some(end)) = (paned.start_child(), paned.end_child()) else {
        return false;
    };
    let orientation = paned.orientation();
    let size = if orientation == Orientation::Horizontal {
        paned.width()
    } else {
        paned.height()
    };
    if size <= 0 {
        return false;
    }
    let (before, after) = (
        panes_along(&start, orientation),
        panes_along(&end, orientation),
    );
    paned.set_position(size * before / (before + after).max(1));
    true
}

/// A double click on the divider shares its space equally again.
pub(crate) fn reset_divider_on_double_click(paned: &Paned) {
    let click = gtk::GestureClick::new();
    click.connect_pressed(|gesture, presses, x, y| {
        let Some(paned) = gesture.widget().and_downcast::<Paned>() else {
            return;
        };
        let on_divider = paned
            .pick(x, y, gtk::PickFlags::DEFAULT)
            .is_some_and(|widget| widget.css_name() == "separator");
        if presses == 2 && on_divider {
            equalize_split(&paned);
            gesture.set_state(gtk::EventSequenceState::Claimed);
        }
    });
    paned.add_controller(click);
}

/// Gives `paned` its equal share the first time GTK sizes it: before
/// that its width is 0, so a restored session cannot be equalized yet.
/// The handler disconnects itself once it has run; GTK disconnects it
/// automatically if the paned is destroyed first.
pub(crate) fn equalize_once_sized(paned: &Paned) {
    let handler = std::rc::Rc::new(std::cell::RefCell::new(None));
    let stored = handler.clone();
    *stored.borrow_mut() = Some(paned.connect_max_position_notify(move |paned| {
        if !equalize_split(paned) {
            return;
        }
        if let Some(id) = handler.borrow_mut().take() {
            paned.disconnect(id);
        }
    }));
}

/// Swap Panes: exchanges the active pane with the other side of its split.
/// The terminals keep running; only their places change.
pub(crate) fn swap_active_pane(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let Some(paned) = terminal.parent().and_downcast::<Paned>() else {
        return;
    };
    let (Some(start), Some(end)) = (paned.start_child(), paned.end_child()) else {
        return;
    };
    let position = paned.position();
    let size = if paned.orientation() == Orientation::Horizontal {
        paned.width()
    } else {
        paned.height()
    };
    paned.set_start_child(None::<&gtk::Widget>);
    paned.set_end_child(None::<&gtk::Widget>);
    paned.set_start_child(Some(&end));
    paned.set_end_child(Some(&start));
    // Each pane keeps its size on the other side.
    paned.set_position((size - position).max(0));
    terminal.grab_focus();
}

/// Alt+Shift+arrows: moves the nearest divider of the matching orientation
/// around the active pane by 32 px in that direction.
pub(crate) fn move_divider(ui: &UiState, dx: i32, dy: i32) {
    const STEP: i32 = 32;
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let wanted = if dx != 0 {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };
    let mut child = terminal.upcast::<gtk::Widget>();
    while let Some(parent) = child.parent() {
        if let Ok(paned) = parent.clone().downcast::<Paned>()
            && paned.orientation() == wanted
        {
            let delta = (dx + dy) * STEP;
            paned.set_position((paned.position() + delta).max(0));
            return;
        }
        child = parent;
    }
}

/// Ctrl+Shift+Up/Down: scrolls to the previous or next TermiX prompt (its
/// "╭─" first line) and leaves no selection behind.
pub(crate) fn jump_to_prompt(ui: &UiState, backwards: bool) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let Ok(regex) = vte::Regex::for_search("^╭─", PCRE2_MULTILINE) else {
        return;
    };
    terminal.search_set_regex(Some(&regex), 0);
    terminal.search_set_wrap_around(false);
    if backwards {
        terminal.search_find_previous();
    } else {
        terminal.search_find_next();
    }
    terminal.search_set_regex(None, 0);
    terminal.unselect_all();
}

/// Ctrl+Shift+B: input typed in one pane goes to every pane of the tab.
/// The page carries a "broadcast" CSS class, which also marks its header tab.
pub(crate) fn toggle_broadcast(ui: &UiState) {
    let Some(page) = active_terminal(ui).and_then(|terminal| tab_page_of(terminal.upcast_ref()))
    else {
        return;
    };
    let enabled = !page.has_css_class("broadcast");
    // In a sensitive (production) tab, one keystroke would reach every pane: ask.
    if enabled && page.has_css_class("sensitive") {
        let dialog = gtk::AlertDialog::builder()
            .modal(true)
            .message(tr("Broadcast input in a sensitive tab?"))
            .detail(tr(
                "Everything you type will be sent to every pane of this tab.",
            ))
            .buttons([tr("Cancel"), tr("Broadcast")])
            .cancel_button(0)
            .default_button(0)
            .build();
        let window = page.root().and_downcast::<gtk::Window>();
        let ui = ui.clone();
        dialog.choose(window.as_ref(), gio::Cancellable::NONE, move |answer| {
            if answer == Ok(1) {
                set_broadcast(&ui, &page, true);
            }
        });
        return;
    }
    set_broadcast(ui, &page, enabled);
}

fn set_broadcast(ui: &UiState, page: &gtk::Widget, enabled: bool) {
    if enabled {
        page.add_css_class("broadcast");
    } else {
        page.remove_css_class("broadcast");
    }
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| tab_page == page)
    {
        if enabled {
            tab.root.add_css_class("broadcast");
        } else {
            tab.root.remove_css_class("broadcast");
        }
    }
}

pub(crate) fn collect_terminals(widget: &gtk::Widget, terminals: &mut Vec<Terminal>) {
    if let Ok(terminal) = widget.clone().downcast::<Terminal>() {
        terminals.push(terminal);
        return;
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        collect_terminals(&current, terminals);
    }
}

/// Cache of terminal lists per page, so broadcast and frequent traversals
/// don't walk the whole widget tree each time. Invalidated whenever a split
/// or pane close changes the page. Pages are few (one per tab), so a linear
/// search is fine.
type TerminalCache = std::cell::RefCell<
    Vec<(
        glib::WeakRef<gtk::Widget>,
        std::rc::Rc<std::cell::RefCell<Vec<Terminal>>>,
    )>,
>;

thread_local! {
    static TERMINAL_CACHE: TerminalCache = std::cell::RefCell::default();
}

/// Invalidates the cached terminal list for `page`, if any.
pub(crate) fn invalidate_terminal_cache(page: &gtk::Widget) {
    TERMINAL_CACHE.with_borrow_mut(|cache| {
        cache.retain(|(weak, _)| weak.upgrade().is_some_and(|known| known != *page));
    });
}

/// Like `collect_terminals` but caches the result per page widget.
pub(crate) fn collect_terminals_cached(page: &gtk::Widget, terminals: &mut Vec<Terminal>) {
    TERMINAL_CACHE.with_borrow_mut(|cache| {
        if let Some((_, cached)) = cache
            .iter()
            .find(|(weak, _)| weak.upgrade().is_some_and(|known| known == *page))
        {
            let cached = cached.borrow();
            terminals.extend_from_slice(&cached);
            return;
        }
        let mut collected = Vec::new();
        collect_terminals(page, &mut collected);
        let shared = std::rc::Rc::new(std::cell::RefCell::new(collected));
        terminals.extend_from_slice(&shared.borrow());
        cache.push((page.downgrade(), shared));
    });
}

/// Focuses the nearest pane of the current tab in direction (dx, dy).
/// Candidates must lie entirely on that side of the active pane; among them,
/// the closest edge wins, then the best alignment on the other axis.
pub(crate) fn focus_adjacent_pane(notebook: &Notebook, ui: &UiState, dx: i32, dy: i32) -> bool {
    let (Some(current), Some(page)) = (active_terminal(ui), current_page_widget(notebook)) else {
        return false;
    };
    let mut terminals = Vec::new();
    collect_terminals_cached(&page, &mut terminals);
    let Some(origin) = current.compute_bounds(&page) else {
        return false;
    };
    let (origin_x, origin_y) = (
        origin.x() + origin.width() / 2.0,
        origin.y() + origin.height() / 2.0,
    );

    let mut best: Option<(f32, Terminal)> = None;
    for candidate in terminals
        .into_iter()
        .filter(|terminal| *terminal != current)
    {
        let Some(bounds) = candidate.compute_bounds(&page) else {
            continue;
        };
        // Gap along the movement axis; negative means the pane is not on that side.
        let gap = match (dx, dy) {
            (1, _) => bounds.x() - (origin.x() + origin.width()),
            (-1, _) => origin.x() - (bounds.x() + bounds.width()),
            (_, 1) => bounds.y() - (origin.y() + origin.height()),
            _ => origin.y() - (bounds.y() + bounds.height()),
        };
        if gap < -1.0 {
            continue;
        }
        let offset = if dx != 0 {
            (bounds.y() + bounds.height() / 2.0 - origin_y).abs()
        } else {
            (bounds.x() + bounds.width() / 2.0 - origin_x).abs()
        };
        let score = gap.max(0.0) * 4.0 + offset;
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score < *best_score)
        {
            best = Some((score, candidate));
        }
    }
    best.is_some_and(|(_, terminal)| terminal.grab_focus())
}

pub(crate) fn first_terminal(widget: &gtk::Widget) -> Option<Terminal> {
    if let Ok(terminal) = widget.clone().downcast::<Terminal>() {
        return Some(terminal);
    }
    let paned = widget.clone().downcast::<Paned>().ok()?;
    paned
        .start_child()
        .as_ref()
        .and_then(first_terminal)
        .or_else(|| paned.end_child().as_ref().and_then(first_terminal))
}

pub(crate) enum ParentSlot {
    Box(GtkBox),
    Paned(Paned, bool),
}

impl ParentSlot {
    fn for_child(parent: &gtk::Widget, child: &gtk::Widget) -> Option<Self> {
        if let Ok(container) = parent.clone().downcast::<GtkBox>() {
            return Some(Self::Box(container));
        }
        let paned = parent.clone().downcast::<Paned>().ok()?;
        let is_start = paned
            .start_child()
            .as_ref()
            .is_some_and(|start| start == child);
        Some(Self::Paned(paned, is_start))
    }

    fn detach(&self, child: &gtk::Widget) {
        match self {
            Self::Box(container) => container.remove(child),
            Self::Paned(paned, is_start) => {
                if *is_start {
                    paned.set_start_child(None::<&gtk::Widget>);
                } else {
                    paned.set_end_child(None::<&gtk::Widget>);
                }
            }
        }
    }

    fn attach(&self, child: &gtk::Widget) {
        match self {
            Self::Box(container) => container.append(child),
            Self::Paned(paned, is_start) => {
                if *is_start {
                    paned.set_start_child(Some(child));
                } else {
                    paned.set_end_child(Some(child));
                }
            }
        }
    }
}

/// Lock or Unlock Pane: a locked pane ignores the keyboard, pastes, and
/// broadcast input, so a pane watching logs or production cannot be typed
/// into by mistake. Output keeps flowing.
pub(crate) fn toggle_pane_lock(ui: &UiState) {
    let Some(terminal) = active_terminal(ui) else {
        return;
    };
    let lock = terminal.is_input_enabled();
    terminal.set_input_enabled(!lock);
    if lock {
        terminal.add_css_class("locked");
        announce(&terminal, tr("Pane locked: typing is ignored"));
    } else {
        terminal.remove_css_class("locked");
        announce(&terminal, tr("Pane unlocked"));
    }
}
