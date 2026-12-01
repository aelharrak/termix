//! Search in all tabs (Ctrl+Shift+G): the recent lines of every pane of the
//! window in one filterable list; choosing one switches to its tab and
//! highlights the line.

use super::*;

/// Lines taken from each pane, newest first, and in total.
const LINES_PER_PANE: i64 = 500;
const MAX_ROWS: usize = 3000;

/// The last `LINES_PER_PANE` non-empty lines of `terminal`, newest first.
fn recent_lines(terminal: &Terminal) -> Vec<String> {
    let (_, cursor_row) = terminal.cursor_position();
    let first = (cursor_row - LINES_PER_PANE).max(0);
    terminal
        .text_range_format(
            vte::Format::Text,
            first,
            0,
            cursor_row,
            terminal.column_count(),
        )
        .0
        .map(|text| {
            text.lines()
                .rev()
                .map(str::trim_end)
                .filter(|line| !line.trim().is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn show_search_all_tabs(notebook: &Notebook, tabs: &TabRegistry, ui: &UiState) {
    let Some(anchor) = active_terminal(ui) else {
        return;
    };
    let mut found: Vec<(gtk::Widget, Terminal, String)> = Vec::new();
    for (page, _) in tabs.borrow().iter() {
        let mut terminals = Vec::new();
        collect_terminals(page, &mut terminals);
        for terminal in terminals {
            for line in recent_lines(&terminal) {
                found.push((page.clone(), terminal.clone(), line));
            }
        }
    }
    found.truncate(MAX_ROWS);
    if found.is_empty() {
        anchor.error_bell();
        return;
    }
    let titles = ui.header_tabs.borrow().clone();
    let rows = found
        .iter()
        .map(|(page, _, line)| {
            let title = titles
                .iter()
                .find(|(known, _)| known == page)
                .map(|(_, tab)| tab.title.text().to_string())
                .unwrap_or_default();
            (line.clone(), title)
        })
        .collect();
    let notebook = notebook.clone();
    let tabs = tabs.clone();
    // Panes whose highlight came from an earlier pick, cleared on the next.
    let highlighted: std::rc::Rc<std::cell::RefCell<Vec<Terminal>>> = Default::default();
    show_picker(
        &anchor,
        "Search in all tabs",
        "Type to filter the lines of every tab",
        rows,
        move |index, _| {
            let Some((page, terminal, line)) = found.get(index) else {
                return;
            };
            if let Some(number) = notebook.page_num(page) {
                notebook.set_current_page(Some(number));
            }
            terminal.grab_focus();
            for previous in highlighted.borrow_mut().drain(..) {
                previous.search_set_regex(None, 0);
            }
            // Highlight the line with the terminal's own search — in every
            // pane of the window, since VTE marks the matches it shows.
            let pattern = glib::Regex::escape_string(line);
            if let Ok(regex) = vte::Regex::for_search(&pattern, PCRE2_MULTILINE) {
                let mut terminals = Vec::new();
                for (page, _) in tabs.borrow().iter() {
                    collect_terminals(page, &mut terminals);
                }
                for marked in terminals {
                    marked.search_set_regex(Some(&regex), 0);
                    highlighted.borrow_mut().push(marked);
                }
                terminal.search_set_wrap_around(true);
                terminal.search_find_previous();
            }
        },
    );
}
