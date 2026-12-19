//! Confirmation before closing a pane, tab, or window while a program such
//! as vim, ssh, or a build still runs in it (`confirm_close`).

use super::*;

/// Foreground programs of the terminals under `widget`, sorted, without duplicates.
pub(crate) fn running_programs(ui: &UiState, widget: &gtk::Widget) -> Vec<String> {
    let mut terminals = Vec::new();
    collect_terminals(widget, &mut terminals);
    let pids = ui.shell_pids.borrow();
    let mut programs = terminals
        .iter()
        .filter_map(|terminal| {
            pids.iter()
                .find(|(weak, _)| weak.upgrade().as_ref() == Some(terminal))
                .and_then(|(_, pid)| process::foreground_program_of(terminal, *pid))
        })
        .collect::<Vec<_>>();
    programs.sort();
    programs.dedup();
    programs
}

/// Runs `close` at once when nothing runs under `widget` (or confirmation is
/// off); otherwise asks first, naming the running programs.
pub(crate) fn confirm_close(
    ui: &UiState,
    widget: &gtk::Widget,
    question: &'static str,
    close: impl FnOnce() + 'static,
) {
    let programs = if ui.config.borrow().confirm_close {
        running_programs(ui, widget)
    } else {
        Vec::new()
    };
    if programs.is_empty() {
        close();
        return;
    }
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(tr(question))
        .detail(tr("Still running: {}").replacen("{}", &programs.join(", "), 1))
        .buttons([tr("Cancel"), tr("Close")])
        .cancel_button(0)
        .default_button(0)
        .build();
    let window = widget.root().and_downcast::<gtk::Window>();
    dialog.choose(window.as_ref(), gio::Cancellable::NONE, move |answer| {
        if answer == Ok(1) {
            close();
        }
    });
}

/// Asks before the window closes while programs run in it. Connect before
/// other close-request handlers: returning Stop keeps them from running.
pub(crate) fn confirm_window_close(window: &ApplicationWindow, ui: &UiState, notebook: &Notebook) {
    let confirmed = std::rc::Rc::new(std::cell::Cell::new(false));
    let (ui, notebook) = (ui.clone(), notebook.clone());
    window.connect_close_request(move |window| {
        if confirmed.get()
            || !ui.config.borrow().confirm_close
            || running_programs(&ui, notebook.upcast_ref()).is_empty()
        {
            return glib::Propagation::Proceed;
        }
        let (window, confirmed) = (window.clone(), confirmed.clone());
        confirm_close(
            &ui,
            notebook.upcast_ref(),
            "Close this window?",
            move || {
                confirmed.set(true);
                window.close();
            },
        );
        glib::Propagation::Stop
    });
}
