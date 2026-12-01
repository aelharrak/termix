//! Keyboard shortcut table: defaults plus [keybindings] overrides.

use super::*;

/// Default shortcuts as (action, GTK accelerator). `[keybindings]` in
/// config.ini replaces every default of an action it names.
pub(crate) const DEFAULT_SHORTCUTS: &[(&str, &str)] = &[
    ("new-tab", "<Control><Shift>t"),
    ("close-tab", "<Control><Shift>w"),
    ("reopen-tab", "<Control><Shift>z"),
    ("new-window", "<Control><Shift>n"),
    ("split-right", "<Control><Shift>e"),
    ("split-down", "<Control><Shift>d"),
    ("zoom-pane", "<Control><Shift>Return"),
    ("zoom-pane", "<Control><Shift>KP_Enter"),
    ("broadcast", "<Control><Shift>b"),
    ("search", "<Control><Shift>f"),
    ("copy", "<Control><Shift>c"),
    ("paste", "<Control><Shift>v"),
    ("select-all", "<Control><Shift>a"),
    ("command-palette", "<Control><Shift>p"),
    ("preferences", "<Control>comma"),
    ("zoom-in", "<Control>plus"),
    ("zoom-in", "<Control>equal"),
    ("zoom-in", "<Control>KP_Add"),
    ("zoom-out", "<Control>minus"),
    ("zoom-out", "<Control>underscore"),
    ("zoom-out", "<Control>KP_Subtract"),
    ("zoom-reset", "<Control>0"),
    ("zoom-reset", "<Control>KP_0"),
    ("rename-tab", "<Control><Shift>r"),
    ("move-tab-to-window", "<Control><Shift>m"),
    ("copy-html", "<Control><Shift>h"),
    ("copy-last-output", "<Control><Shift>o"),
    ("quick-select", "<Control><Shift>space"),
    ("search-history", "<Control><Alt>r"),
    ("shortcuts-help", "<Control>question"),
    ("reopen-pane", "<Control><Alt>z"),
    ("search-all-tabs", "<Control><Shift>g"),
    ("presentation-mode", "<Control><Shift>F11"),
    ("tab-overview", "<Control><Shift>backslash"),
    ("focus-header", "<Control>F6"),
    ("equalize-panes", "<Alt><Shift>equal"),
    ("swap-panes", "<Alt><Shift>x"),
    ("open-scrollback", "<Control><Shift>s"),
    ("resize-left", "<Alt><Shift>Left"),
    ("resize-right", "<Alt><Shift>Right"),
    ("resize-up", "<Alt><Shift>Up"),
    ("resize-down", "<Alt><Shift>Down"),
    ("previous-prompt", "<Control><Shift>Up"),
    ("next-prompt", "<Control><Shift>Down"),
];

/// Actions `[keybindings]` may bind, including those without a default key.
pub(crate) const BINDABLE_ACTIONS: &[&str] = &[
    "new-tab",
    "close-tab",
    "reopen-tab",
    "new-window",
    "rename-tab",
    "move-tab-to-window",
    "split-right",
    "split-down",
    "close-pane",
    "zoom-pane",
    "broadcast",
    "search",
    "copy",
    "copy-html",
    "copy-last-output",
    "quick-select",
    "search-history",
    "shortcuts-help",
    "reopen-pane",
    "search-all-tabs",
    "presentation-mode",
    "record-session",
    "pin-tab",
    "tab-overview",
    "focus-header",
    "equalize-panes",
    "swap-panes",
    "lock-pane",
    "save-layout",
    "open-scrollback",
    "paste",
    "select-all",
    "command-palette",
    "preferences",
    "zoom-in",
    "zoom-out",
    "zoom-reset",
    "resize-left",
    "resize-right",
    "resize-up",
    "resize-down",
    "previous-prompt",
    "next-prompt",
];

/// The accelerator shown for `action` in menus and the palette: the
/// `[keybindings]` value when set, otherwise its first default.
pub(crate) fn accelerator_for(overrides: &[(String, String)], action: &str) -> Option<String> {
    overrides
        .iter()
        .find(|(name, _)| name == action)
        .map(|(_, accelerator)| accelerator.clone())
        .or_else(|| {
            DEFAULT_SHORTCUTS
                .iter()
                .find(|(name, _)| *name == action)
                .map(|(_, accelerator)| (*accelerator).to_owned())
        })
}

/// Modifiers that distinguish shortcuts; lock keys and mouse buttons do not.
pub(crate) fn shortcut_modifiers(modifiers: gdk::ModifierType) -> gdk::ModifierType {
    modifiers
        & (gdk::ModifierType::CONTROL_MASK
            | gdk::ModifierType::SHIFT_MASK
            | gdk::ModifierType::ALT_MASK
            | gdk::ModifierType::SUPER_MASK)
}

pub(crate) type ShortcutTable =
    std::collections::HashMap<(gdk::Key, gdk::ModifierType), &'static str>;

/// Defaults plus `[keybindings]` overrides. Unknown actions and accelerators
/// GTK cannot parse are reported and skipped.
pub(crate) fn build_shortcut_table(overrides: &[(String, String)]) -> ShortcutTable {
    let action_name = |name: &str| -> Option<&'static str> {
        BINDABLE_ACTIONS
            .iter()
            .copied()
            .find(|action| *action == name)
    };
    let mut table = ShortcutTable::new();
    let insert = |table: &mut ShortcutTable, action: &'static str, accelerator: &str| {
        match gtk::accelerator_parse(accelerator) {
            Some((key, modifiers)) if key != gdk::Key::VoidSymbol => {
                table.insert((key.to_lower(), shortcut_modifiers(modifiers)), action);
            }
            _ => eprintln!("TermiX: ignoring shortcut {accelerator:?} for {action}"),
        }
    };
    for (action, accelerator) in DEFAULT_SHORTCUTS {
        if !overrides.iter().any(|(name, _)| name == action) {
            insert(&mut table, action, accelerator);
        }
    }
    for (name, accelerator) in overrides {
        match action_name(name) {
            Some(action) => insert(&mut table, action, accelerator),
            None => eprintln!("TermiX: ignoring shortcut for unknown action {name:?}"),
        }
    }
    table
}

/// With Shift held GTK reports the shifted keyval (D, not d; plus, not equal):
/// letters compare in lowercase, and symbols also try without Shift.
pub(crate) fn lookup_shortcut(
    table: &ShortcutTable,
    key: gdk::Key,
    modifiers: gdk::ModifierType,
) -> Option<&'static str> {
    let modifiers = shortcut_modifiers(modifiers);
    let lower = key.to_lower();
    table.get(&(lower, modifiers)).copied().or_else(|| {
        let is_letter = key.to_upper() != key.to_lower();
        (!is_letter && modifiers.contains(gdk::ModifierType::SHIFT_MASK))
            .then(|| table.get(&(lower, modifiers - gdk::ModifierType::SHIFT_MASK)))
            .flatten()
            .copied()
    })
}
