//! TermiX's own symbolic icons.
//!
//! A user icon theme can replace standard names such as `view-dual-symbolic`
//! with unrelated artwork, so the header, tabs, search panel, and window
//! controls use these app-specific names instead. GTK recolors `-symbolic`
//! SVGs with the CSS `color`, so every icon follows the TermiX theme.

use gtk::{gdk, glib};
use std::{fs, io, path::PathBuf};

const SVG_HEADER: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">"#;

/// (icon name, SVG body). Fill-only shapes: symbolic recoloring paints fills.
const ICONS: &[(&str, &str)] = &[
    (
        "termix-search-symbolic",
        r#"<path fill-rule="evenodd" d="M7 2a5 5 0 1 0 0 10A5 5 0 0 0 7 2zm0 1.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7z"/><path d="M10.4 9.34 14.06 13 13 14.06 9.34 10.4z"/>"#,
    ),
    (
        "termix-split-columns-symbolic",
        r#"<path fill-rule="evenodd" d="M2 2h12v12H2zm1.5 1.5v9h3.75v-9zm5.25 0v9h3.75v-9z"/>"#,
    ),
    (
        "termix-split-rows-symbolic",
        r#"<path fill-rule="evenodd" d="M2 2h12v12H2zm1.5 1.5v3.75h9V3.5zm0 5.25v3.75h9V8.75z"/>"#,
    ),
    (
        "termix-settings-symbolic",
        r#"<path fill-rule="evenodd" d="M8 4.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7zm0 2a1.5 1.5 0 1 1 0 3 1.5 1.5 0 0 1 0-3z"/><path d="M7.25 1h1.5v3h-1.5zm0 11h1.5v3h-1.5zM1 7.25h3v1.5H1zm11 0h3v1.5h-3z"/><path transform="rotate(45 8 8)" d="M7.25 1h1.5v3h-1.5zm0 11h1.5v3h-1.5zM1 7.25h3v1.5H1zm11 0h3v1.5h-3z"/>"#,
    ),
    (
        "termix-add-symbolic",
        r#"<path d="M7.25 3h1.5v4.25H13v1.5H8.75V13h-1.5V8.75H3v-1.5h4.25z"/>"#,
    ),
    ("termix-remove-symbolic", r#"<path d="M3 7.25h10v1.5H3z"/>"#),
    (
        "termix-close-symbolic",
        r#"<path d="M3.94 2.88 8 6.94l4.06-4.06 1.06 1.06L9.06 8l4.06 4.06-1.06 1.06L8 9.06l-4.06 4.06-1.06-1.06L6.94 8 2.88 3.94z"/>"#,
    ),
    (
        "termix-maximize-symbolic",
        r#"<path fill-rule="evenodd" d="M4 4h8v8H4zm1.5 1.5v5h5v-5z"/>"#,
    ),
    (
        "termix-restore-symbolic",
        r#"<path fill-rule="evenodd" d="M6 3h7v7h-2V8.5h.5v-4h-4V5H6zM3 6h7v7H3zm1.5 1.5v4h4v-4z"/>"#,
    ),
    (
        "termix-minimize-symbolic",
        r#"<path d="M4 7.25h8v1.5H4z"/>"#,
    ),
    (
        "termix-up-symbolic",
        r#"<path d="M8 4.94 13.06 10 12 11.06l-4-4-4 4L2.94 10z"/>"#,
    ),
    (
        "termix-down-symbolic",
        r#"<path d="M8 11.06 2.94 6 4 4.94l4 4 4-4L13.06 6z"/>"#,
    ),
    (
        "termix-folder-symbolic",
        r#"<path fill-rule="evenodd" d="M1.5 3h4.75l1.5 1.5h6.75V13h-13zM3 6v5.5h10V6z"/>"#,
    ),
];

/// Writes the icons to `$XDG_DATA_HOME/termix/icons` (only when changed) and
/// adds that directory to the display's icon search path. Returns Ok only
/// when every icon was written, so the caller can decide whether to add the
/// search path.
pub fn install() {
    let directory = glib::user_data_dir().join("termix").join("icons");
    if let Err(error) = write_icons(&directory) {
        eprintln!("TermiX: could not install icons: {error}");
        return;
    }
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_search_path(&directory);
    }
}

fn write_icons(directory: &PathBuf) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    for (name, body) in ICONS {
        let path = directory.join(format!("{name}.svg"));
        let svg = format!("{SVG_HEADER}{body}</svg>\n");
        if fs::read_to_string(&path).is_ok_and(|installed| installed == svg) {
            continue;
        }
        let temporary = path.with_extension(format!("svg.{}.tmp", std::process::id()));
        fs::write(&temporary, svg)?;
        fs::rename(temporary, path)?;
    }
    Ok(())
}
