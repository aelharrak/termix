use gtk::{
    Application, ApplicationWindow, Box as GtkBox, Button, HeaderBar, Label, Notebook, Orientation,
    Paned, gdk, gio, glib, prelude::*,
};
use std::ffi::c_void;
use vte::{PtyFlags, Terminal, prelude::*};

mod ssh;

mod activity;
mod cli;
mod config;
mod git;
mod icons;
mod links;
mod logging;
mod palette;
mod panes;
mod preferences;
mod process;
mod search;
mod session;
mod shortcuts;
mod tabs;
mod terminal;
mod theme;
use activity::*;
use links::*;
use logging::*;
use palette::*;
use panes::*;
use preferences::*;
use shortcuts::*;
use tabs::*;
use terminal::*;
mod alerts;
mod close;
mod commands;
mod tabextras;
use tabextras::*;
mod recording;
use alerts::*;
use recording::*;
mod history;
use history::*;
mod actions;
mod diagnostics;
mod directories;
mod editors;
#[cfg(test)]
mod fuzz;
mod layouts;
mod marks;
mod prefwidgets;
use prefwidgets::*;
mod settingsfile;
use settingsfile::*;
mod shortcutshelp;
use directories::*;
use shortcutshelp::*;
mod searchall;
use searchall::*;
mod presentation;
use presentation::*;
mod welcome;
use actions::*;
use commands::*;
use diagnostics::*;
use welcome::*;
mod sandbox;
use editors::*;
mod themeio;
use layouts::*;
use themeio::*;
mod quickselect;
use close::*;
use marks::*;
use quickselect::*;
mod reload;
use reload::*;
mod windows;
use windows::*;
mod i18n;
use i18n::*;
mod paste;
use paste::*;
use theme::*;

type TabSlot = std::rc::Rc<std::cell::RefCell<Option<glib::WeakRef<Terminal>>>>;
type TabRegistry = std::rc::Rc<std::cell::RefCell<Vec<(gtk::Widget, TabSlot)>>>;
type ShellPids = std::rc::Rc<std::cell::RefCell<Vec<(glib::WeakRef<Terminal>, i32)>>>;
type RunningJobs =
    std::rc::Rc<std::cell::RefCell<std::collections::HashMap<i32, (String, std::time::Instant)>>>;

/// With TERMIX_STARTUP_METRICS, prints `TERMIX_PHASE_MS name=…` the first
/// time each startup phase is reached, so slow phases can be found.
fn startup_phase(name: &'static str) {
    thread_local! {
        static SEEN: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    let Some(started) = STARTUP_METRICS_STARTED.get() else {
        return;
    };
    if SEEN.with_borrow_mut(|seen| {
        let first = !seen.contains(&name);
        seen.push(name);
        first
    }) {
        eprintln!(
            "TERMIX_PHASE_MS {name}={:.3}",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
}

static STARTUP_METRICS_STARTED: std::sync::OnceLock<std::time::Instant> =
    std::sync::OnceLock::new();

#[derive(Clone)]
struct UiState {
    status_directory: Label,
    status_git: Label,
    /// Header tab strip; each entry pairs a notebook page with its header tab.
    tab_strip: GtkBox,
    header_tabs: std::rc::Rc<std::cell::RefCell<Vec<(gtk::Widget, HeaderTab)>>>,
    /// Shell process of each terminal, to find its foreground program.
    shell_pids: ShellPids,
    close_pane: Button,
    active_directory: std::rc::Rc<std::cell::RefCell<Option<std::path::PathBuf>>>,
    generation: std::rc::Rc<std::cell::Cell<u64>>,
    active_terminal: std::rc::Rc<std::cell::RefCell<Option<glib::WeakRef<Terminal>>>>,
    active_tab: std::rc::Rc<std::cell::RefCell<Option<TabSlot>>>,
    /// Enabled only while the active terminal has a selection.
    copy_action: std::rc::Rc<std::cell::RefCell<Option<gio::SimpleAction>>>,
    /// Layouts of recently closed tabs, newest last (Ctrl+Shift+Z).
    closed_tabs: std::rc::Rc<std::cell::RefCell<Vec<session::Node>>>,
    /// Foreground program and start time per shell pid, for finish notifications.
    running_jobs: RunningJobs,
    config: std::rc::Rc<std::cell::RefCell<config::AppConfig>>,
    theme_provider: gtk::CssProvider,
    /// GNOME's org.gnome.desktop.interface, when installed (light/dark style).
    system_style: Option<gio::Settings>,
    /// Shortcut table; rebuilt when config.ini changes.
    shortcuts: std::rc::Rc<std::cell::RefCell<ShortcutTable>>,
    /// Banner listing ignored config.ini lines, and its message label.
    config_banner: (GtkBox, Label),
    /// Keeps the config.ini file monitor alive for the window's lifetime.
    config_monitor: std::rc::Rc<std::cell::RefCell<Option<gio::FileMonitor>>>,
}

pub fn run() {
    if std::env::var_os("TERMIX_STARTUP_METRICS").is_some() {
        let _ = STARTUP_METRICS_STARTED.set(std::time::Instant::now());
    }
    install_crash_handler();
    install_log_filter();
    init_translations();
    startup_phase("translations");
    // Tests and benchmarks set TERMIX_APPLICATION_ID so their instance never
    // receives (or forwards to) the user's own TermiX windows.
    let application_id = std::env::var("TERMIX_APPLICATION_ID")
        .ok()
        .filter(|id| gio::Application::id_is_valid(id))
        .unwrap_or_else(|| "dev.termix.terminal".to_owned());
    let app = Application::builder()
        .application_id(application_id)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    cli::install_options(&app);
    // Every launch (first or forwarded to the running instance) opens a window.
    app.connect_command_line(|app, command_line| {
        handle_request(app, cli::request_from(command_line));
        glib::ExitCode::SUCCESS
    });
    install_dbus_actions(&app);
    // New Window and desktop activation.
    app.connect_activate(|app| build_window(app, cli::LaunchRequest::default(), None));
    app.run();
}

/// Opens a window with the tab `adopt` moved from another window, or else
/// what `request` asks for (or the saved session, or one tab).
fn build_window(app: &Application, request: cli::LaunchRequest, adopt: Option<MovedTab>) {
    startup_phase("gtk-ready");
    // TERMIX_TEXT_DIRECTION=rtl lays the interface out right to left, as for
    // Arabic or Hebrew, to check the layout without such a translation.
    if std::env::var("TERMIX_TEXT_DIRECTION").is_ok_and(|direction| direction == "rtl") {
        gtk::Widget::set_default_direction(gtk::TextDirection::Rtl);
    }
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };

    // No config.ini yet: this is the first launch (loading writes the defaults).
    let first_launch = !config::AppConfig::path().exists();
    let (loaded_config, config_warnings) = config::AppConfig::load_with_warnings();
    let config = Rc::new(RefCell::new(loaded_config));
    let system_style = system_style_settings();
    if let Some(settings) = system_style.as_ref() {
        apply_system_style(&mut config.borrow_mut(), settings);
    }
    let theme_provider = install_theme(&config.borrow());
    icons::install();

    let window = ApplicationWindow::builder()
        .application(app)
        .title("TermiX")
        .default_width(1000)
        .default_height(680)
        .build();
    if let Some(started) = STARTUP_METRICS_STARTED.get().copied() {
        let reported = Rc::new(Cell::new(false));
        window.connect_map(move |_| {
            if !reported.replace(true) {
                eprintln!(
                    "TERMIX_WINDOW_MAP_MS={:.3}",
                    started.elapsed().as_secs_f64() * 1000.0
                );
            }
        });
    }
    // TERMIX_SCREENSHOT=file.png: renders the window to a PNG once the shell
    // has drawn its prompt (after TERMIX_SCREENSHOT_DELAY seconds, default 3),
    // then quits without asking (README screenshots, visual tests).
    if let Some(path) = std::env::var_os("TERMIX_SCREENSHOT") {
        let path = std::path::PathBuf::from(path);
        let delay = std::env::var("TERMIX_SCREENSHOT_DELAY")
            .ok()
            .and_then(|seconds| seconds.parse::<u64>().ok())
            .unwrap_or(3)
            .min(60);
        window.connect_map(move |window| {
            let (window, path) = (window.clone(), path.clone());
            glib::timeout_add_local_once(Duration::from_secs(delay), move || {
                // Until GTK has drawn a frame there is nothing to render; retry.
                let attempts = Cell::new(0);
                glib::timeout_add_local(Duration::from_millis(500), move || {
                    attempts.set(attempts.get() + 1);
                    window.queue_draw();
                    if !save_screenshot(&window, &path) {
                        if attempts.get() < 20 {
                            return glib::ControlFlow::Continue;
                        }
                        // Broadway draws nothing until a browser shows it.
                        eprintln!("TermiX: no frame to render; with Broadway, open its page");
                    }
                    window.destroy();
                    glib::ControlFlow::Break
                });
            });
        });
    }
    window.add_css_class("termix-window");

    let header = HeaderBar::new();
    header.add_css_class("termix-header");

    // Tabs live in the header bar, as in the mockup; the notebook only holds pages.
    let tab_strip = GtkBox::new(Orientation::Horizontal, 4);
    tab_strip.add_css_class("termix-tabs");
    let tab_scroller = gtk::ScrolledWindow::new();
    tab_scroller.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
    tab_scroller.set_propagate_natural_width(true);
    tab_scroller.set_child(Some(&tab_strip));
    let tab_area = GtkBox::new(Orientation::Horizontal, 4);
    tab_area.append(&tab_scroller);
    header.set_title_widget(Some(&GtkBox::new(Orientation::Horizontal, 0)));

    let title = GtkBox::new(Orientation::Horizontal, 8);
    title.add_css_class("termix-title");
    let logo = Label::new(Some("›_"));
    logo.set_valign(gtk::Align::Center);
    logo.add_css_class("termix-logo");
    title.append(&logo);
    title.append(&Label::new(Some("TermiX")));
    header.pack_start(&title);
    header.pack_start(&tab_area);

    let header_button = |icon: &str, tooltip: &'static str| {
        let tooltip = tr(tooltip);
        let button = Button::from_icon_name(icon);
        button.set_tooltip_text(Some(tooltip));
        button.update_property(&[gtk::accessible::Property::Label(tooltip)]);
        button.add_css_class("flat");
        button.add_css_class("termix-icon-button");
        button
    };

    let separator = gtk::Separator::new(Orientation::Vertical);
    separator.add_css_class("termix-header-separator");
    header.pack_end(&separator);

    let preferences = header_button("termix-settings-symbolic", "Preferences");
    header.pack_end(&preferences);

    // pack_end places right to left; the mockup order is search, rows, columns, settings.
    let split_horizontal = header_button(
        "termix-split-columns-symbolic",
        "Split side by side (Ctrl+Shift+E)",
    );
    header.pack_end(&split_horizontal);

    let split_vertical = header_button(
        "termix-split-rows-symbolic",
        "Split top and bottom (Ctrl+Shift+D)",
    );
    header.pack_end(&split_vertical);

    let search_button = header_button("termix-search-symbolic", "Search (Ctrl+Shift+F)");
    header.pack_end(&search_button);

    let close_pane = header_button("termix-remove-symbolic", "Close the focused pane");
    close_pane.set_visible(false);
    header.pack_end(&close_pane);

    let notebook = Notebook::new();
    notebook.set_show_tabs(false);
    notebook.set_show_border(false);
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let new_tab = header_button("termix-add-symbolic", "New tab (Ctrl+Shift+T)");
    tab_area.append(&new_tab);

    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("termix-root");
    // Banner for ignored config.ini lines; hidden until there are some.
    let config_banner = GtkBox::new(Orientation::Horizontal, 8);
    config_banner.add_css_class("termix-banner");
    config_banner.set_visible(false);
    let config_banner_message = Label::new(None);
    config_banner_message.set_xalign(0.0);
    config_banner_message.set_hexpand(true);
    config_banner_message.set_wrap(true);
    config_banner.append(&config_banner_message);
    let config_banner_close = Button::from_icon_name("termix-close-symbolic");
    config_banner_close.add_css_class("flat");
    config_banner_close.set_tooltip_text(Some(tr("Dismiss")));
    config_banner_close.update_property(&[gtk::accessible::Property::Label(tr("Dismiss"))]);
    let banner_for_close = config_banner.clone();
    config_banner_close.connect_clicked(move |_| banner_for_close.set_visible(false));
    config_banner.append(&config_banner_close);
    root.append(&config_banner);
    root.append(&notebook);

    let status = GtkBox::new(Orientation::Horizontal, 6);
    status.add_css_class("termix-status");
    status.append(&gtk::Image::from_icon_name("termix-folder-symbolic"));
    let status_directory = Label::new(None);
    status_directory.set_xalign(0.0);
    status_directory.set_hexpand(true);
    status_directory.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    status.append(&status_directory);
    let status_git = Label::new(None);
    status_git.set_xalign(1.0);
    status.append(&status_git);
    let status_info = Label::new(None);
    status_info.add_css_class("termix-status-muted");
    status.append(&status_info);
    root.append(&status);

    window.set_titlebar(Some(&header));
    window.set_child(Some(&root));

    let ui = UiState {
        config,
        status_directory,
        status_git: status_git.clone(),
        tab_strip,
        header_tabs: Rc::new(RefCell::new(Vec::new())),
        shell_pids: Rc::new(RefCell::new(Vec::new())),
        close_pane: close_pane.clone(),
        active_directory: Rc::new(RefCell::new(std::env::current_dir().ok())),
        generation: Rc::new(Cell::new(0_u64)),
        active_terminal: Rc::new(RefCell::new(None)),
        active_tab: Rc::new(RefCell::new(None)),
        copy_action: Rc::new(RefCell::new(None)),
        closed_tabs: Rc::new(RefCell::new(Vec::new())),
        running_jobs: Rc::new(RefCell::new(std::collections::HashMap::new())),
        theme_provider,
        system_style,
        shortcuts: Rc::new(RefCell::new(ShortcutTable::new())),
        config_banner: (config_banner, config_banner_message),
        config_monitor: Rc::new(RefCell::new(None)),
    };
    *ui.shortcuts.borrow_mut() = build_shortcut_table(&ui.config.borrow().keybindings);
    show_config_warnings(&ui, &config_warnings);
    if let Some(report) = take_crash_notice() {
        let (banner, message) = &ui.config_banner;
        message.set_text(
            &tr("TermiX closed unexpectedly last time. The report is in {}; please attach it to a bug report.")
                .replacen("{}", &report.display().to_string(), 1),
        );
        banner.set_visible(true);
    }
    if std::env::var_os("TERMIX_CHECK_LAYOUT").is_some() {
        check_layout_and_exit(&window);
    }
    if std::env::var_os("TERMIX_CHECK_A11Y").is_some() {
        check_accessibility_and_exit(&window);
    }
    // TERMIX_TEST_CRASH: panics a second after start, to test crash reports.
    if std::env::var_os("TERMIX_TEST_CRASH").is_some() {
        glib::timeout_add_local_once(Duration::from_secs(1), || panic!("test crash requested"));
    }
    let tabs: TabRegistry = Rc::new(RefCell::new(Vec::new()));
    register_window(
        &window,
        WindowContext {
            ui: ui.clone(),
            notebook: notebook.clone(),
            tabs: tabs.clone(),
        },
    );
    watch_config_file(&ui, &notebook);

    // Follow the desktop's light/dark switch and high contrast live when enabled.
    if let Some(settings) = ui.system_style.as_ref() {
        let restyle: std::rc::Rc<dyn Fn()> = std::rc::Rc::new({
            let (notebook, ui, settings) = (notebook.clone(), ui.clone(), settings.clone());
            move || {
                let mut updated = ui.config.borrow().clone();
                if !updated.follow_system_style {
                    return;
                }
                apply_system_style(&mut updated, &settings);
                update_theme(&ui.theme_provider, &updated);
                apply_preferences_to_notebook(&notebook, &updated);
                *ui.config.borrow_mut() = updated;
            }
        });
        {
            let restyle = restyle.clone();
            settings.connect_changed(Some("color-scheme"), move |_, _| restyle());
        }
        ACCESSIBILITY_SETTINGS.with(|accessibility| {
            if let Some(accessibility) = accessibility {
                accessibility.connect_changed(Some("high-contrast"), move |_, _| restyle());
            }
        });
    }

    preferences.set_action_name(Some("win.preferences"));

    let notebook_for_add = notebook.clone();
    let tabs_for_add = tabs.clone();
    let ui_for_add = ui.clone();
    new_tab.connect_clicked(move |_| {
        add_terminal_tab(&notebook_for_add, &tabs_for_add, &ui_for_add);
    });

    let notebook_for_split = notebook.clone();
    let tabs_for_split = tabs.clone();
    let ui_for_split = ui.clone();
    split_horizontal.connect_clicked(move |_| {
        split_active_pane(
            &notebook_for_split,
            &tabs_for_split,
            &ui_for_split,
            Orientation::Horizontal,
        );
    });

    let notebook_for_split = notebook.clone();
    let tabs_for_split = tabs.clone();
    let ui_for_split = ui.clone();
    split_vertical.connect_clicked(move |_| {
        split_active_pane(
            &notebook_for_split,
            &tabs_for_split,
            &ui_for_split,
            Orientation::Vertical,
        );
    });

    let ui_for_close_pane = ui.clone();
    close_pane.connect_clicked(move |_| {
        close_active_pane(&ui_for_close_pane);
    });

    let ui_for_search = ui.clone();
    search_button.connect_clicked(move |_| {
        // Open after the click finishes, or the auto-hiding panel closes on the release.
        let ui = ui_for_search.clone();
        glib::idle_add_local_once(move || {
            open_search(&ui);
        });
    });

    install_window_actions(app, &window, &root, &header, &notebook, &tabs, &ui);

    let tabs_for_switch = tabs.clone();
    let ui_for_switch = ui.clone();
    notebook.connect_switch_page(move |_, page, _| {
        let page = page.clone().upcast::<gtk::Widget>();
        for (tab_page, tab) in ui_for_switch.header_tabs.borrow().iter() {
            if tab_page == &page {
                tab.root.add_css_class("active");
                // Seen now: clear the activity/bell dot.
                tab.indicator.set_visible(false);
                tab.indicator.remove_css_class("bell");
            } else {
                tab.root.remove_css_class("active");
            }
        }
        if let Some((_, slot)) = tabs_for_switch
            .borrow()
            .iter()
            .find(|(registered_page, _)| registered_page == &page)
        {
            let slot = slot.clone();
            *ui_for_switch.active_tab.borrow_mut() = Some(slot.clone());
            let terminal = slot.borrow().as_ref().and_then(glib::WeakRef::upgrade);
            set_active_terminal(terminal, Some(&slot), &ui_for_switch);
        }
    });

    let status_for_results = status_git.clone();
    let config_for_results = ui.config.clone();
    let active_directory_for_results = ui.active_directory.clone();
    let generation_for_results = ui.generation.clone();
    let active_terminal_for_info = ui.active_terminal.clone();
    let shell_name = std::env::var("SHELL")
        .ok()
        .and_then(|shell| {
            std::path::Path::new(&shell)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "sh".to_owned());
    // Tab titles follow programs starting and exiting; /proc reads are cheap.
    let tabs_for_titles = tabs.clone();
    let ui_for_titles = ui.clone();
    let window_for_jobs = window.downgrade();
    glib::timeout_add_local(Duration::from_secs(1), move || {
        for (page, slot) in tabs_for_titles.borrow().iter() {
            if let Some(terminal) = slot.borrow().as_ref().and_then(glib::WeakRef::upgrade) {
                update_tab_title(&ui_for_titles, page, &terminal);
            }
        }
        if let Some(window) = window_for_jobs.upgrade() {
            track_finished_commands(&ui_for_titles, &window);
        }
        glib::ControlFlow::Continue
    });

    let (sender, receiver) = mpsc::channel::<(u64, std::path::PathBuf, Option<git::GitStatus>)>();
    let ui_for_info = ui.clone();
    glib::timeout_add_local(Duration::from_millis(150), move || {
        let items = ui_for_info.config.borrow().status_bar.clone();
        // Presentation mode hides where you are and what you work on.
        let show = |item: &str| {
            items.split_whitespace().any(|shown| shown == item)
                && !(is_presenting() && matches!(item, "directory" | "git"))
        };
        for (label, item) in [
            (&ui_for_info.status_directory, "directory"),
            (&ui_for_info.status_git, "git"),
        ] {
            if label.is_visible() != show(item) {
                label.set_visible(show(item));
                // The folder icon goes with the directory.
                if item == "directory"
                    && let Some(icon) = label.prev_sibling()
                {
                    icon.set_visible(show(item));
                }
            }
        }
        let info = active_terminal_for_info
            .borrow()
            .as_ref()
            .and_then(glib::WeakRef::upgrade)
            .map(|terminal| {
                // Modes that change what the keyboard or screen does stay visible.
                let page = tab_page_of(terminal.upcast_ref());
                let mut modes = String::new();
                if page
                    .as_ref()
                    .is_some_and(|page| page.has_css_class("broadcast"))
                {
                    modes.push_str(tr("BROADCAST · "));
                }
                if page.as_ref().is_some_and(page_is_zoomed) {
                    modes.push_str(tr("ZOOMED · "));
                }
                let mut parts = Vec::new();
                if show("command")
                    && let Some(result) = last_command(&terminal)
                {
                    if result.status != 0 {
                        parts.push(format!("✗ {}", result.status));
                    }
                    if result.duration_ms >= 2000 {
                        parts.push(format_duration(Duration::from_millis(result.duration_ms)));
                    }
                }
                if show("encoding") {
                    parts.push("UTF-8".to_owned());
                }
                if show("shell") {
                    parts.push(shell_name.clone());
                }
                if show("size") {
                    parts.push(format!(
                        "{}×{}",
                        terminal.column_count(),
                        terminal.row_count()
                    ));
                }
                format!("{modes}{}", parts.join(" · "))
            })
            .unwrap_or_default();
        if status_info.text() != info {
            status_info.set_text(&info);
        }
        while let Ok((result_generation, directory, git_status)) = receiver.try_recv() {
            if result_generation == generation_for_results.get()
                && active_directory_for_results
                    .borrow()
                    .as_ref()
                    .is_some_and(|path| path == &directory)
            {
                if let Some(git_status) = git_status {
                    let config = config_for_results.borrow();
                    let ansi = config.theme.ansi(&config.custom_palette);
                    status_for_results.set_markup(&git_status.display_markup(&ansi));
                } else {
                    status_for_results.set_text("not a Git repository");
                }
            }
        }
        glib::ControlFlow::Continue
    });

    let directory_for_query = ui.active_directory.clone();
    let generation_for_query = ui.generation.clone();
    let query_running = Arc::new(AtomicBool::new(false));
    let query_running_for_query = query_running.clone();
    let window_for_query = window.downgrade();
    glib::timeout_add_local(Duration::from_secs(2), move || {
        // Nobody reads the status bar of an inactive window: skip git until
        // the window is focused again (the next tick then refreshes it).
        if !window_for_query
            .upgrade()
            .is_some_and(|window| window.is_active())
        {
            return glib::ControlFlow::Continue;
        }
        let Some(directory) = directory_for_query.borrow().clone() else {
            return glib::ControlFlow::Continue;
        };
        if query_running_for_query.swap(true, Ordering::Relaxed) {
            return glib::ControlFlow::Continue;
        }
        let result_generation = generation_for_query.get();
        let sender = sender.clone();
        let query_running = query_running_for_query.clone();
        thread::spawn(move || {
            let git_status = git::status_for_directory(&directory);
            let _ = sender.send((result_generation, directory, git_status));
            query_running.store(false, Ordering::Relaxed);
        });
        glib::ControlFlow::Continue
    });

    confirm_window_close(&window, &ui, &notebook);

    // Save the layout when the last window closes; an empty notebook clears
    // it. With several windows open, closing one leaves the session alone.
    let notebook_for_session = notebook.clone();
    let ui_for_session = ui.clone();
    window.connect_close_request(move |window| {
        let some_other_window = window
            .application()
            .map(|application| {
                application
                    .windows()
                    .iter()
                    .any(|w| w.as_ptr() as *mut c_void != window.as_ptr() as *mut c_void)
            })
            .unwrap_or(false);
        if some_other_window {
            return glib::Propagation::Proceed;
        }
        let result = if ui_for_session.config.borrow().restore_session {
            session::save(&capture_session(&notebook_for_session, &ui_for_session))
        } else {
            session::remove()
        };
        if let Err(error) = result {
            eprintln!("TermiX: could not save the session: {error}");
        }
        glib::Propagation::Proceed
    });

    // Save the layout periodically (every 30 s) while this is the only
    // window, so a crash loses at most half a minute. Closing the last
    // window still decides the final state.
    let _ = save_session_now(&notebook, &ui);

    // Only the first window of the process restores the session; later
    // windows (New Window, launching TermiX again) start with one tab.
    static SESSION_RESTORE_DONE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);
    let first_window = !SESSION_RESTORE_DONE.swap(true, Ordering::Relaxed);
    if let Some(moved) = adopt {
        adopt_tab(&notebook, &tabs, &ui, moved);
    } else if !request.is_empty() {
        open_request(&notebook, &tabs, &ui, &request);
    } else {
        let restored = first_window
            && ui.config.borrow().restore_session
            && session::load().is_some_and(|saved| restore_session(&notebook, &tabs, &ui, &saved));
        if !restored {
            add_terminal_tab(&notebook, &tabs, &ui);
        }
    }
    startup_phase("window-built");
    window.present();
    // TERMIX_SCREENSHOT runs skip it, so screenshots show the terminal.
    if first_launch && std::env::var_os("TERMIX_SCREENSHOT").is_none() {
        show_welcome(&window, &notebook, &ui);
    }
}

/// A launch from the command line or D-Bus: --toggle, --tab, or a new window.
fn handle_request(app: &Application, request: cli::LaunchRequest) {
    let window = app.active_window();
    if request.toggle {
        // --toggle (bound to a global shortcut): show or hide TermiX.
        match window {
            Some(window) if window.is_active() => window.minimize(),
            Some(window) => window.present(),
            None => build_window(app, cli::LaunchRequest::default(), None),
        }
    } else if let Some(context) = window
        .as_ref()
        .filter(|_| request.new_tab)
        .and_then(window_context)
    {
        // --tab: a new tab in the most recently used window.
        if request.is_empty() {
            add_terminal_tab(&context.notebook, &context.tabs, &context.ui);
        } else {
            open_request(&context.notebook, &context.tabs, &context.ui, &request);
        }
        if let Some(window) = window {
            window.present();
        }
    } else {
        build_window(app, request, None);
    }
}

/// Application actions, which GApplication also exports on the session bus
/// (org.gtk.Actions at /dev/termix/terminal), for scripts. See docs/dbus.md.
/// They open tabs only: nothing is typed into an existing shell.
fn install_dbus_actions(app: &Application) {
    let action = |name: &str, request: fn(String) -> Option<cli::LaunchRequest>| {
        let action = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
        let application = app.downgrade();
        action.connect_activate(move |_, parameter| {
            let (Some(application), Some(value)) = (
                application.upgrade(),
                parameter.and_then(|value| value.str()).map(str::to_owned),
            ) else {
                return;
            };
            match request(value) {
                Some(request) => handle_request(&application, request),
                None => eprintln!("TermiX: ignored an invalid D-Bus request"),
            }
        });
        app.add_action(&action);
    };
    // app.new-tab('DIRECTORY'): a tab in the last used window ('' = home).
    action("new-tab", |directory| {
        let directory = (!directory.is_empty()).then(|| std::path::PathBuf::from(&directory));
        if directory
            .as_ref()
            .is_some_and(|path| !path.is_absolute() || !path.is_dir())
        {
            return None;
        }
        Some(cli::LaunchRequest {
            directory,
            new_tab: true,
            ..cli::LaunchRequest::default()
        })
    });
    // app.run('COMMAND'): a new tab running a one-line command.
    action("run", |command| {
        cli::valid_command(&command).then(|| cli::LaunchRequest {
            command: Some(command),
            new_tab: true,
            ..cli::LaunchRequest::default()
        })
    });
    // app.window-action('NAME'): a window action (split-right, new-tab, …) in
    // the last used window. Not those that move text in or out of a shell.
    let window_action = gio::SimpleAction::new("window-action", Some(glib::VariantTy::STRING));
    let application = app.downgrade();
    window_action.connect_activate(move |_, parameter| {
        let (Some(application), Some(name)) = (
            application.upgrade(),
            parameter.and_then(|value| value.str()),
        ) else {
            return;
        };
        const REFUSED: [&str; 4] = ["paste", "copy", "copy-html", "broadcast"];
        if !BINDABLE_ACTIONS.contains(&name) || REFUSED.contains(&name) {
            eprintln!("TermiX: ignored an invalid D-Bus request");
            return;
        }
        if let Some(window) = application.active_window() {
            let _ = window.activate_action(&format!("win.{name}"), None);
        }
    });
    app.add_action(&window_action);
    // app.open-layout('NAME'): a saved layout as a new tab.
    action("open-layout", |name| {
        valid_layout_name(&name).then(|| cli::LaunchRequest {
            layout: Some(name),
            new_tab: true,
            ..cli::LaunchRequest::default()
        })
    });
}

/// Opens what an explicit launch asks for (-p, --layout, -e, -w) as a tab.
fn open_request(
    notebook: &Notebook,
    tabs: &TabRegistry,
    ui: &UiState,
    request: &cli::LaunchRequest,
) {
    if let Some(name) = request.layout.as_deref() {
        if layout_names().iter().any(|known| known == name) {
            open_layout(notebook, tabs, ui, name);
            return;
        }
        eprintln!("TermiX: unknown layout {name:?}");
    }
    if let Some(name) = request.profile.as_deref() {
        let known = ui
            .config
            .borrow()
            .profiles
            .iter()
            .any(|profile| profile.name == name);
        if known {
            open_profile(notebook, tabs, ui, name);
            return;
        }
        eprintln!("TermiX: unknown profile {name:?}");
    }
    add_terminal_tab_at(
        notebook,
        tabs,
        ui,
        request.directory.clone(),
        request.command.clone(),
    );
}

/// Renders `window` (without its shadow) and writes it as a PNG. False while
/// GTK has not drawn the window yet, so the caller can try again.
fn save_screenshot(window: &ApplicationWindow, path: &std::path::Path) -> bool {
    let (width, height) = (window.width(), window.height());
    let paintable = gtk::WidgetPaintable::new(Some(window));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, width as f64, height as f64);
    let (Some(node), Some(renderer)) = (snapshot.to_node(), window.renderer()) else {
        return false;
    };
    let bounds = gtk::graphene::Rect::new(0.0, 0.0, width as f32, height as f32);
    let texture = renderer.render_texture(node, Some(&bounds));
    match texture.save_to_png(path) {
        Ok(()) => eprintln!("TermiX: screenshot saved to {}", path.display()),
        Err(error) => eprintln!("TermiX: could not save the screenshot: {error}"),
    }
    true
}

/// Tells screen readers about something that happened without a visible
/// change at the focus (a copy, a finished command).
fn announce(widget: &impl IsA<gtk::Accessible>, message: &str) {
    widget.announce(message, gtk::AccessibleAnnouncementPriority::Medium);
}

/// Ctrl+F6: moves the focus from the terminal to the header tabs and back,
/// so the tab strip and header buttons are reachable with Tab and arrows.
fn toggle_header_focus(
    window: &ApplicationWindow,
    header: &HeaderBar,
    ui: &UiState,
    notebook: &Notebook,
) {
    let in_header =
        gtk::prelude::GtkWindowExt::focus(window).is_some_and(|focus| focus.is_ancestor(header));
    if in_header {
        if let Some(terminal) = active_terminal(ui) {
            terminal.grab_focus();
        }
        return;
    }
    let page = current_page_widget(notebook);
    let select = ui
        .header_tabs
        .borrow()
        .iter()
        .find(|(tab_page, _)| Some(tab_page) == page.as_ref())
        .and_then(|(_, tab)| tab.title.parent());
    if let Some(select) = select {
        select.grab_focus();
    }
}

fn active_terminal(ui: &UiState) -> Option<Terminal> {
    ui.active_terminal
        .borrow()
        .as_ref()
        .and_then(glib::WeakRef::upgrade)
}

#[derive(Clone)]
struct HeaderTab {
    root: GtkBox,
    title: Label,
    /// Dot shown while a background tab has new output or rang the bell.
    indicator: Label,
    /// Spins while a program runs in the tab's active pane.
    spinner: gtk::Spinner,
    /// Name set with Rename Tab; when set it replaces the automatic title.
    custom_title: std::rc::Rc<std::cell::RefCell<Option<String>>>,
}

fn current_page_widget(notebook: &Notebook) -> Option<gtk::Widget> {
    notebook
        .current_page()
        .and_then(|index| notebook.nth_page(Some(index)))
}

fn page_is_current(notebook: &Notebook, page: &gtk::Widget) -> bool {
    current_page_widget(notebook).is_some_and(|current| current == *page)
}

fn set_active_terminal(terminal: Option<Terminal>, tab_slot: Option<&TabSlot>, ui: &UiState) {
    if let (Some(terminal), Some(tab_slot)) = (terminal.as_ref(), tab_slot) {
        *tab_slot.borrow_mut() = Some(terminal.downgrade());
    }
    let previous = ui
        .active_terminal
        .replace(terminal.as_ref().map(Terminal::downgrade))
        .and_then(|previous| previous.upgrade());
    if let Some(previous) = previous {
        previous.remove_css_class("termix-focused");
    }
    if let Some(terminal) = terminal {
        terminal.add_css_class("termix-focused");
        let can_close = terminal.parent().is_some_and(|parent| parent.is::<Paned>());
        ui.close_pane.set_visible(can_close);
        refresh_active_directory(&terminal, ui);
    } else {
        ui.close_pane.set_visible(false);
        *ui.active_directory.borrow_mut() = None;
        ui.generation.set(ui.generation.get().wrapping_add(1));
        ui.status_directory.set_text(tr("No active terminal"));
        ui.status_git.set_text("");
    }
    update_copy_action(ui);
}

fn refresh_active_directory(terminal: &Terminal, ui: &UiState) {
    let directory = terminal_directory(terminal).or_else(|| std::env::current_dir().ok());
    *ui.active_directory.borrow_mut() = directory.clone();
    ui.generation.set(ui.generation.get().wrapping_add(1));
    match directory {
        Some(path) => {
            ui.status_directory.set_text(&display_directory(&path));
            ui.status_git.set_text(tr("Git…"));
        }
        None => {
            ui.status_directory.set_text(tr("Unknown directory"));
            ui.status_git.set_text(tr("Git status unavailable"));
        }
    }
}

fn display_directory(path: &std::path::Path) -> String {
    if let Some(home) = std::env::var_os("HOME") {
        let home = std::path::Path::new(&home);
        if let Ok(relative) = path.strip_prefix(home) {
            return if relative.as_os_str().is_empty() {
                "~".to_owned()
            } else {
                format!("~/{}", relative.display())
            };
        }
    }
    path.display().to_string()
}

fn terminal_directory(terminal: &Terminal) -> Option<std::path::PathBuf> {
    terminal
        .current_directory_uri()
        .and_then(|uri| gio::File::for_uri(uri.as_str()).path())
}
