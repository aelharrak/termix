//! Running inside Flatpak. A terminal in a sandbox must start the user's
//! shell, Git, and editor on the host, through `flatpak-spawn --host` (this
//! needs `--talk-name=org.freedesktop.Flatpak`). Outside Flatpak every
//! function here is a no-op wrapper.
//!
//! The host shell's foreground program is not visible from the sandbox
//! (`/proc` is private), so `ensure_foreground_helper` runs a small script on
//! the host (shell/host-foreground.sh) that publishes each pane's foreground
//! program into the shared runtime directory; tab titles, close confirmation,
//! and finished-command notifications then work as outside.

use gtk::glib;
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

pub(crate) fn in_flatpak() -> bool {
    static FLATPAK: OnceLock<bool> = OnceLock::new();
    *FLATPAK.get_or_init(|| Path::new("/.flatpak-info").exists())
}

/// The user's login shell: $SHELL, or from the host's passwd in Flatpak
/// (where $SHELL is the sandbox's /bin/sh).
pub(crate) fn user_shell() -> String {
    static SHELL: OnceLock<String> = OnceLock::new();
    SHELL
        .get_or_init(|| {
            if in_flatpak() {
                let user = glib::user_name().to_string_lossy().into_owned();
                let shell = Command::new("flatpak-spawn")
                    .args(["--host", "getent", "passwd", &user])
                    .output()
                    .ok()
                    .and_then(|output| {
                        String::from_utf8_lossy(&output.stdout)
                            .trim_end()
                            .rsplit(':')
                            .next()
                            .map(str::to_owned)
                    })
                    .filter(|shell| shell.starts_with('/'));
                return shell.unwrap_or_else(|| "/bin/bash".to_owned());
            }
            std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned())
        })
        .clone()
}

/// `argv` as run on the host: in Flatpak, prefixed with flatpak-spawn and its
/// directory and environment options (which then stay out of `env`).
pub(crate) fn host_argv(
    argv: Vec<String>,
    directory: Option<&Path>,
    env: &mut Vec<String>,
) -> Vec<String> {
    if !in_flatpak() {
        return argv;
    }
    let mut wrapped = vec![
        "flatpak-spawn".to_owned(),
        "--host".to_owned(),
        "--watch-bus".to_owned(),
    ];
    if let Some(directory) = directory {
        wrapped.push(format!("--directory={}", directory.display()));
    }
    wrapped.extend(env.drain(..).map(|variable| format!("--env={variable}")));
    wrapped.extend(argv);
    wrapped
}

/// A command for a host program (Git): flatpak-spawn --host in Flatpak.
pub(crate) fn host_command(program: &str) -> Command {
    if in_flatpak() {
        let mut command = Command::new("flatpak-spawn");
        command.args(["--host", program]);
        command
    } else {
        Command::new(program)
    }
}

/// Private runtime files shared with host programs: the app's own directory
/// under $XDG_RUNTIME_DIR in Flatpak (the only part the host also sees).
pub(crate) fn runtime_directory() -> PathBuf {
    let base = glib::user_runtime_dir();
    if in_flatpak() {
        base.join("app").join("dev.termix.terminal")
    } else {
        base.join("termix")
    }
}

/// Starts, once, the host helper that publishes each pane's foreground
/// program (shell/host-foreground.sh): the shell and its /proc live on the
/// host, and this process cannot read them from the sandbox. The helper
/// exits on its own when every pane has closed, so no cleanup is needed.
pub(crate) fn ensure_foreground_helper() {
    if !in_flatpak() {
        return;
    }
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let directory = runtime_directory();
    let script = directory.join("host-foreground.sh");
    let write = || -> io::Result<()> {
        fs::write(&script, include_str!("../shell/host-foreground.sh"))?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
    };
    if let Err(error) = write() {
        eprintln!("TermiX: could not install the host helper: {error}");
        return;
    }
    let spawn = Command::new("flatpak-spawn")
        .args([
            "--host",
            "/bin/sh",
            &script.to_string_lossy(),
            &directory.to_string_lossy(),
        ])
        .spawn();
    match spawn {
        Ok(mut child) => {
            // Reaped when it ends, so it does not stay a zombie.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(error) => eprintln!("TermiX: could not start the host helper: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_flatpak_commands_are_unchanged() {
        if in_flatpak() {
            return;
        }
        let mut env = vec!["TERM=xterm-256color".to_owned()];
        assert_eq!(
            host_argv(vec!["bash".to_owned()], Some(Path::new("/tmp")), &mut env),
            vec!["bash".to_owned()]
        );
        assert_eq!(env.len(), 1);
    }
}
