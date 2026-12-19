//! Output alerts (`alert_pattern`): while a pane is out of view, new lines
//! matching the pattern mark its tab and send one notification, until the
//! tab is looked at again.

use super::*;
use std::cell::{Cell, RefCell};

/// At most this many new rows are checked per change, so a flood of output
/// costs little.
const MAX_ROWS: i64 = 200;

thread_local! {
    /// The compiled pattern and its source, rebuilt when the setting changes.
    static PATTERN: RefCell<(String, Option<glib::Regex>)> = RefCell::default();
}

/// The compiled `alert_pattern` (case-insensitive), or None when empty or invalid.
fn compiled(pattern: &str) -> Option<glib::Regex> {
    PATTERN.with_borrow_mut(|(source, regex)| {
        if source != pattern {
            *source = pattern.to_owned();
            *regex = if pattern.is_empty() {
                None
            } else {
                glib::Regex::new(
                    pattern,
                    glib::RegexCompileFlags::CASELESS,
                    glib::RegexMatchFlags::DEFAULT,
                )
                .ok()
                .flatten()
            };
        }
        regex.clone()
    })
}

/// True when `pattern` is empty or a valid regular expression.
pub(crate) fn valid_alert_pattern(pattern: &str) -> bool {
    pattern.is_empty()
        || glib::Regex::new(
            pattern,
            glib::RegexCompileFlags::CASELESS,
            glib::RegexMatchFlags::DEFAULT,
        )
        .ok()
        .flatten()
        .is_some()
}

/// Watches `terminal` (in `page`) for lines matching the alert pattern.
pub(crate) fn watch_for_alerts(terminal: &Terminal, page: &gtk::Widget) {
    let scanned = Cell::new(-1_i64);
    let alerted = std::rc::Rc::new(Cell::new(false));
    // Looking at the pane again re-arms the alert.
    {
        let alerted = alerted.clone();
        terminal.connect_map(move |_| alerted.set(false));
    }
    let page = page.downgrade();
    terminal.connect_contents_changed(move |terminal| {
        let (_, cursor_row) = terminal.cursor_position();
        let window_active = terminal
            .root()
            .and_downcast::<gtk::Window>()
            .is_some_and(|window| window.is_active());
        let in_view = terminal.is_mapped() && window_active;
        let first = scanned.get().max(cursor_row - MAX_ROWS) + 1;
        scanned.set(cursor_row - 1);
        if in_view || alerted.get() || first > cursor_row - 1 {
            return;
        }
        let Some(context) = window_context(terminal) else {
            return;
        };
        let Some(regex) = compiled(&context.ui.config.borrow().alert_pattern) else {
            return;
        };
        // Complete lines only: the cursor row may still be growing.
        let text = terminal
            .text_range_format(
                vte::Format::Text,
                first as _,
                0,
                cursor_row - 1,
                terminal.column_count(),
            )
            .0
            .map(|text| text.to_string())
            .unwrap_or_default();
        let Some(line) = text.lines().find(|line| {
            regex
                .match_(
                    glib::GString::from(*line).as_gstr(),
                    glib::RegexMatchFlags::DEFAULT,
                )
                .is_ok_and(|found| found.matches())
        }) else {
            return;
        };
        alerted.set(true);
        if let Some(page) = page.upgrade() {
            mark_tab(&context.ui, &page, true);
        }
        let line = line.trim();
        announce(terminal, &tr("Alert: {}").replacen("{}", line, 1));
        send_notification(
            &tr("Alert: {}").replacen("{}", &context.ui.config.borrow().alert_pattern, 1),
            &glib::markup_escape_text(line),
            Some(terminal),
            false,
        );
    });
}
