//! Terminal panes: creation, shell integration files, context menu.

use super::*;

/// Right-click menu; VTE shows it natively and skips it while an app such as
/// vim or htop captures the mouse (Shift+right-click still opens it).
/// Shortcut hints come from the active shortcut table, so `[keybindings]`
/// overrides show up in the menu.
pub(crate) fn terminal_context_menu(overrides: &[(String, String)]) -> gio::Menu {
    let item = |label: &'static str, action: &str| {
        let item = gio::MenuItem::new(Some(tr(label)), Some(&format!("win.{action}")));
        if let Some(accel) = accelerator_for(overrides, action) {
            item.set_attribute_value("accel", Some(&accel.to_variant()));
        }
        item
    };
    let section = |items: &[gio::MenuItem]| {
        let section = gio::Menu::new();
        for entry in items {
            section.append_item(entry);
        }
        section
    };

    let menu = gio::Menu::new();
    menu.append_section(
        None,
        &section(&[
            item("Copy", "copy"),
            item("Copy as HTML", "copy-html"),
            item("Copy Last Output", "copy-last-output"),
            item("Quick Select…", "quick-select"),
            item("Paste", "paste"),
            item("Select All", "select-all"),
        ]),
    );
    menu.append_section(
        None,
        &section(&[
            item("Search…", "search"),
            item("Open Scrollback in Editor", "open-scrollback"),
        ]),
    );
    menu.append_section(
        None,
        &section(&[
            item("Split Right", "split-right"),
            item("Split Down", "split-down"),
            item("Close Pane", "close-pane"),
            item("Zoom Pane", "zoom-pane"),
            item("Equalize Panes", "equalize-panes"),
            item("Swap Panes", "swap-panes"),
            item("Lock or Unlock Pane", "lock-pane"),
            item("Broadcast Input to Tab", "broadcast"),
        ]),
    );
    menu.append_section(
        None,
        &section(&[
            item("Zoom In", "zoom-in"),
            item("Zoom Out", "zoom-out"),
            item("Reset Zoom", "zoom-reset"),
        ]),
    );
    menu.append_section(
        None,
        &section(&[
            item("Command Palette…", "command-palette"),
            item("New Tab", "new-tab"),
            item("Rename Tab…", "rename-tab"),
            item("Move Tab to New Window", "move-tab-to-window"),
            item("Reopen Closed Tab", "reopen-tab"),
        ]),
    );
    menu
}

pub(crate) fn update_copy_action(ui: &UiState) {
    let has_selection = active_terminal(ui).is_some_and(|terminal| terminal.has_selection());
    if let Some(copy) = ui.copy_action.borrow().as_ref() {
        copy.set_enabled(has_selection);
    }
}

pub(crate) fn open_search(ui: &UiState) -> bool {
    let terminal = ui
        .active_terminal
        .borrow()
        .as_ref()
        .and_then(glib::WeakRef::upgrade);
    terminal.is_some_and(|terminal| {
        search::show_search(&terminal);
        true
    })
}

/// The text of the row the cursor is on.
fn cursor_line(terminal: &Terminal) -> String {
    let (_, row) = terminal.cursor_position();
    terminal
        .text_range_format(vte::Format::Text, row, 0, row, terminal.column_count())
        .0
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// What is typed after the prompt on `row`: after TermiX's "❯ ", or after the
/// last "$ ", "# ", "% ", or "> " of other prompts.
pub(crate) fn command_after_prompt(row: &str) -> String {
    // One trailing space kept, so an empty prompt still ends with its marker.
    let row = format!("{} ", row.trim_end());
    let typed = ["❯ ", "$ ", "# ", "% ", "> "]
        .iter()
        .filter_map(|marker| row.rfind(marker).map(|at| &row[at + marker.len()..]))
        .min_by_key(|typed| typed.len())
        .unwrap_or(&row);
    typed.trim().to_owned()
}

/// Local flags of a terminal waiting for a password: echo off, but still
/// reading whole lines (full-screen programs such as vim turn both off).
fn password_mode(local_flags: libc::tcflag_t) -> bool {
    local_flags & libc::ECHO == 0 && local_flags & libc::ICANON != 0
}

/// True while the program in `terminal` reads a password (sudo, ssh, …).
pub(crate) fn waiting_for_password(terminal: &Terminal) -> bool {
    use std::os::fd::AsRawFd;
    let Some(pty) = terminal.pty() else {
        return false;
    };
    let mut settings = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: tcgetattr fills `settings` from an open pty file descriptor,
    // borrowed from `pty` for the duration of the call; on failure it is unused.
    let read = unsafe { libc::tcgetattr(pty.fd().as_raw_fd(), settings.as_mut_ptr()) };
    if read != 0 {
        return false;
    }
    // SAFETY: tcgetattr returned 0, so it initialized `settings`.
    password_mode(unsafe { settings.assume_init() }.c_lflag)
}

/// `exit`, `exit 3`, `logout`: a command that leaves the shell.
pub(crate) fn is_exit_command(line: &str) -> bool {
    let mut words = line.split_whitespace();
    match (words.next(), words.next(), words.next()) {
        (Some("exit" | "logout"), None, None) => true,
        (Some("exit"), Some(code), None) => code.parse::<i32>().is_ok(),
        _ => false,
    }
}

/// Signal handlers find their window with `window_context` when they run,
/// so the terminal keeps working after its tab moves to another window.
pub(crate) fn create_terminal(
    page: &gtk::Widget,
    tab_slot: TabSlot,
    ui: &UiState,
    working_directory: Option<std::path::PathBuf>,
    initial_command: Option<String>,
) -> Terminal {
    let terminal = Terminal::new();
    terminal.update_property(&[gtk::accessible::Property::Label(tr("Terminal"))]);
    terminal.set_hexpand(true);
    terminal.set_vexpand(true);
    {
        let config = ui.config.borrow();
        apply_terminal_preferences(&terminal, &config);
    }
    terminal.set_audible_bell(false);
    terminal.set_mouse_autohide(true);
    terminal.set_allow_hyperlink(true);
    // Sixel images (img2sixel, chafa -f sixel, …) when VTE was built with them.
    terminal.set_enable_sixel(true);
    terminal.set_size(90, 28);
    terminal.set_cell_height_scale(1.2);
    // Inline images (sixel), e.g. image previews and plots in the terminal.
    terminal.set_enable_sixel(true);
    terminal.set_context_menu_model(Some(&terminal_context_menu(
        &ui.config.borrow().keybindings,
    )));
    install_link_handling(&terminal);
    watch_for_alerts(&terminal, page);
    install_drop_target(&terminal);
    apply_presentation(&terminal);

    // Right-click focuses the pane first, so menu actions target the pane under the pointer.
    let right_click = gtk::GestureClick::new();
    right_click.set_button(gdk::BUTTON_SECONDARY);
    right_click.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak_for_click = terminal.downgrade();
    right_click.connect_pressed(move |_, _, _, _| {
        if let Some(terminal) = weak_for_click.upgrade() {
            terminal.grab_focus();
        }
    });
    terminal.add_controller(right_click);

    terminal.connect_selection_changed(move |terminal| {
        let Some(WindowContext { ui, .. }) = window_context(terminal) else {
            return;
        };
        if active_terminal(&ui).is_some_and(|active| active == *terminal) {
            update_copy_action(&ui);
        }
        if ui.config.borrow().copy_on_select && terminal.has_selection() {
            terminal.copy_clipboard_format(vte::Format::Text);
        }
    });

    // Broadcast: what the user types in the focused pane also goes to the
    // tab's other panes. The guard stops forwarded input from being re-sent.
    terminal.connect_commit(|terminal, text, _| {
        thread_local! {
            static FORWARDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        if FORWARDING.get() || !terminal.has_focus() {
            return;
        }
        let Some(page) = tab_page_of(terminal.upcast_ref()) else {
            return;
        };
        if !page.has_css_class("broadcast") {
            return;
        }
        // A password typed in this pane stays in this pane.
        if waiting_for_password(terminal) {
            return;
        }
        let mut panes = Vec::new();
        collect_terminals(&page, &mut panes);
        // Nor does broadcast type into another pane's password prompt.
        panes.retain(|pane| pane == terminal || !waiting_for_password(pane));
        // Nor into a locked pane.
        panes.retain(|pane| pane == terminal || pane.is_input_enabled());
        // Leaving a shell stays in the pane it was typed in: an `exit`
        // broadcast to every pane would close the whole tab at once.
        let line = command_after_prompt(&cursor_line(terminal));
        let leaves_shell = (text.ends_with('\r') && is_exit_command(&line))
            || (text == "\u{4}" && line.is_empty());
        // Ctrl+U erases the `exit` the other panes already received.
        let forwarded: &str = if leaves_shell { "\u{15}" } else { text };
        FORWARDING.set(true);
        for pane in panes.iter().filter(|pane| *pane != terminal) {
            pane.feed_child(forwarded.as_bytes());
        }
        FORWARDING.set(false);
        if leaves_shell && panes.len() > 1 {
            announce(terminal, tr("Exit sent to this pane only"));
        }
    });

    // Activity dot on background tabs; skipped while the shell draws its
    // first prompt, so restored or new tabs do not light up at once.
    let created = std::time::Instant::now();
    let page_for_activity = page.downgrade();
    terminal.connect_contents_changed(move |terminal| {
        if terminal.is_mapped() || created.elapsed() < std::time::Duration::from_secs(2) {
            return;
        }
        if let (Some(page), Some(context)) = (page_for_activity.upgrade(), window_context(terminal))
        {
            mark_tab(&context.ui, &page, false);
        }
    });
    let page_for_bell = page.downgrade();
    // At most one bell notification per pane every 10 seconds.
    let last_bell_notification = std::cell::Cell::new(None::<std::time::Instant>);
    terminal.connect_bell(move |terminal| {
        // Visual bell: the pane's outline flashes briefly.
        if terminal.is_mapped()
            && window_context(terminal)
                .is_some_and(|context| context.ui.config.borrow().visual_bell)
        {
            terminal.add_css_class("bell-flash");
            let terminal = terminal.downgrade();
            glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                if let Some(terminal) = terminal.upgrade() {
                    terminal.remove_css_class("bell-flash");
                }
            });
        }
        let window_active = terminal
            .root()
            .and_downcast::<gtk::Window>()
            .is_some_and(|window| window.is_active());
        if (!terminal.is_mapped() || !window_active)
            && let Some(page) = page_for_bell.upgrade()
            && let Some(context) = window_context(terminal)
        {
            mark_tab(&context.ui, &page, true);
        }
        // TermiX in the background: tell the desktop, since GTK 4 has no
        // urgency hint. Clicking the notification shows the pane.
        let quiet = last_bell_notification
            .get()
            .is_some_and(|sent| sent.elapsed() < std::time::Duration::from_secs(10));
        if !window_active && !quiet {
            last_bell_notification.set(Some(std::time::Instant::now()));
            let title = terminal
                .window_title()
                .map(|title| title.to_string())
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| tr("Terminal").to_owned());
            send_notification(
                tr("Bell"),
                &glib::markup_escape_text(&title),
                Some(terminal),
                false,
            );
        }
    });

    let focus = gtk::EventControllerFocus::new();
    let weak_terminal = terminal.downgrade();
    let page_for_focus = page.downgrade();
    let slot_for_focus = tab_slot.clone();
    focus.connect_enter(move |_| {
        let (Some(terminal), Some(page)) = (weak_terminal.upgrade(), page_for_focus.upgrade())
        else {
            return;
        };
        let Some(WindowContext { ui, notebook, .. }) = window_context(&terminal) else {
            return;
        };
        if page_is_current(&notebook, &page) {
            update_tab_title(&ui, &page, &terminal);
            set_active_terminal(Some(terminal), Some(&slot_for_focus), &ui);
        }
    });
    terminal.add_controller(focus);

    let page_for_directory = page.downgrade();
    terminal.connect_current_directory_uri_changed(move |terminal| {
        // Ranked for "Go to" in the palette.
        if let Some(path) = terminal_directory(terminal) {
            remember_directory(&path);
        }
        let Some(WindowContext {
            ui: ui_for_directory,
            ..
        }) = window_context(terminal)
        else {
            return;
        };
        if let Some(page) = page_for_directory.upgrade()
            && terminal.has_focus()
        {
            update_tab_title(&ui_for_directory, &page, terminal);
        }
        let is_active = ui_for_directory
            .active_terminal
            .borrow()
            .as_ref()
            .and_then(glib::WeakRef::upgrade)
            .is_some_and(|active| active == *terminal);
        if is_active {
            refresh_active_directory(terminal, &ui_for_directory);
        }
    });

    let shell = sandbox::user_shell();
    let shell_name = std::path::Path::new(&shell)
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default();
    let mut shell_args = vec![shell.clone()];
    let mut shell_env = vec![
        "TERM=xterm-256color".to_owned(),
        "COLORTERM=truecolor".to_owned(),
    ];
    shell_env.push(format!(
        "TERMIX_PRESENTATION_FILE={}",
        presentation_file().display()
    ));
    if let Some(path) = register_status_file(&terminal) {
        shell_env.push(format!("TERMIX_STATUS_FILE={}", path.display()));
        if sandbox::in_flatpak() {
            // The shell runs on the host: it writes its pid there, and the
            // host helper publishes the pane's foreground program from the
            // host's /proc (shell/host-foreground.sh).
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                let pid_file = path.with_file_name(name.replacen("status-", "pid-", 1));
                shell_env.push(format!("TERMIX_PID_FILE={}", pid_file.display()));
            }
            sandbox::ensure_foreground_helper();
        }
    }
    match shell_name {
        "bash" => match install_bash_integration() {
            Ok(path) => {
                shell_args.extend(["--rcfile".to_owned(), path.to_string_lossy().into_owned()])
            }
            Err(error) => eprintln!("TermiX: could not enable Bash integration: {error}"),
        },
        "zsh" => match install_zsh_integration() {
            Ok(directory) => {
                let original = std::env::var("ZDOTDIR")
                    .or_else(|_| std::env::var("HOME"))
                    .unwrap_or_default();
                shell_env.push(format!("TERMIX_ORIGINAL_ZDOTDIR={original}"));
                shell_env.push(format!("TERMIX_ZSH_DOTDIR={}", directory.display()));
                shell_env.push(format!("ZDOTDIR={}", directory.display()));
            }
            Err(error) => eprintln!("TermiX: could not enable Zsh integration: {error}"),
        },
        "fish" => match install_fish_integration() {
            Ok(path) => {
                shell_args.extend([
                    "--init-command".to_owned(),
                    "source $TERMIX_FISH_INIT_FILE".to_owned(),
                ]);
                shell_env.push(format!("TERMIX_FISH_INIT_FILE={}", path.display()));
            }
            Err(error) => eprintln!("TermiX: could not enable Fish integration: {error}"),
        },
        _ => {}
    }
    // In Flatpak the shell runs on the host; its directory goes with it.
    let shell_args = sandbox::host_argv(shell_args, working_directory.as_deref(), &mut shell_env);
    let working_directory = working_directory.filter(|_| !sandbox::in_flatpak());
    let argv = shell_args.iter().map(String::as_str).collect::<Vec<_>>();
    let envv = shell_env.iter().map(String::as_str).collect::<Vec<_>>();
    // When the shell exits (exit, Ctrl+D), close its pane, or its tab if it was alone.
    let page_for_exit = page.downgrade();
    let slot_for_exit = tab_slot.clone();
    terminal.connect_child_exited(move |terminal, _status| {
        let terminal = terminal.clone();
        let page = page_for_exit.clone();
        let slot = slot_for_exit.clone();
        // Deferred: VTE emits this during its own processing, and closing tabs disposes terminals.
        glib::idle_add_local_once(move || {
            let Some(page) = page.upgrade() else {
                return;
            };
            let Some(WindowContext { ui, notebook, tabs }) = window_context(&terminal) else {
                return;
            };
            // Skip terminals already removed with their pane or tab.
            let Some(page_number) = notebook.page_num(&page) else {
                return;
            };
            if !terminal.is_ancestor(&page) {
                return;
            }
            notebook.set_current_page(Some(page_number));
            set_active_terminal(Some(terminal.clone()), Some(&slot), &ui);
            if terminal.parent().is_some_and(|parent| parent.is::<Paned>()) {
                close_active_pane(&ui);
            } else {
                // Its shell is gone: close even a pinned tab, without asking.
                close_current_tab_now(&notebook, &tabs, &ui);
            }
        });
    });

    let terminal_for_spawn = terminal.clone();
    let ui_for_spawn = ui.clone();
    terminal.spawn_async(
        PtyFlags::DEFAULT,
        working_directory
            .as_deref()
            .and_then(std::path::Path::to_str),
        &argv,
        &envv,
        glib::SpawnFlags::DEFAULT,
        || {},
        -1,
        None::<&gio::Cancellable>,
        move |result| match result {
            Ok(pid) => {
                startup_phase("first-shell");
                let mut pids = ui_for_spawn.shell_pids.borrow_mut();
                pids.retain(|(weak, _)| weak.upgrade().is_some());
                pids.push((terminal_for_spawn.downgrade(), pid.0));
                // A profile command is typed ahead: the shell runs it once it
                // has read its startup files, and stays open afterwards.
                if let Some(command) = initial_command
                    .as_deref()
                    .filter(|command| !command.is_empty())
                {
                    terminal_for_spawn.feed_child(format!("{command}\n").as_bytes());
                }
            }
            Err(error) => {
                let message = format!("{}: {error}\r\n", tr("Could not start shell"));
                terminal_for_spawn.feed(message.as_bytes());
            }
        },
    );

    terminal
}

pub(crate) fn install_bash_integration() -> std::io::Result<std::path::PathBuf> {
    install_shell_file("bashrc", include_str!("../shell/bashrc"))
}

pub(crate) fn install_zsh_integration() -> std::io::Result<std::path::PathBuf> {
    for (name, script) in [
        (".zshenv", include_str!("../shell/zsh/.zshenv")),
        (".zprofile", include_str!("../shell/zsh/.zprofile")),
        (".zshrc", include_str!("../shell/zsh/.zshrc")),
        (".zlogin", include_str!("../shell/zsh/.zlogin")),
        (".zlogout", include_str!("../shell/zsh/.zlogout")),
    ] {
        install_shell_file(&format!("zsh/{name}"), script)?;
    }
    Ok(glib::user_config_dir()
        .join("termix")
        .join("shell")
        .join("zsh"))
}

pub(crate) fn install_fish_integration() -> std::io::Result<std::path::PathBuf> {
    install_shell_file("fish.fish", include_str!("../shell/fish.fish"))
}

pub(crate) fn install_shell_file(
    relative_path: &str,
    script: &str,
) -> std::io::Result<std::path::PathBuf> {
    use std::{
        fs::{self, OpenOptions},
        io::Write,
        os::unix::fs::OpenOptionsExt,
    };

    let root = glib::user_config_dir().join("termix").join("shell");
    let path = root.join(relative_path);
    let directory = path.parent().expect("shell integration path has a parent");
    fs::create_dir_all(directory)?;
    if fs::read_to_string(&path).is_ok_and(|installed| installed == script) {
        return Ok(path);
    }

    let file_name = path.file_name().expect("shell integration file has a name");
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp",
        file_name.to_string_lossy(),
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    file.write_all(script.as_bytes())?;
    file.sync_all()?;
    fs::rename(temporary, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_command_after_the_prompt() {
        assert_eq!(command_after_prompt("╰─❯ exit   "), "exit");
        assert_eq!(command_after_prompt("user@host:~/src$ logout"), "logout");
        assert_eq!(command_after_prompt("root@box:/# exit 2"), "exit 2");
        assert_eq!(command_after_prompt("╰─❯ echo 'a > b'"), "b'");
        assert_eq!(command_after_prompt("╰─❯ "), "");
    }

    #[test]
    fn password_prompts_are_echo_off_line_mode() {
        let line_mode = libc::ICANON | libc::ISIG;
        assert!(password_mode(line_mode));
        assert!(
            !password_mode(line_mode | libc::ECHO),
            "a shell prompt echoes"
        );
        assert!(!password_mode(libc::ISIG), "vim and less read raw keys");
    }

    /// On Linux the master side of a pty reports the settings the program set
    /// on its side, which is what waiting_for_password relies on.
    #[test]
    fn the_pty_master_sees_echo_turned_off() {
        let (mut master, mut slave) = (0, 0);
        // SAFETY: openpty fills two descriptors that are closed below;
        // tcgetattr/tcsetattr get valid descriptors and initialized structs.
        unsafe {
            assert_eq!(
                libc::openpty(
                    &mut master,
                    &mut slave,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null()
                ),
                0
            );
            let mut settings = std::mem::zeroed::<libc::termios>();
            assert_eq!(libc::tcgetattr(slave, &mut settings), 0);
            settings.c_lflag &= !libc::ECHO;
            settings.c_lflag |= libc::ICANON;
            assert_eq!(libc::tcsetattr(slave, libc::TCSANOW, &settings), 0);
            let mut seen = std::mem::zeroed::<libc::termios>();
            assert_eq!(libc::tcgetattr(master, &mut seen), 0);
            libc::close(slave);
            libc::close(master);
            assert!(password_mode(seen.c_lflag));
        }
    }

    #[test]
    fn recognizes_commands_that_leave_the_shell() {
        assert!(is_exit_command("exit"));
        assert!(is_exit_command("exit 1"));
        assert!(is_exit_command("logout"));
        assert!(!is_exit_command("exit now"));
        assert!(!is_exit_command("exiting"));
        assert!(!is_exit_command("echo exit"));
        assert!(!is_exit_command(""));
    }
}
