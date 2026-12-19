//! Custom palette import and export. Import reads base16 schemes (YAML),
//! iTerm2 `.itermcolors` files, and TermiX's own `[theme.custom]` section;
//! export writes that section.

use super::*;

fn hex(value: &str) -> Option<String> {
    let value = value
        .trim()
        .trim_matches(['"', '\''])
        .trim_start_matches('#');
    (value.len() == 6 && value.chars().all(|character| character.is_ascii_hexdigit()))
        .then(|| format!("#{}", value.to_ascii_lowercase()))
}

/// "key: value" or "key = value" pairs of a simple YAML or INI file.
fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| {
        // " #" starts a comment; "#" right after a quote or "=" is a color.
        let line = line.find(" #").map_or(line, |comment| &line[..comment]);
        let (key, value) = line.split_once(':').or_else(|| line.split_once('='))?;
        Some((key.trim(), value.trim()))
    })
}

/// base16: background base00, surface base01, border base02, foreground
/// base05, accent base0D (blue).
fn parse_base16(text: &str) -> Option<config::Palette> {
    let find = |name: &str| {
        pairs(text).find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| hex(value))?)
    };
    Some(config::Palette {
        background: find("base00")?,
        foreground: find("base05")?,
        accent: find("base0D")?,
        surface: find("base01")?,
        border: find("base02")?,
    })
}

/// TermiX `[theme.custom]`: background, foreground, accent, surface, border.
fn parse_termix(text: &str) -> Option<config::Palette> {
    let find =
        |name: &str| pairs(text).find_map(|(key, value)| (key == name).then(|| hex(value))?);
    Some(config::Palette {
        background: find("background")?,
        foreground: find("foreground")?,
        accent: find("accent")?,
        surface: find("surface")?,
        border: find("border")?,
    })
}

/// The color of `<key>NAME</key><dict>…Red/Green/Blue Component…</dict>` in
/// an iTerm2 property list.
fn iterm_color(text: &str, name: &str) -> Option<String> {
    let start = text.find(&format!("<key>{name}</key>"))?;
    let dict = &text[start..];
    let dict = &dict[..dict.find("</dict>")?];
    let component = |channel: &str| -> Option<u8> {
        let after = &dict[dict.find(&format!("<key>{channel} Component</key>"))?..];
        let value = &after[after.find("<real>")? + 6..];
        let value: f64 = value[..value.find("</real>")?].trim().parse().ok()?;
        Some((value.clamp(0.0, 1.0) * 255.0).round() as u8)
    };
    Some(format!(
        "#{:02x}{:02x}{:02x}",
        component("Red")?,
        component("Green")?,
        component("Blue")?
    ))
}

/// iTerm2: background, foreground, accent from ANSI blue, surface from
/// ANSI black, border from bright black.
fn parse_itermcolors(text: &str) -> Option<config::Palette> {
    Some(config::Palette {
        background: iterm_color(text, "Background Color")?,
        foreground: iterm_color(text, "Foreground Color")?,
        accent: iterm_color(text, "Ansi 4 Color")?,
        surface: iterm_color(text, "Ansi 0 Color")?,
        border: iterm_color(text, "Ansi 8 Color")?,
    })
}

/// base16 slot for each terminal color 0 … 15.
const BASE16_ANSI: [&str; 16] = [
    "base00", "base08", "base0B", "base0A", "base0D", "base0E", "base0C", "base05", "base03",
    "base08", "base0B", "base0A", "base0D", "base0E", "base0C", "base07",
];

/// The 16 terminal colors of a scheme, when the file defines all of them.
pub(crate) fn parse_ansi(text: &str) -> Option<[String; 16]> {
    let colors: Vec<String> = if text.contains("<plist") {
        (0..16)
            .map(|index| iterm_color(text, &format!("Ansi {index} Color")))
            .collect::<Option<_>>()?
    } else {
        let find = |name: &str| {
            pairs(text)
                .find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| hex(value))?)
        };
        BASE16_ANSI
            .iter()
            .map(|name| find(name))
            .collect::<Option<Vec<_>>>()
            .or_else(|| {
                (0..16)
                    .map(|index| find(&format!("color{index}")))
                    .collect()
            })?
    };
    colors.try_into().ok()
}

pub(crate) fn parse_palette(text: &str) -> Option<config::Palette> {
    if text.contains("<plist") {
        parse_itermcolors(text)
    } else {
        parse_base16(text).or_else(|| parse_termix(text))
    }
}

pub(crate) fn export_palette(palette: &config::Palette, ansi: &[String; 16]) -> String {
    let colors = ansi
        .iter()
        .enumerate()
        .map(|(index, color)| format!("color{index} = \"{color}\"\n"))
        .collect::<String>();
    format!(
        "# TermiX custom palette; import it in Preferences or paste it into config.ini.\n[theme.custom]\nbackground = \"{}\"\nforeground = \"{}\"\naccent = \"{}\"\nsurface = \"{}\"\nborder = \"{}\"\n",
        palette.background, palette.foreground, palette.accent, palette.surface, palette.border
    ) + &colors
}

/// Import… and Export… buttons for the custom palette color buttons
/// (background, foreground, accent, surface, border).
pub(crate) fn palette_io_row(
    dialog: &gtk::Window,
    buttons: Vec<gtk::ColorDialogButton>,
    ansi_buttons: Vec<gtk::ColorDialogButton>,
    message: &Label,
) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let import = Button::with_label(tr("Import…"));
    let export = Button::with_label(tr("Export…"));
    import.set_tooltip_text(Some(tr(
        "base16 YAML, iTerm2 .itermcolors, or TermiX palette",
    )));
    row.append(&import);
    row.append(&export);
    let buttons = std::rc::Rc::new(buttons);
    let ansi_buttons = std::rc::Rc::new(ansi_buttons);
    {
        let (dialog, buttons, message) = (dialog.clone(), buttons.clone(), message.clone());
        let ansi_buttons = ansi_buttons.clone();
        import.connect_clicked(move |_| {
            let (buttons, message) = (buttons.clone(), message.clone());
            let ansi_buttons = ansi_buttons.clone();
            gtk::FileDialog::new().open(Some(&dialog), gio::Cancellable::NONE, move |file| {
                let Ok(file) = file else {
                    return;
                };
                let text = file
                    .load_contents(gio::Cancellable::NONE)
                    .map(|(bytes, _)| String::from_utf8_lossy(&bytes).into_owned())
                    .unwrap_or_default();
                if let Some(ansi) = parse_ansi(&text) {
                    for (button, color) in ansi_buttons.iter().zip(ansi.iter()) {
                        button.set_rgba(&color_from_hex(color, 1.0));
                    }
                }
                let Some(palette) = parse_palette(&text) else {
                    message.set_text(tr("No palette found in this file."));
                    return;
                };
                let colors = [
                    &palette.background,
                    &palette.foreground,
                    &palette.accent,
                    &palette.surface,
                    &palette.border,
                ];
                for (button, color) in buttons.iter().zip(colors) {
                    button.set_rgba(&color_from_hex(color, 1.0));
                }
                message.set_text("");
            });
        });
    }
    {
        let (dialog, message) = (dialog.clone(), message.clone());
        export.connect_clicked(move |_| {
            let colors = buttons
                .iter()
                .map(|button| hex_from_rgba(&button.rgba()))
                .collect::<Vec<_>>();
            let ansi: [String; 16] =
                std::array::from_fn(|index| hex_from_rgba(&ansi_buttons[index].rgba()));
            let palette = config::Palette {
                background: colors[0].clone(),
                foreground: colors[1].clone(),
                accent: colors[2].clone(),
                surface: colors[3].clone(),
                border: colors[4].clone(),
            };
            let file_dialog = gtk::FileDialog::new();
            file_dialog.set_initial_name(Some("termix-palette.ini"));
            let message = message.clone();
            file_dialog.save(Some(&dialog), gio::Cancellable::NONE, move |file| {
                let Ok(file) = file else {
                    return;
                };
                if let Err(error) = file.replace_contents(
                    export_palette(&palette, &ansi).as_bytes(),
                    None,
                    false,
                    gio::FileCreateFlags::PRIVATE,
                    gio::Cancellable::NONE,
                ) {
                    message.set_text(&format!("{}: {error}", tr("Could not export the palette")));
                }
            });
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_files_never_give_invalid_colors() {
        let fragments = [
            "base00: ",
            "base05: ",
            "base0D: ",
            "base01: ",
            "base02: ",
            "\"282a36\"",
            "background = ",
            "\"#ffffff\"",
            "<plist>",
            "<key>Background Color</key><dict>",
            "<key>Red Component</key><real>",
            "0.5",
            "</real>",
            "</dict>",
            "\n",
        ];
        for input in crate::fuzz::inputs(3, 3000, &fragments) {
            if let Some(palette) = parse_palette(&input) {
                for color in [
                    &palette.background,
                    &palette.foreground,
                    &palette.accent,
                    &palette.surface,
                    &palette.border,
                ] {
                    assert!(config::valid_color(color), "input: {input:?} gave {color}");
                }
            }
        }
    }

    fn sample() -> config::Palette {
        config::Palette {
            background: "#282a36".to_owned(),
            foreground: "#f8f8f2".to_owned(),
            accent: "#bd93f9".to_owned(),
            surface: "#21222c".to_owned(),
            border: "#44475a".to_owned(),
        }
    }

    #[test]
    fn reads_base16_schemes() {
        let yaml = "scheme: \"Test\"\nbase00: \"282a36\"\nbase01: \"21222c\"\nbase02: \"44475a\"\n\
                    base05: \"F8F8F2\" # text\nbase0D: \"bd93f9\"\n";
        assert_eq!(parse_palette(yaml), Some(sample()));
    }

    #[test]
    fn export_and_import_round_trip() {
        let ansi: [String; 16] = std::array::from_fn(|index| format!("#0000{index:02x}"));
        let text = export_palette(&sample(), &ansi);
        assert_eq!(parse_palette(&text), Some(sample()));
        assert_eq!(parse_ansi(&text), Some(ansi));
    }

    #[test]
    fn base16_gives_all_sixteen_colors() {
        let yaml = (0..16)
            .map(|index| format!("base{index:02X}: \"{index:02x}{index:02x}{index:02x}\"\n"))
            .collect::<String>();
        let ansi = parse_ansi(&yaml).unwrap();
        assert_eq!(ansi[1], "#080808");
        assert_eq!(ansi[4], "#0d0d0d");
        assert_eq!(ansi[15], "#070707");
    }

    #[test]
    fn reads_iterm_colors() {
        let color = |name: &str, r: f64, g: f64, b: f64| {
            format!(
                "<key>{name}</key><dict><key>Blue Component</key><real>{b}</real>\
                 <key>Green Component</key><real>{g}</real>\
                 <key>Red Component</key><real>{r}</real></dict>"
            )
        };
        let plist = format!(
            "<plist><dict>{}{}{}{}{}</dict></plist>",
            color("Ansi 0 Color", 0.0, 0.0, 0.0),
            color("Ansi 4 Color", 0.0, 0.0, 1.0),
            color("Ansi 8 Color", 0.5, 0.5, 0.5),
            color("Background Color", 1.0, 1.0, 1.0),
            color("Foreground Color", 0.2, 0.2, 0.2),
        );
        let palette = parse_palette(&plist).unwrap();
        assert_eq!(palette.background, "#ffffff");
        assert_eq!(palette.accent, "#0000ff");
        assert_eq!(palette.border, "#808080");
    }

    #[test]
    fn rejects_files_without_a_palette() {
        assert_eq!(parse_palette("hello"), None);
    }
}
