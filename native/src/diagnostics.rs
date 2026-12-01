//! Crash reports and the About window.
//!
//! A panic writes a report (version, message, location, backtrace) to
//! `$XDG_STATE_HOME/termix/crash.log` and leaves a marker; the next start
//! shows a banner pointing at the report. About shows the versions of TermiX,
//! GTK, and VTE and the session details, ready to paste into a bug report.

use super::*;
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf};

/// Reports beyond this size are started over, so the log cannot grow forever.
const MAX_LOG_BYTES: u64 = 1024 * 1024;

pub(crate) fn state_directory() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|directory| directory.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local").join("state"))
        .join("termix")
}

fn crash_log() -> PathBuf {
    state_directory().join("crash.log")
}

fn crash_marker() -> PathBuf {
    state_directory().join("crashed")
}

/// Versions and session details for bug reports.
pub(crate) fn system_information() -> String {
    // SAFETY: plain getters of constants compiled into libvte.
    let vte = unsafe {
        (
            vte::ffi::vte_get_major_version(),
            vte::ffi::vte_get_minor_version(),
            vte::ffi::vte_get_micro_version(),
        )
    };
    // SAFETY: a static string owned by libvte ("+BIDI +GNUTLS +ICU -SIXEL …").
    let features = unsafe { glib::GStr::from_ptr(vte::ffi::vte_get_features()) }.to_string();
    let backend = gdk::Display::default()
        .map(|display| display.type_().name().to_string())
        .unwrap_or_else(|| "none".to_owned());
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| "-".to_owned());
    format!(
        "TermiX {}\nGTK {}.{}.{}\nVTE {}.{}.{} ({features})\nDisplay: {backend}\nSession: {} ({})\nShell: {}\nLanguage: {}\nFlatpak: {}",
        env!("CARGO_PKG_VERSION"),
        gtk::major_version(),
        gtk::minor_version(),
        gtk::micro_version(),
        vte.0,
        vte.1,
        vte.2,
        variable("XDG_SESSION_TYPE"),
        variable("XDG_CURRENT_DESKTOP"),
        sandbox::user_shell(),
        variable("LANG"),
        if sandbox::in_flatpak() { "yes" } else { "no" },
    )
}

/// Writes crash reports. Call once, early; the default hook still runs after.
pub(crate) fn install_crash_handler() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!(
            "=== TermiX {} crashed at {} (unix time)\n{info}\n\nBacktrace:\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs()),
            std::backtrace::Backtrace::force_capture(),
        );
        let _ = fs::create_dir_all(state_directory());
        let path = crash_log();
        let too_big = fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_LOG_BYTES);
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(!too_big)
            .write(true)
            .truncate(too_big)
            .mode(0o600)
            .open(&path)
        {
            let _ = file.write_all(report.as_bytes());
        }
        let _ = fs::write(crash_marker(), b"");
        default_hook(info);
    }));
}

/// The crash report path when the previous run crashed (once per crash).
pub(crate) fn take_crash_notice() -> Option<PathBuf> {
    fs::remove_file(crash_marker()).ok()?;
    Some(crash_log())
}

/// About TermiX, with the system information under "System".
pub(crate) fn show_about(window: &ApplicationWindow) {
    let about = gtk::AboutDialog::builder()
        .transient_for(window)
        .modal(true)
        .program_name("TermiX")
        .version(env!("CARGO_PKG_VERSION"))
        .comments(tr("A lightweight, customizable native desktop terminal"))
        .license_type(gtk::License::MitX11)
        .logo_icon_name("utilities-terminal")
        .authors(["Amine El Harrak and TermiX contributors"])
        .system_information(system_information())
        .build();
    about.present();
}

/// Buttons under `widget` that show only an icon and have no tooltip. TermiX
/// gives every icon button a tooltip and the same accessible label, so a
/// missing tooltip means a screen reader would only say "button".
pub(crate) fn unlabeled_buttons(widget: &gtk::Widget) -> Vec<String> {
    let mut missing = Vec::new();
    // GTK's own window controls carry their own accessible names.
    if widget.css_name() == "windowcontrols" {
        return missing;
    }
    if let Some(button) = widget.downcast_ref::<Button>() {
        let has_text = button.label().is_some_and(|label| !label.is_empty())
            || button
                .child()
                .is_some_and(|child| child.is::<Label>() || child.is::<GtkBox>());
        let has_tooltip = button.tooltip_text().is_some_and(|text| !text.is_empty());
        if !has_text && !has_tooltip {
            missing.push(format!(
                "{} (icon {})",
                button.css_classes().join("."),
                button.icon_name().unwrap_or_default()
            ));
        }
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        missing.extend(unlabeled_buttons(&current));
    }
    missing
}

/// TERMIX_CHECK_A11Y: once the window is shown, report unlabeled buttons on
/// standard error and exit (status 3 when some are found). Used by test-ui.sh.
/// Widgets of type `T` under `widget` (popovers included), in tree order.
fn descendants<T: IsA<gtk::Widget>>(widget: &gtk::Widget, found: &mut Vec<T>) {
    if let Ok(typed) = widget.clone().downcast::<T>() {
        found.push(typed);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        child = current.next_sibling();
        descendants(&current, found);
    }
}

/// TERMIX_CHECK_LAYOUT: two seconds after start, prints each pane's size,
/// opens the search panel from the narrowest pane, and exits with 4 when
/// a pane is under its minimum size or the panel leaves the window.
pub(crate) fn check_layout_and_exit(window: &ApplicationWindow) {
    let window = window.clone();
    glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
        let mut terminals: Vec<Terminal> = Vec::new();
        descendants(window.upcast_ref(), &mut terminals);
        let mut fits = !terminals.is_empty();
        for terminal in &terminals {
            eprintln!(
                "TERMIX_LAYOUT pane {}x{}",
                terminal.width(),
                terminal.height()
            );
            fits &= terminal.width() >= 160 && terminal.height() >= 64;
        }
        let Some(narrowest) = terminals.iter().min_by_key(|terminal| terminal.width()) else {
            std::process::exit(4);
        };
        crate::search::show_search(narrowest);
        glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
            let mut popovers: Vec<gtk::Popover> = Vec::new();
            descendants(window.upcast_ref(), &mut popovers);
            let panel = popovers
                .iter()
                .find(|popover| popover.has_css_class("termix-search"))
                // Its content: the popover's own bounds include its shadow.
                .and_then(|popover| popover.child()?.compute_bounds(&window));
            match panel {
                Some(bounds) => {
                    eprintln!(
                        "TERMIX_LAYOUT search {}..{} of {}",
                        bounds.x(),
                        bounds.x() + bounds.width(),
                        window.width()
                    );
                    fits &= bounds.x() >= 0.0
                        && bounds.x() + bounds.width() <= window.width() as f32
                        && bounds.width() > 0.0;
                }
                None => {
                    eprintln!("TERMIX_LAYOUT search panel not found");
                    fits = false;
                }
            }
            std::process::exit(if fits { 0 } else { 4 });
        });
    });
}

pub(crate) fn check_accessibility_and_exit(window: &ApplicationWindow) {
    let window = window.clone();
    glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
        let missing = unlabeled_buttons(window.upcast_ref());
        for button in &missing {
            eprintln!("TERMIX_A11Y_MISSING {button}");
        }
        std::process::exit(if missing.is_empty() { 0 } else { 3 });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_vte_features_for_bug_reports() {
        let information = system_information();
        // "VTE 0.84.1 (+BIDI +GNUTLS +ICU +SYSTEMD)": the build features say,
        // among others, whether sixel images can show.
        let vte_line = information
            .lines()
            .find(|line| line.starts_with("VTE "))
            .unwrap();
        assert!(
            vte_line.contains("(+") || vte_line.contains("(-"),
            "{vte_line}"
        );
    }
}
