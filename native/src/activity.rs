//! Finished-command notifications.

use super::*;

/// Commands shorter than this never notify.
pub(crate) const NOTIFY_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

/// Follows each shell's foreground program. When one that ran for at least
/// NOTIFY_AFTER ends while its pane is not in view (window inactive, or the
/// pane's tab hidden), sends a desktop notification.
pub(crate) fn track_finished_commands(ui: &UiState, window: &ApplicationWindow) {
    let shells = ui.shell_pids.borrow().clone();
    let mut jobs = ui.running_jobs.borrow_mut();
    jobs.retain(|pid, _| shells.iter().any(|(_, known)| known == pid));
    for (weak, pid) in shells {
        let Some(terminal) = weak.upgrade() else {
            continue;
        };
        let foreground = process::foreground_program_of(&terminal, pid);
        match (jobs.get(&pid).cloned(), foreground) {
            (None, Some(program)) => {
                jobs.insert(pid, (program, std::time::Instant::now()));
            }
            (Some((running, _)), Some(program)) if running != program => {
                jobs.insert(pid, (program, std::time::Instant::now()));
            }
            (Some((program, started)), None) => {
                jobs.remove(&pid);
                let elapsed = started.elapsed();
                let in_view = window.is_active() && terminal.is_mapped();
                // The prompt has written the status by now (it runs as soon as
                // the program ends; this check runs once a second).
                let summary = finished_summary(&program, last_command(&terminal));
                if elapsed >= NOTIFY_AFTER {
                    // Screen readers hear it even when the pane is in view.
                    announce(window, &summary);
                }
                if elapsed >= NOTIFY_AFTER && !in_view {
                    let directory = terminal_directory(&terminal)
                        .map(|path| display_directory(&path))
                        .unwrap_or_default();
                    notify_command_finished(&summary, elapsed, &directory, &terminal);
                }
            }
            _ => {}
        }
    }
}

/// "cargo finished", or "cargo failed (code 101)" when the shell reported a failure.
pub(crate) fn finished_summary(program: &str, result: Option<CommandResult>) -> String {
    match result {
        Some(result) if result.status != 0 => tr("{} failed (code {})")
            .replacen("{}", program, 1)
            .replacen("{}", &result.status.to_string(), 1),
        _ => tr("{} finished").replacen("{}", program, 1),
    }
}

/// Sends a notification through org.freedesktop.Notifications directly, so it
/// works without an installed desktop file.
pub(crate) fn notify_command_finished(
    summary: &str,
    elapsed: std::time::Duration,
    directory: &str,
    terminal: &Terminal,
) {
    let body = format!(
        "{} — {}",
        format_duration(elapsed),
        glib::markup_escape_text(directory)
    );
    send_notification(summary, &body, Some(terminal), true);
}

thread_local! {
    /// Notification id → the pane it is about, for clicks on the notification.
    static NOTIFIED: std::cell::RefCell<std::collections::HashMap<u32, glib::WeakRef<Terminal>>> =
        std::cell::RefCell::default();
    /// Kept for the life of the process: dropping it unsubscribes.
    static LISTENING: std::cell::RefCell<Option<gio::SignalSubscription>> =
        std::cell::RefCell::default();
}

/// Brings `terminal` into view: its window, its tab, and the focus.
fn show_terminal(terminal: &Terminal) {
    let Some(context) = window_context(terminal) else {
        return;
    };
    if let Some(page) = tab_page_of(terminal.upcast_ref())
        && let Some(number) = context.notebook.page_num(&page)
    {
        context.notebook.set_current_page(Some(number));
    }
    if let Some(window) = terminal.root().and_downcast::<gtk::Window>() {
        window.present();
    }
    terminal.grab_focus();
}

/// Clicking one of TermiX's notifications (its default action) shows the pane.
fn listen_for_clicks(connection: &gio::DBusConnection) {
    LISTENING.with_borrow_mut(|subscription| {
        if subscription.is_some() {
            return;
        }
        *subscription = Some(connection.subscribe_to_signal(
            Some("org.freedesktop.Notifications"),
            Some("org.freedesktop.Notifications"),
            Some("ActionInvoked"),
            Some("/org/freedesktop/Notifications"),
            None,
            gio::DBusSignalFlags::NONE,
            |signal| {
                let Some((id, action)) = signal.parameters.get::<(u32, String)>() else {
                    return;
                };
                // The entry stays, so both actions keep working; stale ones
                // are pruned when the next notification is sent.
                let terminal =
                    NOTIFIED.with_borrow(|notified| notified.get(&id).and_then(|w| w.upgrade()));
                let Some(terminal) = terminal else {
                    return;
                };
                match action.as_str() {
                    "default" => show_terminal(&terminal),
                    "copy-output" => match last_output(&terminal) {
                        Some(output) if !output.is_empty() => {
                            terminal.clipboard().set_text(&output);
                            announce(&terminal, tr("Output copied"));
                        }
                        _ => announce(&terminal, tr("No output to copy")),
                    },
                    _ => {}
                }
            },
        ));
    });
}

/// `body` may use the server's small markup subset: escape text first. With
/// `target`, clicking the notification shows that pane; `copy_output` adds a
/// "Copy output" action that copies the pane's last command output.
pub(crate) fn send_notification(
    summary: &str,
    body: &str,
    target: Option<&Terminal>,
    copy_output: bool,
) {
    let Ok(connection) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return;
    };
    let mut actions = Vec::<String>::new();
    if target.is_some() {
        listen_for_clicks(&connection);
        actions = vec!["default".to_owned(), tr("Show").to_owned()];
        if copy_output {
            actions.push("copy-output".to_owned());
            actions.push(tr("Copy output").to_owned());
        }
    }
    let hints = std::collections::HashMap::<String, glib::Variant>::new();
    let parameters = (
        "TermiX",
        0_u32,
        "utilities-terminal",
        summary,
        body,
        actions,
        hints,
        8000_i32,
    )
        .to_variant();
    let target = target.map(|terminal| terminal.downgrade());
    connection.call(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&parameters),
        None,
        gio::DBusCallFlags::NONE,
        -1,
        gio::Cancellable::NONE,
        move |result| match result {
            Ok(reply) => {
                if let (Some((id,)), Some(target)) = (reply.get::<(u32,)>(), target) {
                    NOTIFIED.with_borrow_mut(|notified| {
                        // Forget panes that closed since, so the map stays small.
                        notified.retain(|_, weak| weak.upgrade().is_some());
                        notified.insert(id, target);
                    });
                }
            }
            Err(error) => eprintln!("TermiX: could not send a notification: {error}"),
        },
    );
}

/// "42 s", "3 min 05 s", "1 h 02 min".
pub(crate) fn format_duration(elapsed: std::time::Duration) -> String {
    let seconds = elapsed.as_secs();
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min {:02} s", seconds / 60, seconds % 60),
        _ => format!("{} h {:02} min", seconds / 3600, seconds % 3600 / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn summaries_say_when_a_command_failed() {
        let failed = CommandResult {
            status: 101,
            duration_ms: 0,
        };
        assert_eq!(
            finished_summary("cargo", Some(failed)),
            "cargo failed (code 101)"
        );
        assert_eq!(finished_summary("cargo", None), "cargo finished");
    }

    #[test]
    fn formats_command_durations() {
        assert_eq!(format_duration(Duration::from_secs(42)), "42 s");
        assert_eq!(format_duration(Duration::from_secs(185)), "3 min 05 s");
        assert_eq!(format_duration(Duration::from_secs(3720)), "1 h 02 min");
    }
}
