//! Command-line options: `termix -e CMD`, `-w DIR`, `-p PROFILE`, `--layout NAME`,
//! `--tab`, `--toggle`, `--version`.
//!
//! TermiX is a single-instance application: when it already runs, GApplication
//! forwards the arguments (and the caller's working directory) to that
//! instance, which opens a new window for them.

use super::*;

/// What a launch asks for; empty means "open a window as usual".
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LaunchRequest {
    pub(crate) directory: Option<std::path::PathBuf>,
    pub(crate) command: Option<String>,
    pub(crate) profile: Option<String>,
    pub(crate) layout: Option<String>,
    /// --tab: open in the most recently used window instead of a new one.
    pub(crate) new_tab: bool,
    /// --toggle: show or hide TermiX (for a global shortcut).
    pub(crate) toggle: bool,
}

impl LaunchRequest {
    pub(crate) fn is_empty(&self) -> bool {
        self.directory.is_none()
            && self.command.is_none()
            && self.profile.is_none()
            && self.layout.is_none()
    }
}

pub(crate) fn install_options(app: &Application) {
    app.add_main_option(
        "command",
        glib::Char::from(b'e'),
        glib::OptionFlags::NONE,
        glib::OptionArg::String,
        tr("Run COMMAND in the new tab's shell"),
        Some("COMMAND"),
    );
    app.add_main_option(
        "working-directory",
        glib::Char::from(b'w'),
        glib::OptionFlags::NONE,
        glib::OptionArg::Filename,
        tr("Start the new tab in DIRECTORY"),
        Some("DIRECTORY"),
    );
    app.add_main_option(
        "profile",
        glib::Char::from(b'p'),
        glib::OptionFlags::NONE,
        glib::OptionArg::String,
        tr("Open the [profile.NAME] from config.ini"),
        Some("NAME"),
    );
    app.add_main_option(
        "layout",
        glib::Char::from(b'l'),
        glib::OptionFlags::NONE,
        glib::OptionArg::String,
        tr("Open a saved layout"),
        Some("NAME"),
    );
    app.add_main_option(
        "tab",
        glib::Char::from(b't'),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        tr("Open in the last used window instead of a new one"),
        None,
    );
    app.add_main_option(
        "toggle",
        glib::Char::from(0),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        tr("Show or hide TermiX (bind it to a keyboard shortcut)"),
        None,
    );
    app.add_main_option(
        "version",
        glib::Char::from(b'v'),
        glib::OptionFlags::NONE,
        glib::OptionArg::None,
        tr("Print the version and exit"),
        None,
    );
    // --version is answered by the launching process, without a window.
    app.connect_handle_local_options(|_, options| {
        if options.contains("version") {
            println!("TermiX {}", env!("CARGO_PKG_VERSION"));
            return std::ops::ControlFlow::Break(glib::ExitCode::SUCCESS);
        }
        std::ops::ControlFlow::Continue(())
    });
}

/// Reads options from a (possibly remote) command line. A relative directory
/// is resolved against the caller's working directory; invalid values are
/// reported and ignored.
pub(crate) fn request_from(command_line: &gio::ApplicationCommandLine) -> LaunchRequest {
    let options = command_line.options_dict();
    let text = |key: &str| {
        options
            .lookup::<String>(key)
            .ok()
            .flatten()
            .filter(|value| !value.is_empty())
    };

    let command = text("command").filter(|command| {
        let valid = valid_command(command);
        if !valid {
            eprintln!("termix: --command must be one line");
        }
        valid
    });
    let profile = text("profile");
    let layout = text("layout");
    let directory = options
        .lookup::<std::path::PathBuf>("working-directory")
        .ok()
        .flatten()
        .map(|directory| match command_line.cwd() {
            Some(base) if directory.is_relative() => base.join(directory),
            _ => directory,
        })
        .filter(|directory| {
            let exists = directory.is_dir();
            if !exists {
                eprintln!("termix: {} is not a directory", directory.display());
            }
            exists
        });
    LaunchRequest {
        directory,
        command,
        profile,
        layout,
        new_tab: options.contains("tab"),
        toggle: options.contains("toggle"),
    }
}

/// A command is typed into the shell followed by Enter, so it must be a
/// single line; length is bounded to keep it a command, not a script.
pub(crate) fn valid_command(command: &str) -> bool {
    command.len() <= 4096 && !command.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_must_be_single_lines() {
        assert!(valid_command("htop"));
        assert!(valid_command("ssh -t host 'tmux attach'"));
        assert!(!valid_command("echo one\necho two"));
        assert!(!valid_command(&"x".repeat(5000)));
    }

    #[test]
    fn empty_requests_open_a_normal_window() {
        assert!(LaunchRequest::default().is_empty());
        assert!(
            !LaunchRequest {
                command: Some("htop".to_owned()),
                ..LaunchRequest::default()
            }
            .is_empty()
        );
    }
}
