//! Presentation mode, for sharing a screen: larger terminal text, and paths
//! and Git details hidden from the status bar, tab titles, and the prompts.
//! The shells check `TERMIX_PRESENTATION_FILE` at each prompt, so the change
//! shows from the next prompt on.

use super::*;
use std::{cell::Cell, path::PathBuf};

/// Terminal text grows by this factor while presenting.
const SCALE: f64 = 1.5;

thread_local! {
    static PRESENTING: Cell<bool> = const { Cell::new(false) };
    /// The font scale before presentation mode was toggled on, so toggling
    /// off restores it exactly (float math would otherwise drift).
    static BASE_SCALE: Cell<f64> = const { Cell::new(1.0) };
}

pub(crate) fn is_presenting() -> bool {
    PRESENTING.get()
}

/// The flag file the shell integrations look for (one per TermiX process).
pub(crate) fn presentation_file() -> PathBuf {
    sandbox::runtime_directory().join(format!("presentation-{}", std::process::id()))
}

/// The last component of `path`, what a presenting title or prompt shows.
pub(crate) fn folder_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/".to_owned())
}

/// win.presentation-mode: on or off for every window.
pub(crate) fn toggle_presentation() {
    let presenting = !PRESENTING.get();
    PRESENTING.set(presenting);
    let file = presentation_file();
    if presenting {
        let _ = std::fs::create_dir_all(sandbox::runtime_directory());
        let _ = std::fs::write(&file, b"");
    } else {
        let _ = std::fs::remove_file(&file);
    }
    for context in all_window_contexts() {
        let mut terminals = Vec::new();
        collect_terminals(context.notebook.upcast_ref(), &mut terminals);
        for terminal in terminals {
            let scale = terminal.font_scale();
            if presenting {
                BASE_SCALE.set(scale);
                terminal.set_font_scale(scale * SCALE);
            } else {
                terminal.set_font_scale(BASE_SCALE.get());
            }
        }
        announce(
            &context.notebook,
            tr(if presenting {
                "Presentation mode on"
            } else {
                "Presentation mode off"
            }),
        );
    }
}

/// New terminals start at the presentation size while presenting.
pub(crate) fn apply_presentation(terminal: &Terminal) {
    if is_presenting() {
        terminal.set_font_scale(BASE_SCALE.get() * SCALE);
    }
}
