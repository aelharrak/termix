use std::{fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Dark,
    Light,
    Dracula,
    Nord,
    Catppuccin,
    Gruvbox,
    TokyoNight,
    HighContrast,
    Custom,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub surface: String,
    pub border: String,
}

impl Theme {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().replace('-', "").as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            "dracula" => Some(Self::Dracula),
            "nord" => Some(Self::Nord),
            "catppuccin" | "catppuccinmocha" => Some(Self::Catppuccin),
            "gruvbox" => Some(Self::Gruvbox),
            "tokyonight" => Some(Self::TokyoNight),
            "highcontrast" | "contrast" => Some(Self::HighContrast),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Dracula => "dracula",
            Self::Nord => "nord",
            Self::Catppuccin => "catppuccin",
            Self::Gruvbox => "gruvbox",
            Self::TokyoNight => "tokyo-night",
            Self::HighContrast => "high-contrast",
            Self::Custom => "custom",
        }
    }

    pub const ALL: [Self; 9] = [
        Self::Dark,
        Self::Light,
        Self::Dracula,
        Self::Nord,
        Self::Catppuccin,
        Self::Gruvbox,
        Self::TokyoNight,
        Self::HighContrast,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Dracula => "Dracula",
            Self::Nord => "Nord",
            Self::Catppuccin => "Catppuccin",
            Self::Gruvbox => "Gruvbox",
            Self::TokyoNight => "Tokyo Night",
            Self::HighContrast => "High Contrast",
            Self::Custom => "Custom",
        }
    }

    pub fn palette(self, custom: &Palette) -> Palette {
        let colors = match self {
            Self::Dark => ("#16181c", "#e3e5e8", "#5aa9ff", "#101114", "#2a2d33"),
            Self::Light => ("#fbfbfa", "#2b2d31", "#2f6fdf", "#f0efec", "#dedcd7"),
            Self::Dracula => ("#282a36", "#f8f8f2", "#bd93f9", "#21222c", "#3a3c4e"),
            Self::Nord => ("#2e3440", "#d8dee9", "#88c0d0", "#272c36", "#3b4252"),
            Self::Catppuccin => ("#1e1e2e", "#cdd6f4", "#cba6f7", "#181825", "#313244"),
            Self::Gruvbox => ("#282828", "#ebdbb2", "#fe8019", "#1d2021", "#3c3836"),
            Self::TokyoNight => ("#1a1b26", "#c0caf5", "#7aa2f7", "#16161e", "#292e42"),
            Self::HighContrast => ("#000000", "#ffffff", "#ffd700", "#000000", "#ffffff"),
            Self::Custom => return custom.clone(),
        };
        Palette {
            background: colors.0.to_owned(),
            foreground: colors.1.to_owned(),
            accent: colors.2.to_owned(),
            surface: colors.3.to_owned(),
            border: colors.4.to_owned(),
        }
    }

    /// Terminal accent colors; a custom palette borrows Dark or Light by background luminance.
    pub fn ansi(self, custom: &Palette) -> Ansi {
        let colors = match self {
            Self::Custom if is_light(&custom.background) => return Self::Light.ansi(custom),
            Self::Custom => return Self::Dark.ansi(custom),
            Self::Dark => [
                "#ff6b6b", "#69db7c", "#ffd43b", "#74c0fc", "#e599f7", "#66d9e8", "#6b717b",
            ],
            Self::Light => [
                "#c92a2a", "#2b8a3e", "#a86a00", "#1c64d1", "#9c36b5", "#0b7285", "#8a8d93",
            ],
            Self::Dracula => [
                "#ff5555", "#50fa7b", "#f1fa8c", "#8be9fd", "#ff79c6", "#8be9fd", "#6272a4",
            ],
            Self::Nord => [
                "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#8fbcbb", "#616e88",
            ],
            Self::Catppuccin => [
                "#f38ba8", "#a6e3a1", "#f9e2af", "#89b4fa", "#f5c2e7", "#94e2d5", "#6c7086",
            ],
            Self::Gruvbox => [
                "#fb4934", "#b8bb26", "#fabd2f", "#83a598", "#d3869b", "#8ec07c", "#928374",
            ],
            Self::TokyoNight => [
                "#f7768e", "#9ece6a", "#e0af68", "#7aa2f7", "#bb9af7", "#7dcfff", "#565f89",
            ],
            Self::HighContrast => [
                "#ff6060", "#00ff00", "#ffff00", "#80c0ff", "#ff80ff", "#00ffff", "#c0c0c0",
            ],
        };
        Ansi {
            red: colors[0],
            green: colors[1],
            yellow: colors[2],
            blue: colors[3],
            magenta: colors[4],
            cyan: colors[5],
            dim: colors[6],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ansi {
    pub red: &'static str,
    pub green: &'static str,
    pub yellow: &'static str,
    pub blue: &'static str,
    pub magenta: &'static str,
    pub cyan: &'static str,
    pub dim: &'static str,
}

pub fn is_light(color: &str) -> bool {
    if !valid_color(color) {
        return false;
    }
    let channel =
        |start: usize| u8::from_str_radix(&color[start..start + 2], 16).unwrap_or(0) as f32;
    0.299 * channel(1) + 0.587 * channel(3) + 0.114 * channel(5) > 150.0
}

/// Relative luminance of a color (0.0 = black, 1.0 = white), per WCAG 2.0.
fn relative_luminance(color: &str) -> f32 {
    let channel = |start: usize| {
        let value = u8::from_str_radix(&color[start..start + 2], 16).unwrap_or(0) as f32 / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

/// WCAG 2.1 AA contrast ratio between two colors. Returns 0.0 when either
/// color is invalid.
pub fn contrast_ratio(foreground: &str, background: &str) -> f32 {
    if !valid_color(foreground) || !valid_color(background) {
        return 0.0;
    }
    let lighter = relative_luminance(foreground).max(relative_luminance(background));
    let darker = relative_luminance(foreground).min(relative_luminance(background));
    (lighter + 0.05) / (darker + 0.05)
}

/// True when the custom palette meets the WCAG 2.1 AA minimum (4.5:1) between
/// foreground and background.
pub fn custom_palette_has_good_contrast(palette: &Palette) -> bool {
    contrast_ratio(&palette.foreground, &palette.background) >= 4.5
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppConfig {
    pub font: String,
    pub scrollback_lines: i64,
    pub theme: Theme,
    pub transparency: f32,
    /// Size of the interface text (tabs, menus, Preferences), 0.75 to 2.
    pub interface_scale: f32,
    pub border_radius: u8,
    pub ligatures: bool,
    pub cursor_shape: CursorShape,
    pub cursor_blink: bool,
    /// Copy selected text to the clipboard as soon as it is selected.
    pub copy_on_select: bool,
    /// Reopen the previous tabs, splits, and directories at launch.
    pub restore_session: bool,
    /// Restored splits keep their saved divider positions instead of
    /// starting equal.
    pub keep_pane_sizes: bool,
    /// Restored panes show their last lines from the previous session
    /// (off by default: they may hold secrets and are stored on disk).
    pub restore_contents: bool,
    /// Ask before closing a pane, tab, or window while a program runs in it.
    pub confirm_close: bool,
    /// Flash the pane's outline when a program rings the bell.
    pub visual_bell: bool,
    /// Regular expression: a matching line in a pane out of view marks its tab
    /// and sends a notification. Empty turns alerts off.
    pub alert_pattern: String,
    /// SSH hosts (`prod-*`, comma or space separated) whose palette tabs
    /// open as sensitive: red outline, no broadcast, contents never saved.
    pub sensitive_hosts: String,
    /// Use light_theme or dark_theme following the desktop's light/dark style.
    pub follow_system_style: bool,
    pub light_theme: Theme,
    pub dark_theme: Theme,
    /// Command for Ctrl+click on `file:line`, with {file}, {line}, {column};
    /// empty detects VS Code, VSCodium, Zed, or Sublime Text.
    pub editor: String,
    pub custom_palette: Palette,
    /// `[theme.custom]` color0 … color15: the custom theme's 16 terminal
    /// colors; an empty entry keeps the color derived from the palette.
    pub custom_ansi: [String; 16],
    /// Status bar items, in order: directory git command encoding shell size.
    pub status_bar: String,
    /// `[keybindings]`: action name → GTK accelerator, e.g. ("new-tab", "<Control>t").
    /// Names and accelerators are checked when the window builds its shortcuts.
    pub keybindings: Vec<(String, String)>,
    /// `[commands]`: favorite commands, name → command line, run from the palette.
    pub commands: Vec<(String, String)>,
    /// `[profile.NAME]` sections, in file order.
    pub profiles: Vec<Profile>,
}

/// A named way to open a tab: a command typed into the new shell, a start
/// directory, and a color marking its header tab.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub command: String,
    pub directory: String,
    pub color: String,
    /// Production-like: a red frame, and confirmation before pasting or
    /// broadcasting into the tab.
    pub sensitive: bool,
}

/// Format of config.ini this TermiX writes; older files are migrated on load.
pub const CONFIG_VERSION: u32 = 1;

/// Status bar items TermiX knows, and the default order.
pub const STATUS_ITEMS: [&str; 6] = ["directory", "git", "command", "encoding", "shell", "size"];
pub const DEFAULT_STATUS_BAR: &str = "directory git command encoding shell size";

/// Space-separated known status items, each at most once (empty hides all).
pub fn valid_status_bar(value: &str) -> bool {
    let items = value.split_whitespace().collect::<Vec<_>>();
    items.iter().all(|item| STATUS_ITEMS.contains(item))
        && items
            .iter()
            .enumerate()
            .all(|(index, item)| !items[..index].contains(item))
}

/// Favorite command names: shown in the palette and written as INI keys.
pub fn valid_command_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 40
        && name.trim() == name
        && !name.starts_with(['#', ';'])
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || " -_.:/+()".contains(character))
}

/// Profile names appear in CSS classes and action targets: keep them simple.
pub fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '-' || character == '_'
        })
}

/// Free text typed or passed as a single argument: any printable text up to
/// 200 characters; control characters (newlines included) are rejected.
fn valid_text(value: &str) -> bool {
    value.len() <= 200 && !value.chars().any(char::is_control)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Block,
    IBeam,
    Underline,
}

impl CursorShape {
    pub const ALL: [Self; 3] = [Self::Block, Self::IBeam, Self::Underline];

    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "block" => Some(Self::Block),
            "ibeam" | "bar" => Some(Self::IBeam),
            "underline" => Some(Self::Underline),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::IBeam => "ibeam",
            Self::Underline => "underline",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Block => "Block",
            Self::IBeam => "Bar",
            Self::Underline => "Underline",
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            font: "JetBrains Mono 10".to_owned(),
            scrollback_lines: 10_000,
            theme: Theme::Catppuccin,
            transparency: 0.0,
            interface_scale: 1.0,
            border_radius: 10,
            ligatures: true,
            cursor_shape: CursorShape::Block,
            cursor_blink: true,
            copy_on_select: false,
            restore_session: true,
            keep_pane_sizes: false,
            restore_contents: false,
            confirm_close: true,
            visual_bell: true,
            alert_pattern: String::new(),
            sensitive_hosts: String::new(),
            custom_ansi: Default::default(),
            status_bar: DEFAULT_STATUS_BAR.to_owned(),
            follow_system_style: false,
            light_theme: Theme::Light,
            dark_theme: Theme::Catppuccin,
            editor: String::new(),
            keybindings: Vec::new(),
            commands: Vec::new(),
            profiles: Vec::new(),
            custom_palette: Palette {
                background: "#131419".to_owned(),
                foreground: "#e8e9ed".to_owned(),
                accent: "#a9d77c".to_owned(),
                surface: "#191a20".to_owned(),
                border: "#292b33".to_owned(),
            },
        }
    }
}

impl AppConfig {
    /// The config plus one message per ignored line, for the window banner.
    pub fn load_with_warnings() -> (Self, Vec<String>) {
        let path = config_path();
        match fs::read_to_string(&path) {
            Ok(contents) => Self::parse_with_warnings(&contents),
            Err(error) => (Self::load_missing(&path, error), Vec::new()),
        }
    }

    pub fn path() -> PathBuf {
        config_path()
    }

    /// Defaults when the file cannot be read; a missing file is created with them.
    fn load_missing(path: &std::path::Path, error: io::Error) -> Self {
        let defaults = Self::default();
        if error.kind() != io::ErrorKind::NotFound {
            eprintln!("TermiX: could not read {}: {error}", path.display());
            return defaults;
        }
        if let Some(parent) = path.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            eprintln!("TermiX: could not create config directory: {error}");
            return defaults;
        }
        if let Err(error) = fs::write(path, defaults.to_ini()) {
            eprintln!("TermiX: could not write default config: {error}");
        }
        defaults
    }

    #[cfg(test)]
    fn parse(contents: &str) -> Self {
        Self::parse_with_warnings(contents).0
    }

    /// Reads every line; values that are invalid, out of range, or unknown are
    /// ignored (the default stays) and reported as "line N: …" messages.
    /// Settings from config.ini text, with one warning per ignored line.
    pub fn parse_with_warnings(contents: &str) -> (Self, Vec<String>) {
        let mut config = Self::default();
        let mut warnings = Vec::new();
        let mut section = "";

        for (index, line) in contents.lines().enumerate() {
            let number = index + 1;
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = &line[1..line.len() - 1];
                continue;
            }
            let Some((key, raw_value)) = line.split_once('=') else {
                warnings.push(format!("line {number}: expected key = value"));
                continue;
            };
            let key = key.trim();
            let value = raw_value.trim().trim_matches('"').trim_matches('\'');
            // Free-text sections keep inner quotes: strip only one surrounding pair.
            let text_value = unquote(raw_value);
            let accepted = if section.is_empty() && key == "config_version" {
                match value.parse::<u32>() {
                    Ok(version) if version > CONFIG_VERSION => {
                        warnings.push(format!(
                            "line {number}: written by a newer TermiX (format {version}); some settings may be ignored"
                        ));
                        true
                    }
                    Ok(_) => true,
                    Err(_) => false,
                }
            } else if section == "keybindings" {
                let valid =
                    valid_profile_name(key) && !text_value.is_empty() && valid_text(text_value);
                if valid {
                    config.keybindings.retain(|(action, _)| action != key);
                    config
                        .keybindings
                        .push((key.to_owned(), text_value.to_owned()));
                }
                valid
            } else if section == "commands" {
                let valid =
                    valid_command_name(key) && !text_value.is_empty() && valid_text(text_value);
                if valid {
                    config.commands.retain(|(name, _)| name != key);
                    config
                        .commands
                        .push((key.to_owned(), text_value.to_owned()));
                }
                valid
            } else if let Some(name) = section.strip_prefix("profile.") {
                config.parse_profile_line(name, key, text_value)
            } else {
                config.parse_setting(section, key, value)
            };
            if !accepted {
                warnings.push(format!(
                    "line {number}: ignored [{section}] {key} = {}",
                    raw_value.trim()
                ));
            }
        }
        (config, warnings)
    }

    fn parse_profile_line(&mut self, name: &str, key: &str, value: &str) -> bool {
        if !valid_profile_name(name) || !valid_text(value) {
            return false;
        }
        let index = match self
            .profiles
            .iter()
            .position(|profile| profile.name == name)
        {
            Some(index) => index,
            None => {
                self.profiles.push(Profile {
                    name: name.to_owned(),
                    ..Profile::default()
                });
                self.profiles.len() - 1
            }
        };
        let profile = &mut self.profiles[index];
        match key {
            "command" => profile.command = value.to_owned(),
            "directory" => profile.directory = value.to_owned(),
            "color" if valid_color(value) => profile.color = value.to_ascii_lowercase(),
            "sensitive" if value == "true" || value == "false" => {
                profile.sensitive = value == "true";
            }
            _ => return false,
        }
        true
    }

    /// One `[terminal]` or `[theme.custom]` line; false when not applied.
    fn parse_setting(&mut self, section: &str, key: &str, value: &str) -> bool {
        let boolean = || value.parse::<bool>().ok();
        match (section, key) {
            ("terminal", "font") if valid_font(value) => self.font = value.to_owned(),
            ("terminal", "scrollback_lines") => match value.parse::<i64>() {
                Ok(lines) if (100..=1_000_000).contains(&lines) => self.scrollback_lines = lines,
                _ => return false,
            },
            ("terminal", "theme") => match Theme::parse(value) {
                Some(theme) => self.theme = theme,
                None => return false,
            },
            ("terminal", "transparency") => match value.parse::<f32>() {
                // Rounded as written back (two decimals), so files round-trip.
                Ok(level) if level.is_finite() && (0.0..=0.45).contains(&level) => {
                    self.transparency = (level * 100.0).round() / 100.0
                }
                _ => return false,
            },
            ("terminal", "interface_scale") => match value.parse::<f32>() {
                Ok(scale) if scale.is_finite() && (0.75..=2.0).contains(&scale) => {
                    self.interface_scale = (scale * 100.0).round() / 100.0
                }
                _ => return false,
            },
            ("terminal", "border_radius") => match value.parse::<u8>() {
                Ok(radius) if radius <= 16 => self.border_radius = radius,
                _ => return false,
            },
            ("terminal", "ligatures") => match boolean() {
                Some(enabled) => self.ligatures = enabled,
                None => return false,
            },
            ("terminal", "cursor_shape") => match CursorShape::parse(value) {
                Some(shape) => self.cursor_shape = shape,
                None => return false,
            },
            ("terminal", "cursor_blink") => match boolean() {
                Some(enabled) => self.cursor_blink = enabled,
                None => return false,
            },
            ("terminal", "copy_on_select") => match boolean() {
                Some(enabled) => self.copy_on_select = enabled,
                None => return false,
            },
            ("terminal", "sensitive_hosts") if value.len() <= 200 && valid_text(value) => {
                self.sensitive_hosts = value.to_owned();
            }
            ("terminal", "alert_pattern") if value.len() <= 200 && valid_text(value) => {
                self.alert_pattern = value.to_owned();
            }
            ("terminal", "visual_bell") => match boolean() {
                Some(enabled) => self.visual_bell = enabled,
                None => return false,
            },
            ("terminal", "confirm_close") => match boolean() {
                Some(enabled) => self.confirm_close = enabled,
                None => return false,
            },
            ("terminal", "restore_session") => match boolean() {
                Some(enabled) => self.restore_session = enabled,
                None => return false,
            },
            ("terminal", "restore_contents") => match boolean() {
                Some(enabled) => self.restore_contents = enabled,
                None => return false,
            },
            ("terminal", "keep_pane_sizes") => match boolean() {
                Some(enabled) => self.keep_pane_sizes = enabled,
                None => return false,
            },
            ("terminal", "follow_system_style") => match boolean() {
                Some(enabled) => self.follow_system_style = enabled,
                None => return false,
            },
            ("terminal", "light_theme") => match Theme::parse(value) {
                Some(theme) => self.light_theme = theme,
                None => return false,
            },
            ("terminal", "dark_theme") => match Theme::parse(value) {
                Some(theme) => self.dark_theme = theme,
                None => return false,
            },
            // Editor commands may contain quoted paths (e.g. `code --goto "{file}:{line}:{column}"`),
            // so they allow quotes and backslashes; control characters are still rejected.
            ("terminal", "editor") if value.is_empty() || valid_editor(value) => {
                self.editor = value.to_owned()
            }
            ("theme.custom", "background") if valid_color(value) => {
                self.custom_palette.background = value.to_ascii_lowercase();
                if !custom_palette_has_good_contrast(&self.custom_palette) {
                    return false;
                }
            }
            ("theme.custom", "foreground") if valid_color(value) => {
                self.custom_palette.foreground = value.to_ascii_lowercase();
                if !custom_palette_has_good_contrast(&self.custom_palette) {
                    return false;
                }
            }
            ("theme.custom", "accent") if valid_color(value) => {
                self.custom_palette.accent = value.to_ascii_lowercase()
            }
            ("theme.custom", "surface") if valid_color(value) => {
                self.custom_palette.surface = value.to_ascii_lowercase()
            }
            ("theme.custom", "border") if valid_color(value) => {
                self.custom_palette.border = value.to_ascii_lowercase()
            }
            ("theme.custom", key)
                if key
                    .strip_prefix("color")
                    .and_then(|index| index.parse::<usize>().ok())
                    .is_some_and(|index| index < 16 && key == format!("color{index}"))
                    && valid_color(value) =>
            {
                let index = key["color".len()..].parse::<usize>().unwrap_or_default();
                self.custom_ansi[index] = value.to_ascii_lowercase();
            }
            ("terminal", "status_bar") if valid_status_bar(value) => {
                self.status_bar = value.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            _ => return false,
        }
        true
    }

    pub fn save(&self) -> io::Result<()> {
        let path = config_path();
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "config path has no parent")
        })?;
        fs::create_dir_all(parent)?;
        let temporary = path.with_extension("ini.tmp");
        fs::write(&temporary, self.ini_text())?;
        fs::rename(temporary, path)
    }

    fn to_ini(&self) -> String {
        // Pre-allocate enough for the header plus every setting line.
        let mut text = String::with_capacity(1024);
        text.push_str("# TermiX preferences; install any font family used below (including Nerd Fonts).\nconfig_version = ");
        text.push_str(&CONFIG_VERSION.to_string());
        text.push_str("\n\n[terminal]\nfont = \"");
        text.push_str(&self.font);
        text.push_str("\"\nscrollback_lines = ");
        text.push_str(&self.scrollback_lines.to_string());
        text.push_str("\ntheme = \"");
        text.push_str(self.theme.name());
        text.push_str("\"\ntransparency = ");
        text.push_str(&self.transparency.to_string());
        text.push_str("\ninterface_scale = ");
        text.push_str(&self.interface_scale.to_string());
        text.push_str("\nborder_radius = ");
        text.push_str(&self.border_radius.to_string());
        text.push_str("\nligatures = ");
        text.push_str(&self.ligatures.to_string());
        text.push_str("\ncursor_shape = \"");
        text.push_str(self.cursor_shape.name());
        text.push_str("\"\ncursor_blink = ");
        text.push_str(&self.cursor_blink.to_string());
        text.push_str("\ncopy_on_select = ");
        text.push_str(&self.copy_on_select.to_string());
        text.push_str("\nrestore_session = ");
        text.push_str(&self.restore_session.to_string());
        text.push_str("\nkeep_pane_sizes = ");
        text.push_str(&self.keep_pane_sizes.to_string());
        text.push_str("\nrestore_contents = ");
        text.push_str(&self.restore_contents.to_string());
        text.push_str("\nconfirm_close = ");
        text.push_str(&self.confirm_close.to_string());
        text.push_str("\nvisual_bell = ");
        text.push_str(&self.visual_bell.to_string());
        text.push_str("\nalert_pattern = \"");
        text.push_str(&self.alert_pattern);
        text.push_str("\"\nsensitive_hosts = \"");
        text.push_str(&self.sensitive_hosts);
        text.push_str("\"\nstatus_bar = \"");
        text.push_str(&self.status_bar);
        text.push_str("\"\nfollow_system_style = ");
        text.push_str(&self.follow_system_style.to_string());
        text.push_str("\nlight_theme = \"");
        text.push_str(self.light_theme.name());
        text.push_str("\"\ndark_theme = \"");
        text.push_str(self.dark_theme.name());
        text.push_str("\"\neditor = \"");
        text.push_str(&self.editor);
        text.push_str("\"\n\n[theme.custom]\nbackground = \"");
        text.push_str(&self.custom_palette.background);
        text.push_str("\"\nforeground = \"");
        text.push_str(&self.custom_palette.foreground);
        text.push_str("\"\naccent = \"");
        text.push_str(&self.custom_palette.accent);
        text.push_str("\"\nsurface = \"");
        text.push_str(&self.custom_palette.surface);
        text.push_str("\"\nborder = \"");
        text.push_str(&self.custom_palette.border);
        text.push_str("\"\n");
        text.push_str(&self.ansi_lines());
        text.push_str(&self.extra_sections());
        text
    }

    /// color0 … color15 lines of `[theme.custom]` that are set.
    fn ansi_lines(&self) -> String {
        let mut text = String::new();
        for (index, color) in self.custom_ansi.iter().enumerate() {
            if !color.is_empty() {
                text.push_str("color");
                text.push_str(&index.to_string());
                text.push_str(" = \"");
                text.push_str(color);
                text.push_str("\"\n");
            }
        }
        text
    }

    /// `[keybindings]` and `[profile.NAME]`, written only when used.
    fn extra_sections(&self) -> String {
        let mut text = String::new();
        if !self.keybindings.is_empty() {
            text.push_str("\n[keybindings]\n");
            for (action, accelerator) in &self.keybindings {
                text.push_str(action);
                text.push_str(" = \"");
                text.push_str(accelerator);
                text.push_str("\"\n");
            }
        }
        if !self.commands.is_empty() {
            text.push_str("\n[commands]\n");
            for (name, command) in &self.commands {
                text.push_str(name);
                text.push_str(" = \"");
                text.push_str(command);
                text.push_str("\"\n");
            }
        }
        for profile in &self.profiles {
            text.push_str("\n[profile.");
            text.push_str(&profile.name);
            text.push_str("]\n");
            // command is always written, so a profile with no values survives a save.
            text.push_str("command = \"");
            text.push_str(&profile.command);
            text.push_str("\"\n");
            for (key, value) in [("directory", &profile.directory), ("color", &profile.color)] {
                if !value.is_empty() {
                    text.push_str(key);
                    text.push_str(" = \"");
                    text.push_str(value);
                    text.push_str("\"\n");
                }
            }
            if profile.sensitive {
                text.push_str("sensitive = true\n");
            }
        }
        text
    }

    /// Full config.ini text: header plus extra sections.
    pub(crate) fn ini_text(&self) -> String {
        self.to_ini()
    }
}

/// Removes one pair of surrounding quotes, keeping quotes inside the value
/// (`"ssh -o 'X=1' host"` stays intact).
fn unquote(raw: &str) -> &str {
    let raw = raw.trim();
    for quote in ['"', '\''] {
        if raw.len() >= 2 && raw.starts_with(quote) && raw.ends_with(quote) {
            return &raw[1..raw.len() - 1];
        }
    }
    raw
}

pub fn valid_font(font: &str) -> bool {
    !font.is_empty()
        && font.len() <= 100
        && font
            .chars()
            .all(|character| !character.is_control() && character != '"' && character != '\\')
}

/// Editor commands may use quotes to group arguments with spaces, so quotes
/// and backslashes are allowed; control characters are still rejected.
pub fn valid_editor(editor: &str) -> bool {
    !editor.is_empty() && editor.len() <= 200 && !editor.chars().any(char::is_control)
}

pub fn valid_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|digit| digit.is_ascii_hexdigit())
}

fn config_path() -> PathBuf {
    gtk::glib::user_config_dir()
        .join("termix")
        .join("config.ini")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_files_parse_and_round_trip() {
        let fragments = [
            "[terminal]\n",
            "[keybindings]\n",
            "[commands]\n",
            "color5 = ",
            "color15 = ",
            "status_bar = ",
            "\"git size directory\"",
            "Run tests = ",
            "\"cargo test -- --nocapture\"",
            "[profile.web]\n",
            "[theme.custom]\n",
            "font = ",
            "theme = ",
            "\"dracula\"",
            "scrollback_lines = ",
            "99999999999999999999",
            "color = ",
            "\"#ff00ff\"",
            "true",
            "new-tab = ",
            "\"<Control>t\"",
            "command = ",
            "directory = ",
            "transparency = ",
            "0.3",
            "interface_scale = ",
            "1.255",
            "0.399",
            "editor = ",
            "\n",
        ];
        for input in crate::fuzz::inputs(1, 3000, &fragments) {
            let (config, _) = AppConfig::parse_with_warnings(&input);
            assert_eq!(
                AppConfig::parse(&config.to_ini()),
                config,
                "input: {input:?}"
            );
        }
    }

    #[test]
    fn parses_every_setting() {
        let config = AppConfig::parse(
            "# comment\n\
             [terminal]\n\
             font = \"Fira Code 11\"\n\
             scrollback_lines = 5000\n\
             theme = \"tokyo-night\"\n\
             transparency = 0.25\n\
             border_radius = 6\n\
             ligatures = false\n\
             cursor_shape = \"bar\"\n\
             cursor_blink = false\n\
             copy_on_select = true\n\
             restore_session = false\n\
             \n\
             [theme.custom]\n\
             background = \"#ABCDEF\"\n\
             foreground = '#000000'\n",
        );
        assert_eq!(config.font, "Fira Code 11");
        assert_eq!(config.scrollback_lines, 5000);
        assert_eq!(config.theme, Theme::TokyoNight);
        assert_eq!(config.transparency, 0.25);
        assert_eq!(config.border_radius, 6);
        assert!(!config.ligatures);
        assert_eq!(config.cursor_shape, CursorShape::IBeam);
        assert!(!config.cursor_blink);
        assert!(config.copy_on_select);
        assert!(!config.restore_session);
        assert_eq!(config.custom_palette.background, "#abcdef");
        assert_eq!(config.custom_palette.foreground, "#000000");
    }

    #[test]
    fn ignores_out_of_range_and_malformed_values() {
        let config = AppConfig::parse(
            "[terminal]\n\
             font = \"Bad \\\" font\"\n\
             scrollback_lines = 50\n\
             theme = \"neon\"\n\
             transparency = 0.9\n\
             border_radius = 40\n\
             ligatures = maybe\n\
             cursor_shape = \"triangle\"\n\
             restore_session = yes\n\
             [theme.custom]\n\
             background = \"red\"\n\
             accent = \"#12345\"\n\
             unknown line without equals\n",
        );
        assert_eq!(config, AppConfig::default());
    }

    #[test]
    fn settings_survive_a_save_and_load_round_trip() {
        let mut config = AppConfig {
            font: "Ubuntu Mono 13".to_owned(),
            scrollback_lines: 250_000,
            theme: Theme::Custom,
            transparency: 0.1,
            border_radius: 0,
            ligatures: false,
            cursor_shape: CursorShape::Underline,
            cursor_blink: false,
            copy_on_select: true,
            restore_session: false,
            keep_pane_sizes: true,
            restore_contents: true,
            sensitive_hosts: "prod-*, *.bank".to_owned(),
            editor: "code --goto {file}:{line}:{column}".to_owned(),
            follow_system_style: true,
            light_theme: Theme::Nord,
            dark_theme: Theme::Dracula,
            ..AppConfig::default()
        };
        config.custom_palette.accent = "#123abc".to_owned();
        assert_eq!(AppConfig::parse(&config.to_ini()), config);
    }

    #[test]
    fn reports_each_ignored_line() {
        let (config, warnings) = AppConfig::parse_with_warnings(
            "[terminal]\n\
             theme = \"nord\"\n\
             theme = \"neon\"\n\
             scrollback_lines = 5\n\
             nonsense\n\
             unknown_key = 1\n\
             [profile.demo]\n\
             colour = \"#ffffff\"\n",
        );
        assert_eq!(config.theme, Theme::Nord, "valid lines still apply");
        assert_eq!(warnings.len(), 5, "{warnings:?}");
        assert!(warnings[0].starts_with("line 3: ignored [terminal] theme"));
        assert!(warnings[2].starts_with("line 5: expected key = value"));
        assert!(warnings[4].starts_with("line 8: ignored [profile.demo] colour"));
    }

    #[test]
    fn reads_keybindings_and_profiles() {
        let config = AppConfig::parse(
            "[keybindings]\n\
             new-tab = \"<Control>t\"\n\
             bad name! = \"<Control>x\"\n\
             new-tab = \"<Control><Alt>t\"\n\
             [profile.prod]\n\
             command = \"ssh -o 'ServerAliveInterval=30' prod\"\n\
             directory = \"/srv\"\n\
             color = \"#FF0000\"\n\
             [profile.bad/name]\n\
             command = \"rm -rf /\"\n\
             [profile.notes]\n\
             color = \"red\"\n",
        );
        assert_eq!(
            config.keybindings,
            vec![("new-tab".to_owned(), "<Control><Alt>t".to_owned())]
        );
        assert_eq!(
            config.profiles.len(),
            2,
            "invalid profile names are skipped"
        );
        assert_eq!(config.profiles[0].name, "prod");
        assert_eq!(
            config.profiles[0].command,
            "ssh -o 'ServerAliveInterval=30' prod"
        );
        assert_eq!(config.profiles[0].directory, "/srv");
        assert_eq!(config.profiles[0].color, "#ff0000");
        assert_eq!(config.profiles[1].color, "", "invalid colors are ignored");
    }

    #[test]
    fn keybindings_and_profiles_round_trip() {
        let config = AppConfig {
            keybindings: vec![("split-right".to_owned(), "<Alt>e".to_owned())],
            profiles: vec![Profile {
                name: "logs".to_owned(),
                command: "tail -f \"/var/log/syslog\"".to_owned(),
                directory: String::new(),
                color: "#00ff00".to_owned(),
                sensitive: true,
            }],
            ..AppConfig::default()
        };
        assert_eq!(AppConfig::parse(&config.to_ini()), config);
    }

    #[test]
    fn theme_names_round_trip_and_accept_aliases() {
        for theme in Theme::ALL {
            assert_eq!(Theme::parse(theme.name()), Some(theme));
        }
        assert_eq!(Theme::parse("Catppuccin-Mocha"), Some(Theme::Catppuccin));
        assert_eq!(Theme::parse("TokyoNight"), Some(Theme::TokyoNight));
        assert_eq!(Theme::parse("solarized"), None);
    }

    #[test]
    fn validates_colors_and_fonts() {
        assert!(valid_color("#a1B2c3"));
        assert!(!valid_color("a1b2c3"));
        assert!(!valid_color("#a1b2c"));
        assert!(!valid_color("#gggggg"));
        assert!(valid_font("JetBrains Mono 10"));
        assert!(!valid_font(""));
        assert!(!valid_font("Evil\" font"));
        assert!(!valid_font("Back\\slash"));
        assert!(!valid_font(&"x".repeat(101)));
    }

    #[test]
    fn custom_theme_picks_readable_ansi_colors() {
        assert!(is_light("#fbfbfa"));
        assert!(!is_light("#1e1e2e"));
        assert!(!is_light("not a color"));
        let light = Palette {
            background: "#ffffff".to_owned(),
            ..AppConfig::default().custom_palette
        };
        assert_eq!(
            Theme::Custom.ansi(&light).red,
            Theme::Light.ansi(&light).red
        );
        let dark = AppConfig::default().custom_palette;
        assert_eq!(Theme::Custom.ansi(&dark).red, Theme::Dark.ansi(&dark).red);
    }

    #[test]
    fn custom_palette_is_used_only_for_the_custom_theme() {
        let custom = Palette {
            accent: "#010203".to_owned(),
            ..AppConfig::default().custom_palette
        };
        assert_eq!(Theme::Custom.palette(&custom).accent, "#010203");
        assert_ne!(Theme::Nord.palette(&custom).accent, "#010203");
    }
}
