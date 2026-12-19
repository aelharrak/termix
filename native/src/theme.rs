//! Theme CSS, terminal colors, and the desktop light/dark style.

use super::*;

/// GNOME's interface settings, only when the schema and its color-scheme key
/// exist (looking up a missing schema would abort the process).
pub(crate) fn system_style_settings() -> Option<gio::Settings> {
    const SCHEMA: &str = "org.gnome.desktop.interface";
    let schema = gio::SettingsSchemaSource::default()?.lookup(SCHEMA, true)?;
    schema
        .has_key("color-scheme")
        .then(|| gio::Settings::new(SCHEMA))
}

thread_local! {
    /// GNOME's accessibility settings, when installed (high-contrast key).
    pub(crate) static ACCESSIBILITY_SETTINGS: Option<gio::Settings> = {
        const SCHEMA: &str = "org.gnome.desktop.a11y.interface";
        gio::SettingsSchemaSource::default()
            .and_then(|source| source.lookup(SCHEMA, true))
            .filter(|schema| schema.has_key("high-contrast"))
            .map(|_| gio::Settings::new(SCHEMA))
    };
}

/// True while the desktop asks for high contrast.
pub(crate) fn desktop_high_contrast() -> bool {
    ACCESSIBILITY_SETTINGS.with(|settings| {
        settings
            .as_ref()
            .is_some_and(|settings| settings.boolean("high-contrast"))
    })
}

/// With follow_system_style, picks High Contrast when the desktop asks for
/// it, otherwise light_theme or dark_theme for its color scheme.
pub(crate) fn apply_system_style(config: &mut config::AppConfig, settings: &gio::Settings) {
    if config.follow_system_style {
        let dark = settings.string("color-scheme") == "prefer-dark";
        config.theme = if desktop_high_contrast() {
            config::Theme::HighContrast
        } else if dark {
            config.dark_theme
        } else {
            config.light_theme
        };
    }
}

pub(crate) fn hex_from_rgba(color: &gdk::RGBA) -> String {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(color.red()),
        channel(color.green()),
        channel(color.blue())
    )
}

/// VTE's 16 colors (normal then bright) for the configured theme. Built from
/// the theme's ANSI colors; bright magenta carries the accent so the prompt's
/// ❯ follows the theme. The custom theme's color0 … color15 override them.
pub(crate) fn terminal_palette(config: &config::AppConfig) -> [String; 16] {
    let palette = config.theme.palette(&config.custom_palette);
    let ansi = config.theme.ansi(&config.custom_palette);
    let (black, white) = if config::is_light(&palette.background) {
        (palette.foreground.as_str(), palette.border.as_str())
    } else {
        (palette.border.as_str(), palette.foreground.as_str())
    };
    let derived = [
        black,
        ansi.red,
        ansi.green,
        ansi.yellow,
        ansi.blue,
        ansi.magenta,
        ansi.cyan,
        white,
        ansi.dim,
        ansi.red,
        ansi.green,
        ansi.yellow,
        ansi.blue,
        palette.accent.as_str(),
        ansi.cyan,
        palette.foreground.as_str(),
    ];
    std::array::from_fn(|index| {
        let custom = &config.custom_ansi[index];
        if config.theme == config::Theme::Custom && !custom.is_empty() {
            custom.clone()
        } else {
            derived[index].to_owned()
        }
    })
}

/// WCAG 2 contrast ratio between two #RRGGBB colors (1 to 21).
pub(crate) fn contrast_ratio(first: &str, second: &str) -> f64 {
    let luminance = |hex: &str| {
        let channel = |offset: usize| {
            let value = u8::from_str_radix(hex.get(offset..offset + 2).unwrap_or("00"), 16)
                .unwrap_or(0) as f64
                / 255.0;
            if value <= 0.039_28 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
    };
    let (a, b) = (luminance(first), luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub(crate) fn apply_terminal_preferences(terminal: &Terminal, config: &config::AppConfig) {
    let ligatures = if config.ligatures {
        "#liga=1,calt=1"
    } else {
        "#liga=0,calt=0"
    };
    let font = gtk::pango::FontDescription::from_string(&format!("{} {ligatures}", config.font));
    terminal.set_font(Some(&font));
    terminal.set_scrollback_lines(config.scrollback_lines);
    terminal.set_cursor_shape(match config.cursor_shape {
        config::CursorShape::Block => vte::CursorShape::Block,
        config::CursorShape::IBeam => vte::CursorShape::Ibeam,
        config::CursorShape::Underline => vte::CursorShape::Underline,
    });
    terminal.set_cursor_blink_mode(if config.cursor_blink {
        vte::CursorBlinkMode::On
    } else {
        vte::CursorBlinkMode::Off
    });

    let palette = config.theme.palette(&config.custom_palette);
    let foreground = color_from_hex(&palette.foreground, 1.0);
    let background = color_from_hex(&palette.background, 1.0 - config.transparency);
    let colors = terminal_palette(config)
        .iter()
        .map(|color| color_from_hex(color, 1.0))
        .collect::<Vec<_>>();
    let colors = colors.iter().collect::<Vec<_>>();
    terminal.set_colors(Some(&foreground), Some(&background), &colors);
    terminal.set_color_cursor(Some(&color_from_hex(&palette.accent, 1.0)));
    // Selection uses the accent with the background as text, like the tab and focus accents.
    terminal.set_color_highlight(Some(&color_from_hex(&palette.accent, 1.0)));
    terminal.set_color_highlight_foreground(Some(&color_from_hex(&palette.background, 1.0)));
}

pub(crate) fn apply_preferences_to_notebook(notebook: &Notebook, config: &config::AppConfig) {
    fn update_tree(widget: &gtk::Widget, config: &config::AppConfig) {
        if let Ok(terminal) = widget.clone().downcast::<Terminal>() {
            apply_terminal_preferences(&terminal, config);
            return;
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            child = current.next_sibling();
            update_tree(&current, config);
        }
    }

    for page_index in 0..notebook.n_pages() {
        if let Some(page) = notebook.nth_page(Some(page_index)) {
            update_tree(&page, config);
        }
    }
}

pub(crate) fn color_from_hex(value: &str, alpha: f32) -> gdk::RGBA {
    let channel =
        |start| u8::from_str_radix(&value[start..start + 2], 16).unwrap_or(0) as f32 / 255.0;
    gdk::RGBA::new(channel(1), channel(3), channel(5), alpha.clamp(0.0, 1.0))
}

pub(crate) fn css_color(value: &str, alpha: f32) -> String {
    let color = color_from_hex(value, alpha);
    format!(
        "rgba({:.0}, {:.0}, {:.0}, {:.3})",
        color.red() * 255.0,
        color.green() * 255.0,
        color.blue() * 255.0,
        color.alpha()
    )
}

pub(crate) fn install_theme(config: &config::AppConfig) -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&scale_font_sizes(
        &theme_css(config),
        config.interface_scale,
    ));
    if let Some(display) = gdk::Display::default() {
        // Above USER priority: a full theme in ~/.config/gtk-4.0/gtk.css would otherwise
        // repaint the header bar, pane gaps, and window controls. The CSS only targets
        // TermiX windows and widgets, so other applications are unaffected.
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
        );
    }
    provider
}

/// GTK CSS ported from the Lovable "TermiX" mockup: flat colors, borders, radius,
/// and light shadows only, all derived from the five palette tokens plus ANSI colors.
/// Multiplies every `font-size: Npx` in `css` by `scale`.
pub(crate) fn scale_font_sizes(css: &str, scale: f32) -> String {
    if (scale - 1.0).abs() < f32::EPSILON {
        return css.to_owned();
    }
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("font-size: ") {
        let value_start = start + "font-size: ".len();
        out.push_str(&rest[..value_start]);
        rest = &rest[value_start..];
        let digits = rest
            .find(|character: char| !character.is_ascii_digit() && character != '.')
            .unwrap_or(rest.len());
        if let (Ok(size), true) = (
            rest[..digits].parse::<f32>(),
            rest[digits..].starts_with("px"),
        ) {
            out.push_str(&format!("{:.1}", size * scale));
            rest = &rest[digits..];
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn theme_css(config: &config::AppConfig) -> String {
    let palette = config.theme.palette(&config.custom_palette);
    let ansi = config.theme.ansi(&config.custom_palette);
    let alpha = 1.0 - config.transparency;
    let radius = u32::from(config.border_radius);

    let mut css = format!(
        "@define-color tx_bg {bg};
@define-color tx_bg_alpha {bg_alpha};
@define-color tx_surface {surface};
@define-color tx_surface_alpha {surface_alpha};
@define-color tx_fg {fg};
@define-color tx_accent {accent};
@define-color tx_border {border};
@define-color tx_red {red};

window.termix-window, window.termix-preferences {{ background: @tx_bg_alpha; color: @tx_fg; font-family: Inter, sans-serif; font-size: 13px; }}
window.termix-window, window.termix-window headerbar.termix-header {{ border-radius: 0px; border: none; outline: none; box-shadow: none; }}
headerbar.termix-header button:focus-visible, box.termix-banner button:focus-visible {{ outline: 2px solid @tx_accent; outline-offset: -2px; }}

/* Header bar */
headerbar.termix-header {{ min-height: 36px; padding: 0 6px 0 12px; background: @tx_surface_alpha; color: @tx_fg; box-shadow: none; border: none; }}
headerbar.termix-header > windowhandle, headerbar.termix-header > windowhandle > centerbox, headerbar.termix-header > windowhandle > centerbox > box {{ padding: 0; margin: 0; min-height: 0; }}
.termix-title {{ font-weight: 600; letter-spacing: -0.01em; margin-right: 8px; }}
.termix-logo {{ font-family: monospace; font-size: 10px; font-weight: 700; padding: 1px 4px; border-radius: 5px; background: @tx_accent; color: @tx_bg; }}
button.termix-icon-button {{ min-width: 26px; min-height: 26px; padding: 0; margin-top: 0; margin-bottom: 0; border-radius: 6px; color: alpha(@tx_fg, 0.75); background: none; box-shadow: none; }}
button.termix-icon-button:hover {{ background: alpha(@tx_fg, 0.09); color: @tx_fg; }}
button.termix-icon-button:disabled {{ color: alpha(@tx_fg, 0.3); }}
separator.termix-header-separator {{ min-width: 1px; margin: 10px 6px; background: @tx_border; }}
windowcontrols > button {{ min-width: 20px; min-height: 20px; margin: 8px 0 8px 6px; padding: 0; border-radius: 999px; background: alpha(@tx_fg, 0.09); color: @tx_fg; box-shadow: none; }}
windowcontrols > button > image {{ min-width: 20px; min-height: 20px; margin: 0; padding: 0; background: none; box-shadow: none; -gtk-icon-size: 10px; color: @tx_fg; opacity: 1; -gtk-icon-shadow: none; -gtk-icon-filter: none; border: none; }}
windowcontrols > button.close:hover > image {{ color: @tx_bg; }}
windowcontrols {{ margin: 0; }}
windowcontrols > button:hover {{ background: alpha(@tx_fg, 0.16); }}
windowcontrols > button.close:hover {{ background: @tx_red; color: @tx_bg; }}
windowcontrols > button.close > image {{ -gtk-icon-source: -gtk-icontheme('termix-close-symbolic'); }}
windowcontrols > button.maximize > image {{ -gtk-icon-source: -gtk-icontheme('termix-maximize-symbolic'); }}
window.maximized windowcontrols > button.maximize > image {{ -gtk-icon-source: -gtk-icontheme('termix-restore-symbolic'); }}
windowcontrols > button.minimize > image {{ -gtk-icon-source: -gtk-icontheme('termix-minimize-symbolic'); }}

/* Tabs (in the header bar) */
.termix-root, notebook, notebook > stack {{ background: transparent; }}
headerbar.termix-header {{ border-bottom: 1px solid @tx_border; }}
box.termix-tab {{ min-height: 26px; padding: 0 4px 0 0; border-radius: 6px; color: alpha(@tx_fg, 0.6); }}
button.termix-tab-select {{ min-height: 26px; padding: 0 0 0 10px; margin: 0; background: none; box-shadow: none; border: none; color: inherit; font-weight: normal; }}
box.termix-tab:hover {{ background: alpha(@tx_fg, 0.06); }}
box.termix-tab.active {{ background: @tx_bg; color: @tx_fg; box-shadow: inset 0 0 0 1px @tx_border; }}
button.termix-tab-close {{ min-width: 16px; min-height: 16px; margin: 0; padding: 0; border-radius: 4px; opacity: 0.5; background: none; box-shadow: none; color: inherit; }}
button.termix-tab-close image {{ -gtk-icon-size: 12px; }}
button.termix-tab-close:hover {{ opacity: 1; background: alpha(@tx_fg, 0.12); }}
.termix-tab-indicator {{ margin-left: 8px; font-size: 8px; color: @tx_accent; }}
.termix-tab-indicator.bell {{ color: @tx_red; }}
.termix-tab-spinner {{ margin-left: 8px; min-width: 10px; min-height: 10px; color: @tx_accent; }}
box.termix-tab.failed button.termix-tab-select {{ color: @tx_red; }}
box.termix-tab.broadcast {{ box-shadow: inset 0 0 0 1px @tx_red; color: @tx_red; }}
box.termix-tab.termix-ssh-0 {{ border-bottom: 2px solid #e5484d; }}
box.termix-tab.termix-ssh-1 {{ border-bottom: 2px solid #f76b15; }}
box.termix-tab.termix-ssh-2 {{ border-bottom: 2px solid #ffc53d; }}
box.termix-tab.termix-ssh-3 {{ border-bottom: 2px solid #46a758; }}
box.termix-tab.termix-ssh-4 {{ border-bottom: 2px solid #12a594; }}
box.termix-tab.termix-ssh-5 {{ border-bottom: 2px solid #0090ff; }}
box.termix-tab.termix-ssh-6 {{ border-bottom: 2px solid #8e4ec6; }}
box.termix-tab.termix-ssh-7 {{ border-bottom: 2px solid #d6409f; }}
box.termix-tab.termix-color-0 {{ border-bottom: 2px solid #e5484d; }}
box.termix-tab.termix-color-1 {{ border-bottom: 2px solid #f76b15; }}
box.termix-tab.termix-color-2 {{ border-bottom: 2px solid #ffc53d; }}
box.termix-tab.termix-color-3 {{ border-bottom: 2px solid #46a758; }}
box.termix-tab.termix-color-4 {{ border-bottom: 2px solid #12a594; }}
box.termix-tab.termix-color-5 {{ border-bottom: 2px solid #0090ff; }}
box.termix-tab.termix-color-6 {{ border-bottom: 2px solid #8e4ec6; }}
box.termix-tab.termix-color-7 {{ border-bottom: 2px solid #d6409f; }}
box.termix-tab.pinned {{ box-shadow: inset 2px 0 0 @tx_accent; }}
box.termix-tab.sensitive button.termix-tab-select {{ color: @tx_red; font-weight: bold; }}
box.sensitive vte-terminal {{ box-shadow: inset 0 0 0 2px @tx_red; }}
vte-terminal.locked {{ outline: 2px dashed alpha(@tx_accent, 0.7); outline-offset: -3px; }}
vte-terminal.bell-flash {{ box-shadow: inset 0 0 0 3px @tx_accent; }}
button.termix-overview-card {{ padding: 10px; border-radius: 8px; background: alpha(@tx_fg, 0.04); }}
button.termix-overview-card:hover {{ background: alpha(@tx_fg, 0.09); }}
label.termix-overview-lines {{ font-family: monospace; font-size: 10px; color: alpha(@tx_fg, 0.75); }}

/* Panes */
notebook > stack {{ padding: 6px; }}
vte-terminal {{ min-width: 160px; min-height: 64px; padding: 14px 16px; outline: 1px solid transparent; outline-offset: -1px; border-radius: {radius}px; }}
vte-terminal:focus {{ outline: 2px solid @tx_accent; outline-offset: -2px; }}
paned > separator {{ min-width: 1px; min-height: 1px; background: @tx_border; box-shadow: none; border: none; }}
paned.horizontal > separator {{ margin: 8px 4px; }}
paned.vertical > separator {{ margin: 4px 8px; }}
paned > separator:hover {{ background: @tx_accent; }}

/* Status bar */
box.termix-status {{ min-height: 30px; padding: 0 14px; border-top: 1px solid @tx_border; background: @tx_surface_alpha; color: alpha(@tx_fg, 0.7); font-family: monospace; font-size: 12px; }}
box.termix-status image {{ -gtk-icon-size: 13px; }}
.termix-status-muted {{ opacity: 0.55; margin-left: 14px; padding-left: 14px; border-left: 1px solid @tx_border; }}

/* Search panel */
popover.termix-palette > contents {{ padding: 8px; background: @tx_surface; color: @tx_fg; border: 1px solid @tx_border; border-radius: {panel_radius}px; box-shadow: 0 12px 32px -8px rgba(0, 0, 0, 0.45); }}
popover.termix-palette entry {{ min-height: 32px; border-radius: 7px; background: @tx_bg; color: @tx_fg; box-shadow: none; }}
popover.termix-palette entry:focus {{ border: 1px solid @tx_accent; box-shadow: 0 0 0 3px alpha(@tx_accent, 0.2); }}
popover.termix-palette list {{ background: none; }}
popover.termix-palette row {{ padding: 6px 10px; border-radius: 6px; background: none; color: @tx_fg; }}
popover.termix-palette row:hover, popover.termix-palette row:focus {{ background: alpha(@tx_fg, 0.08); }}
popover.termix-search > contents {{ padding: 8px; background: @tx_surface; color: @tx_fg; border: 1px solid @tx_border; border-radius: {panel_radius}px; box-shadow: 0 12px 32px -8px rgba(0, 0, 0, 0.45); }}
popover.termix-search entry {{ min-height: 30px; border-radius: 7px; background: @tx_bg; color: @tx_fg; box-shadow: none; font-family: monospace; }}
popover.termix-search entry:focus {{ border: 1px solid @tx_accent; box-shadow: 0 0 0 3px alpha(@tx_accent, 0.2); }}
popover.termix-search button.termix-icon-button {{ min-width: 26px; min-height: 26px; border-radius: 6px; }}
button.termix-toggle {{ min-height: 24px; padding: 0 8px; border-radius: 6px; font-size: 11.5px; border: 1px solid @tx_border; background: none; box-shadow: none; color: alpha(@tx_fg, 0.7); }}
button.termix-toggle:checked {{ background: alpha(@tx_accent, 0.18); border-color: @tx_accent; color: @tx_accent; }}
.termix-search-count {{ font-family: monospace; font-size: 11.5px; color: alpha(@tx_fg, 0.6); }}
.termix-recent {{ border-top: 1px solid @tx_border; padding-top: 6px; }}
.termix-recent-title {{ font-size: 10.5px; letter-spacing: 0.06em; opacity: 0.5; padding: 2px 6px 4px; }}
.termix-recent row {{ padding: 5px 8px; border-radius: 6px; font-family: monospace; font-size: 12px; background: none; }}
.termix-recent row:hover {{ background: alpha(@tx_fg, 0.08); }}
.termix-recent {{ background: none; }}

/* Preferences */
window.termix-preferences headerbar {{ background: @tx_surface; color: @tx_fg; border-bottom: 1px solid @tx_border; box-shadow: none; }}
window.termix-preferences button {{ min-height: 30px; padding: 0 14px; border-radius: 7px; font-weight: 500; background: alpha(@tx_fg, 0.09); color: @tx_fg; border: none; box-shadow: none; }}
window.termix-preferences button:hover {{ background: alpha(@tx_fg, 0.15); }}
window.termix-preferences button.suggested-action {{ background: @tx_accent; color: @tx_bg; }}
.termix-preferences-body {{ padding: 22px 28px 28px; }}
.termix-preferences-sidebar {{ background: @tx_surface; padding: 12px 8px; }}
.termix-preferences-sidebar entry {{ margin: 0 4px; }}
window.termix-preferences stacksidebar, window.termix-preferences stacksidebar list {{ background: transparent; border: none; }}
window.termix-preferences stacksidebar row {{ padding: 8px 12px; margin: 1px 4px; border-radius: 7px; color: alpha(@tx_fg, 0.8); }}
window.termix-preferences stacksidebar row:hover {{ background: alpha(@tx_fg, 0.06); }}
window.termix-preferences stacksidebar row:selected {{ background: alpha(@tx_accent, 0.18); color: @tx_fg; font-weight: 600; }}
window.termix-preferences separator {{ background: @tx_border; min-width: 1px; }}
window.termix-preferences flowboxchild {{ padding: 0; }}
.termix-card {{ padding: 14px; }}
.termix-unsaved {{ padding: 10px 16px; background: @tx_surface; border-top: 1px solid @tx_border; }}
.termix-section-title {{ font-weight: 600; font-size: 13px; }}
window.termix-preferences button.termix-swatch {{ padding: 6px; border-radius: 10px; border: 1px solid @tx_border; background: @tx_surface; font-size: 12px; font-weight: normal; }}
window.termix-preferences button.termix-swatch:hover {{ border-color: alpha(@tx_accent, 0.5); }}
window.termix-preferences button.termix-swatch:checked {{ border-color: @tx_accent; box-shadow: 0 0 0 2px alpha(@tx_accent, 0.3); }}
.termix-swatch-preview {{ min-height: 40px; padding: 7px 8px; border-radius: 6px; font-family: monospace; font-size: 11px; }}
.termix-group {{ border: 1px solid @tx_border; border-radius: 10px; background: @tx_surface; }}
.termix-row {{ min-height: 50px; padding: 8px 14px; }}
.termix-row + .termix-row {{ border-top: 1px solid @tx_border; }}
.termix-subtitle {{ font-size: 11.5px; opacity: 0.55; }}
.termix-hex {{ font-family: monospace; font-size: 12px; opacity: 0.8; min-width: 64px; }}
window.termix-preferences spinbutton, window.termix-preferences entry {{ min-height: 30px; border-radius: 7px; background: @tx_bg; color: @tx_fg; border: 1px solid @tx_border; box-shadow: none; font-family: monospace; }}
window.termix-preferences scale highlight {{ background: @tx_accent; }}
window.termix-preferences switch {{ background: @tx_border; border: none; }}
window.termix-preferences switch:checked {{ background: @tx_accent; }}
window.termix-preferences switch slider {{ background: @tx_fg; }}
window.termix-preferences switch:checked slider {{ background: @tx_bg; }}
label.termix-error {{ color: @tx_red; }}
box.termix-banner {{ padding: 6px 12px; background: alpha(@tx_red, 0.15); color: @tx_fg; border-bottom: 1px solid alpha(@tx_red, 0.5); font-size: 12px; }}

/* Terminal context menu */
popover.menu > contents {{ padding: 6px; background: @tx_surface; color: @tx_fg; border: 1px solid @tx_border; border-radius: {panel_radius}px; box-shadow: 0 12px 32px -8px rgba(0, 0, 0, 0.45); }}
popover.menu modelbutton {{ min-height: 26px; padding: 2px 10px; border-radius: 6px; color: @tx_fg; background: none; font-family: Inter, sans-serif; font-size: 13px; }}
popover.menu modelbutton:hover, popover.menu modelbutton:focus {{ background: alpha(@tx_fg, 0.08); }}
popover.menu modelbutton label {{ color: inherit; }}
popover.menu modelbutton:disabled, popover.menu modelbutton:disabled label {{ color: alpha(@tx_fg, 0.35); }}
popover.menu modelbutton accelerator {{ margin-left: 24px; color: alpha(@tx_fg, 0.45); }}
popover.menu separator {{ min-height: 1px; margin: 4px 2px; background: @tx_border; }}
",
        bg = palette.background,
        bg_alpha = css_color(&palette.background, alpha),
        surface = palette.surface,
        surface_alpha = css_color(&palette.surface, alpha),
        fg = palette.foreground,
        accent = palette.accent,
        border = palette.border,
        red = ansi.red,
        panel_radius = radius + 2,
    );

    // A profile tab is underlined in its color (names and colors are validated).
    for profile in &config.profiles {
        if !profile.color.is_empty() {
            css.push_str(&format!(
                "box.termix-tab.termix-profile-{} {{ border-bottom: 2px solid {}; }}\n",
                profile.name, profile.color
            ));
        }
    }

    // Each theme swatch previews its own background and border.
    for theme in config::Theme::ALL {
        let swatch = theme.palette(&config.custom_palette);
        css.push_str(&format!(
            ".swatch-{} {{ background: {}; border: 1px solid {}; }}\n",
            theme.name(),
            swatch.background,
            swatch.border
        ));
    }
    css
}

pub(crate) fn update_theme(provider: &gtk::CssProvider, config: &config::AppConfig) {
    provider.load_from_string(&scale_font_sizes(
        &theme_css(config),
        config.interface_scale,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_only_pixel_font_sizes() {
        assert_eq!(
            scale_font_sizes("a {{ font-size: 12px; }} b {{ font-size: 1em; }}", 1.5),
            "a {{ font-size: 18.0px; }} b {{ font-size: 1em; }}"
        );
        assert_eq!(
            scale_font_sizes("x {{ font-size: 10px }}", 1.0),
            "x {{ font-size: 10px }}"
        );
    }

    #[test]
    fn contrast_ratio_matches_wcag_examples() {
        assert!((contrast_ratio("#000000", "#ffffff") - 21.0).abs() < 0.01);
        assert!((contrast_ratio("#ffffff", "#ffffff") - 1.0).abs() < 0.01);
        assert!((contrast_ratio("#777777", "#ffffff") - 4.48).abs() < 0.01);
    }

    /// Text must stay readable in every theme: WCAG AA (4.5:1) for normal
    /// text, AAA (7:1) everywhere in High Contrast, and 3:1 for colored output.
    #[test]
    fn every_theme_has_readable_text() {
        for theme in config::Theme::ALL {
            let config = config::AppConfig {
                theme,
                ..config::AppConfig::default()
            };
            let palette = theme.palette(&config.custom_palette);
            let colors = terminal_palette(&config);
            let text = contrast_ratio(&palette.foreground, &palette.background);
            assert!(text >= 4.5, "{}: text contrast {text:.2}", theme.name());
            // Red, green, yellow, blue, magenta, cyan: normal and bright.
            for index in [1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14] {
                let ratio = contrast_ratio(&colors[index], &palette.background);
                let minimum = if theme == config::Theme::HighContrast {
                    7.0
                } else {
                    3.0
                };
                assert!(
                    ratio >= minimum,
                    "{}: color{index} {} contrast {ratio:.2}",
                    theme.name(),
                    colors[index]
                );
            }
        }
    }

    #[test]
    fn custom_colors_override_the_custom_theme_only() {
        let mut config = config::AppConfig {
            theme: config::Theme::Custom,
            ..config::AppConfig::default()
        };
        config.custom_ansi[1] = "#123456".to_owned();
        assert_eq!(terminal_palette(&config)[1], "#123456");
        config.theme = config::Theme::Dracula;
        assert_ne!(terminal_palette(&config)[1], "#123456");
    }
}
