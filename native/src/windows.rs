//! Each window's state, found from any widget inside it. Terminal signal
//! handlers look their window up when they run instead of keeping the one
//! they were created in, so a tab moved to another window, shells and
//! scrollback included, reports to its new window.

use super::*;
use std::cell::RefCell;

#[derive(Clone)]
pub(crate) struct WindowContext {
    pub(crate) ui: UiState,
    pub(crate) notebook: Notebook,
    pub(crate) tabs: TabRegistry,
}

thread_local! {
    static WINDOWS: RefCell<Vec<(glib::WeakRef<gtk::Window>, WindowContext)>> =
        RefCell::default();
}

/// Makes `context` findable from widgets inside `window` until it is destroyed.
pub(crate) fn register_window(window: &impl IsA<gtk::Window>, context: WindowContext) {
    let window = window.as_ref();
    WINDOWS.with_borrow_mut(|windows| windows.push((window.downgrade(), context)));
    window.connect_destroy(|window| {
        WINDOWS.with_borrow_mut(|windows| {
            windows.retain(|(weak, _)| weak.upgrade().is_some_and(|known| known != *window));
        });
    });
}

/// Every open window's state.
pub(crate) fn all_window_contexts() -> Vec<WindowContext> {
    WINDOWS.with_borrow(|windows| {
        windows
            .iter()
            .filter(|(weak, _)| weak.upgrade().is_some())
            .map(|(_, context)| context.clone())
            .collect()
    })
}

/// The state of the window that currently holds `widget`.
pub(crate) fn window_context(widget: &impl IsA<gtk::Widget>) -> Option<WindowContext> {
    let window = widget.as_ref().root()?.downcast::<gtk::Window>().ok()?;
    WINDOWS.with_borrow(|windows| {
        windows
            .iter()
            .find(|(weak, _)| weak.upgrade().is_some_and(|known| known == window))
            .map(|(_, context)| context.clone())
    })
}

/// A tab detached from its window, to be adopted by another.
pub(crate) struct MovedTab {
    page: GtkBox,
    slot: TabSlot,
    custom_title: Option<String>,
    shell_pids: Vec<(glib::WeakRef<Terminal>, i32)>,
}

/// Takes `page` out of its window, keeping its terminals running. A window
/// left without tabs closes.
fn detach_tab(page: &gtk::Widget) -> Option<MovedTab> {
    let WindowContext { ui, notebook, tabs } = window_context(page)?;
    let page_box = page.clone().downcast::<GtkBox>().ok()?;
    let slot = tabs
        .borrow()
        .iter()
        .find(|(registered, _)| registered == page)
        .map(|(_, slot)| slot.clone())?;
    let custom_title = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| tab_page == page)
        .and_then(|(_, tab)| tab.custom_title.borrow().clone());
    let mut terminals = Vec::new();
    collect_terminals(page, &mut terminals);
    let mut shell_pids = Vec::new();
    ui.shell_pids.borrow_mut().retain(|entry| {
        let moving = entry
            .0
            .upgrade()
            .is_some_and(|terminal| terminals.contains(&terminal));
        if moving {
            shell_pids.push(entry.clone());
        }
        !moving
    });
    forget_page(&notebook, &tabs, &ui, page);
    if notebook.n_pages() == 0 {
        if let Some(window) = notebook.root().and_downcast::<gtk::Window>() {
            window.close();
        }
    } else {
        activate_current_page(&notebook, &tabs, &ui);
    }
    Some(MovedTab {
        page: page_box,
        slot,
        custom_title,
        shell_pids,
    })
}

/// Moves the current tab, with its running shells, into a new window. Does
/// nothing when it is the window's only tab.
pub(crate) fn move_current_tab_to_new_window(notebook: &Notebook) {
    if notebook.n_pages() < 2 {
        return;
    }
    let Some(application) = notebook
        .root()
        .and_downcast::<gtk::Window>()
        .and_then(|window| window.application())
        .and_downcast::<Application>()
    else {
        return;
    };
    let Some(moved) = current_page_widget(notebook).as_ref().and_then(detach_tab) else {
        return;
    };
    build_window(&application, cli::LaunchRequest::default(), Some(moved));
}

/// A header tab dropped on a tab of another window: the dragged tab moves
/// into that window, before the tab it was dropped on.
pub(crate) fn move_tab_to_window(page: &gtk::Widget, target: &WindowContext, index: u32) {
    let Some(moved) = detach_tab(page) else {
        return;
    };
    adopt_tab(&target.notebook, &target.tabs, &target.ui, moved);
    move_tab(&target.notebook, &target.ui, page, index);
    if let Some(window) = target.notebook.root().and_downcast::<gtk::Window>() {
        window.present();
    }
}

/// Adds a tab detached from another window, keeping its title and shells.
pub(crate) fn adopt_tab(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState, moved: MovedTab) {
    let page = moved.page.clone().upcast::<gtk::Widget>();
    let focused = moved
        .slot
        .borrow()
        .as_ref()
        .and_then(glib::WeakRef::upgrade)
        .filter(|terminal| terminal.is_ancestor(&page));
    let Some(terminal) = focused.or_else(|| first_terminal(&page)) else {
        return;
    };
    ui.shell_pids.borrow_mut().extend(moved.shell_pids);
    register_tab(notebook, tabs, ui, &moved.page, moved.slot, &terminal);
    if let Some((_, tab)) = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| *tab_page == page)
    {
        *tab.custom_title.borrow_mut() = moved.custom_title;
    }
    update_tab_title(ui, &page, &terminal);
}
