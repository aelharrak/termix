//! Window actions (`win.*`), shared by keyboard shortcuts, the command
//! palette, menus, and app.window-action; and the shortcut key controller.

use super::*;

pub(crate) fn install_window_actions(
    app: &Application,
    window: &ApplicationWindow,
    root: &GtkBox,
    header: &HeaderBar,
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
) {
    // Window actions shared by keyboard shortcuts and the terminal context menu.
    let add_action = |name: &str, handler: Box<dyn Fn()>| {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| handler());
        window.add_action(&action);
        action
    };
    {
        let (window_for_action, notebook, ui) = (window.clone(), notebook.clone(), ui.clone());
        add_action(
            "preferences",
            Box::new(move || show_preferences(&window_for_action, &notebook, &ui)),
        );
    }
    {
        // win.theme('nord'): switch theme, apply it everywhere, and save it.
        let (notebook, ui) = (notebook.clone(), ui.clone());
        let action = gio::SimpleAction::new("theme", Some(glib::VariantTy::STRING));
        action.connect_activate(move |_, parameter| {
            let Some(theme) = parameter
                .and_then(|value| value.str())
                .and_then(config::Theme::parse)
            else {
                return;
            };
            let mut updated = ui.config.borrow().clone();
            updated.theme = theme;
            if let Err(error) = updated.save() {
                eprintln!("TermiX: could not save preferences: {error}");
            }
            update_theme(&ui.theme_provider, &updated);
            apply_preferences_to_notebook(&notebook, &updated);
            *ui.config.borrow_mut() = updated;
        });
        window.add_action(&action);
    }
    {
        let (window_for_action, root, ui) = (window.clone(), root.clone(), ui.clone());
        add_action(
            "command-palette",
            Box::new(move || {
                let (window, root) = (window_for_action.clone(), root.clone());
                // Deferred so the key release does not dismiss the popover.
                let config = ui.config.borrow().clone();
                let project = active_working_directory(&ui)
                    .map(|directory| project_commands(&directory))
                    .unwrap_or_default();
                glib::idle_add_local_once(move || {
                    show_command_palette(&window, &root, &config, &project)
                });
            }),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "new-tab",
            Box::new(move || add_terminal_tab(&notebook, &tabs, &ui)),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "close-tab",
            Box::new(move || close_current_tab(&notebook, &tabs, &ui)),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "split-right",
            Box::new(move || split_active_pane(&notebook, &tabs, &ui, Orientation::Horizontal)),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "split-down",
            Box::new(move || split_active_pane(&notebook, &tabs, &ui, Orientation::Vertical)),
        );
    }
    {
        let ui = ui.clone();
        add_action("close-pane", Box::new(move || close_active_pane(&ui)));
    }
    {
        let ui = ui.clone();
        add_action("zoom-pane", Box::new(move || toggle_pane_zoom(&ui)));
    }
    {
        let ui = ui.clone();
        add_action("broadcast", Box::new(move || toggle_broadcast(&ui)));
    }
    {
        let (notebook, ui) = (notebook.clone(), ui.clone());
        add_action(
            "rename-tab",
            Box::new(move || {
                let (notebook, ui) = (notebook.clone(), ui.clone());
                // Deferred so a closing menu or key release does not dismiss it.
                glib::idle_add_local_once(move || rename_current_tab(&notebook, &ui));
            }),
        );
    }
    {
        let ui = ui.clone();
        add_action("copy-last-output", Box::new(move || copy_last_output(&ui)));
    }
    {
        let window = window.clone();
        add_action("about", Box::new(move || show_about(&window)));
    }
    add_action("presentation-mode", Box::new(toggle_presentation));
    {
        let (window, ui) = (window.clone(), ui.clone());
        add_action(
            "shortcuts-help",
            Box::new(move || {
                let (window, ui) = (window.clone(), ui.clone());
                // Deferred so the key release does not reach the new window.
                glib::idle_add_local_once(move || show_shortcuts_help(&window, &ui));
            }),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "reopen-pane",
            Box::new(move || reopen_pane(&notebook, &tabs, &ui)),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "search-all-tabs",
            Box::new(move || {
                let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
                // Deferred so the key release does not dismiss the popover.
                glib::idle_add_local_once(move || show_search_all_tabs(&notebook, &tabs, &ui));
            }),
        );
    }
    {
        let (notebook, ui) = (notebook.clone(), ui.clone());
        add_action(
            "pin-tab",
            Box::new(move || toggle_pin_current_tab(&notebook, &ui)),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "tab-overview",
            Box::new(move || {
                let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
                // Deferred so the key release does not dismiss the popover.
                glib::idle_add_local_once(move || show_tab_overview(&notebook, &tabs, &ui));
            }),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "record-session",
            Box::new(move || start_recording(&notebook, &tabs, &ui)),
        );
    }
    {
        let ui = ui.clone();
        add_action(
            "search-history",
            Box::new(move || {
                let ui = ui.clone();
                // Deferred so the key release does not dismiss the popover.
                glib::idle_add_local_once(move || show_history_search(&ui));
            }),
        );
    }
    {
        let (window, header, ui, notebook) =
            (window.clone(), header.clone(), ui.clone(), notebook.clone());
        add_action(
            "focus-header",
            Box::new(move || toggle_header_focus(&window, &header, &ui, &notebook)),
        );
    }
    {
        let notebook = notebook.clone();
        add_action(
            "equalize-panes",
            Box::new(move || equalize_panes(&notebook)),
        );
    }
    {
        let ui = ui.clone();
        add_action("swap-panes", Box::new(move || swap_active_pane(&ui)));
    }
    {
        let ui = ui.clone();
        add_action("lock-pane", Box::new(move || toggle_pane_lock(&ui)));
    }
    {
        let (notebook, ui) = (notebook.clone(), ui.clone());
        add_action(
            "save-layout",
            Box::new(move || {
                let (notebook, ui) = (notebook.clone(), ui.clone());
                // Deferred so a closing popover or key release does not dismiss it.
                glib::idle_add_local_once(move || save_current_layout(&notebook, &ui));
            }),
        );
    }
    {
        let ui = ui.clone();
        add_action(
            "quick-select",
            Box::new(move || {
                let ui = ui.clone();
                // Deferred so the key release does not dismiss the popover.
                glib::idle_add_local_once(move || show_quick_select(&ui));
            }),
        );
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "open-scrollback",
            Box::new(move || open_scrollback_in_editor(&notebook, &tabs, &ui)),
        );
    }
    {
        let notebook = notebook.clone();
        add_action(
            "move-tab-to-window",
            Box::new(move || {
                let notebook = notebook.clone();
                // Deferred: the menu or key handler that triggered it may still be running.
                glib::idle_add_local_once(move || move_current_tab_to_new_window(&notebook));
            }),
        );
    }
    {
        let ui = ui.clone();
        add_action(
            "copy-html",
            Box::new(move || {
                if let Some(terminal) = active_terminal(&ui)
                    && terminal.has_selection()
                {
                    terminal.copy_clipboard_format(vte::Format::Html);
                }
            }),
        );
    }
    for (name, dx, dy) in [
        ("resize-left", -1, 0),
        ("resize-right", 1, 0),
        ("resize-up", 0, -1),
        ("resize-down", 0, 1),
    ] {
        let ui = ui.clone();
        add_action(name, Box::new(move || move_divider(&ui, dx, dy)));
    }
    for (name, backwards) in [("previous-prompt", true), ("next-prompt", false)] {
        let ui = ui.clone();
        add_action(name, Box::new(move || jump_to_prompt(&ui, backwards)));
    }
    {
        // win.open-profile('NAME'): new tab from a [profile.NAME] section.
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        let action = gio::SimpleAction::new("open-profile", Some(glib::VariantTy::STRING));
        let (notebook_for_layout, tabs_for_layout, ui_for_layout) =
            (notebook.clone(), tabs.clone(), ui.clone());
        // win.run-command('run:CMD' or 'insert:CMD'): a favorite command.
        let ui_for_command = ui.clone();
        let run_command_action =
            gio::SimpleAction::new("run-command", Some(glib::VariantTy::STRING));
        run_command_action.connect_activate(move |_, parameter| {
            if let Some(target) = parameter.and_then(|value| value.str()) {
                run_favorite(&ui_for_command, target);
            }
        });
        window.add_action(&run_command_action);
        // win.open-directory('PATH'): a new tab in a recent directory.
        let (notebook_for_directory, tabs_for_directory, ui_for_directory) =
            (notebook.clone(), tabs.clone(), ui.clone());
        let open_directory_action =
            gio::SimpleAction::new("open-directory", Some(glib::VariantTy::STRING));
        open_directory_action.connect_activate(move |_, parameter| {
            let directory = parameter
                .and_then(|value| value.str())
                .map(std::path::PathBuf::from)
                .filter(|path| path.is_absolute() && path.is_dir());
            if let Some(directory) = directory {
                add_terminal_tab_at(
                    &notebook_for_directory,
                    &tabs_for_directory,
                    &ui_for_directory,
                    Some(directory),
                    None,
                );
            }
        });
        window.add_action(&open_directory_action);
        // win.open-ssh('HOST'): a new tab that connects to a host of ~/.ssh/config.
        let (notebook_for_ssh, tabs_for_ssh, ui_for_ssh) =
            (notebook.clone(), tabs.clone(), ui.clone());
        let open_ssh_action = gio::SimpleAction::new("open-ssh", Some(glib::VariantTy::STRING));
        open_ssh_action.connect_activate(move |_, parameter| {
            // Typed into a shell, so only plain host names get through.
            let host = parameter
                .and_then(|value| value.str())
                .filter(|host| ssh::valid_host(host));
            if let Some(host) = host {
                add_terminal_tab_at(
                    &notebook_for_ssh,
                    &tabs_for_ssh,
                    &ui_for_ssh,
                    None,
                    Some(format!("ssh {host}")),
                );
                let sensitive =
                    ssh::is_sensitive_host(host, &ui_for_ssh.config.borrow().sensitive_hosts);
                if sensitive {
                    mark_current_tab_sensitive(&notebook_for_ssh, &ui_for_ssh);
                }
            }
        });
        window.add_action(&open_ssh_action);
        // win.tab-color('0'…'7' or 'none').
        let (notebook_for_color, ui_for_color) = (notebook.clone(), ui.clone());
        let tab_color_action = gio::SimpleAction::new("tab-color", Some(glib::VariantTy::STRING));
        tab_color_action.connect_activate(move |_, parameter| {
            if let Some(color) = parameter.and_then(|value| value.str()) {
                set_current_tab_color(&notebook_for_color, &ui_for_color, color);
            }
        });
        window.add_action(&tab_color_action);
        // win.open-layout('NAME'): new tab from a saved layout.
        let open_layout_action =
            gio::SimpleAction::new("open-layout", Some(glib::VariantTy::STRING));
        open_layout_action.connect_activate(move |_, parameter| {
            if let Some(name) = parameter.and_then(|value| value.str()) {
                open_layout(&notebook_for_layout, &tabs_for_layout, &ui_for_layout, name);
            }
        });
        window.add_action(&open_layout_action);
        action.connect_activate(move |_, parameter| {
            if let Some(name) = parameter.and_then(|value| value.str()) {
                open_profile(&notebook, &tabs, &ui, name);
            }
        });
        window.add_action(&action);
    }
    {
        // Activating the application builds another window (see run()).
        let application = app.clone();
        add_action("new-window", Box::new(move || application.activate()));
    }
    {
        let (notebook, tabs, ui) = (notebook.clone(), tabs.clone(), ui.clone());
        add_action(
            "reopen-tab",
            Box::new(move || {
                let layout = ui.closed_tabs.borrow_mut().pop();
                if let Some(layout) = layout {
                    restore_tab(&notebook, &tabs, &ui, &layout);
                }
            }),
        );
    }
    {
        let ui = ui.clone();
        // Deferred so a closing menu or button release does not dismiss the panel.
        add_action(
            "search",
            Box::new(move || {
                let ui = ui.clone();
                glib::idle_add_local_once(move || {
                    open_search(&ui);
                });
            }),
        );
    }
    {
        let ui_for_copy = ui.clone();
        let copy = add_action(
            "copy",
            Box::new(move || {
                if let Some(terminal) = active_terminal(&ui_for_copy)
                    && terminal.has_selection()
                {
                    terminal.copy_clipboard_format(vte::Format::Text);
                }
            }),
        );
        copy.set_enabled(false);
        *ui.copy_action.borrow_mut() = Some(copy);
    }
    {
        let ui = ui.clone();
        add_action(
            "paste",
            Box::new(move || {
                if let Some(terminal) = active_terminal(&ui) {
                    paste_safely(&terminal);
                }
            }),
        );
    }
    {
        let ui = ui.clone();
        add_action(
            "select-all",
            Box::new(move || {
                if let Some(terminal) = active_terminal(&ui) {
                    terminal.select_all();
                }
            }),
        );
    }
    for (name, factor) in [
        ("zoom-in", Some(1.1)),
        ("zoom-out", Some(1.0 / 1.1)),
        ("zoom-reset", None),
    ] {
        let ui = ui.clone();
        add_action(
            name,
            Box::new(move || {
                if let Some(terminal) = active_terminal(&ui) {
                    let scale = factor.map_or(1.0, |factor| terminal.font_scale() * factor);
                    terminal.set_font_scale(scale.clamp(0.5, 3.0));
                }
            }),
        );
    }

    let shortcuts = gtk::EventControllerKey::new();
    shortcuts.set_propagation_phase(gtk::PropagationPhase::Capture);
    let notebook_for_shortcuts = notebook.clone();
    let window_for_shortcuts = window.clone();
    let ui_for_shortcuts = ui.clone();
    shortcuts.connect_key_pressed(move |_, key, _, modifiers| {
        let control = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
        let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);
        let alt = modifiers.contains(gdk::ModifierType::ALT_MASK);

        let action = lookup_shortcut(&ui_for_shortcuts.shortcuts.borrow(), key, modifiers);
        if let Some(action) = action {
            // Always consume the key: a disabled Copy must not reach the shell as Ctrl+C.
            // The window is the action group for its own "win." actions.
            gio::prelude::ActionGroupExt::activate_action(&window_for_shortcuts, action, None);
            return glib::Propagation::Stop;
        }

        // Alt+arrows move between panes; with no pane that way the key reaches the program.
        if alt && !control && !shift {
            let direction = match key {
                gdk::Key::Left => Some((-1, 0)),
                gdk::Key::Right => Some((1, 0)),
                gdk::Key::Up => Some((0, -1)),
                gdk::Key::Down => Some((0, 1)),
                _ => None,
            };
            if let Some((dx, dy)) = direction
                && focus_adjacent_pane(&notebook_for_shortcuts, &ui_for_shortcuts, dx, dy)
            {
                return glib::Propagation::Stop;
            }
            return glib::Propagation::Proceed;
        }

        if !control || alt {
            return glib::Propagation::Proceed;
        }

        // Tab navigation keys are fixed; everything else is in the shortcut table.
        match key {
            gdk::Key::Page_Up if !shift => notebook_for_shortcuts.prev_page(),
            gdk::Key::Page_Down if !shift => notebook_for_shortcuts.next_page(),
            gdk::Key::Page_Up | gdk::Key::Page_Down => {
                let step = if key == gdk::Key::Page_Up { -1 } else { 1 };
                move_current_tab(&notebook_for_shortcuts, &ui_for_shortcuts, step);
            }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    window.add_controller(shortcuts);
}
