//! Foreground program of a terminal, read from Linux `/proc`.
//!
//! The shell's `/proc/<pid>/stat` names the terminal's foreground process
//! group (`tpgid`). When it differs from the shell, a program such as
//! `htop` or `npm` owns the terminal, and its name titles the tab.

use std::fs;

use crate::Terminal;

/// Name of the program in the foreground of `terminal`'s shell, or `None`
/// while the shell itself is waiting at its prompt. Outside Flatpak this
/// reads `/proc`; inside, the host helper publishes it (see sandbox.rs).
pub(crate) fn foreground_program_of(terminal: &Terminal, shell_pid: i32) -> Option<String> {
    if crate::sandbox::in_flatpak() {
        let file = crate::marks::foreground_file(terminal)?;
        return parse_foreground(&fs::read_to_string(file).ok()?);
    }
    foreground_program(shell_pid)
}

/// The name from a foreground file's first line; empty means the shell is at
/// the prompt.
fn parse_foreground(text: &str) -> Option<String> {
    let name = text.lines().next()?.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Name of the program in the foreground of `shell_pid`'s terminal, or
/// `None` while the shell itself is waiting at its prompt.
pub(crate) fn foreground_program(shell_pid: i32) -> Option<String> {
    let stat = fs::read_to_string(format!("/proc/{shell_pid}/stat")).ok()?;
    let foreground = parse_tpgid(&stat)?;
    if foreground <= 0 || foreground == shell_pid {
        return None;
    }
    // argv[0] reflects names that runtimes rewrite (npm runs as "node" in comm).
    let cmdline = fs::read(format!("/proc/{foreground}/cmdline")).unwrap_or_default();
    if program_name(&cmdline).as_deref() == Some("ssh")
        && let Some(title) = ssh_title(&cmdline)
    {
        return Some(title);
    }
    program_name(&cmdline).or_else(|| {
        fs::read_to_string(format!("/proc/{foreground}/comm"))
            .ok()
            .map(|comm| comm.trim().to_owned())
            .filter(|comm| !comm.is_empty())
    })
}

/// Field 8 of `/proc/<pid>/stat`. The command name (field 2) is in
/// parentheses and may contain spaces or ')', so parsing starts after the
/// last ')'.
fn parse_tpgid(stat: &str) -> Option<i32> {
    let after_name = &stat[stat.rfind(')')? + 1..];
    // Fields after the name: state(3) ppid(4) pgrp(5) session(6) tty_nr(7) tpgid(8).
    after_name.split_whitespace().nth(5)?.parse().ok()
}

/// "ssh HOST" for an ssh command line, so the tab names the remote machine.
fn ssh_title(cmdline: &[u8]) -> Option<String> {
    let mut arguments = cmdline
        .split(|byte| *byte == 0)
        .map(String::from_utf8_lossy)
        .skip(1);
    // ssh options that take a value: the value is not the host.
    const WITH_VALUE: &str = "BbcDEeFIiJLlmOopQRSWw";
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            return arguments
                .next()
                .map(|host| format!("ssh {}", host_name(&host)));
        }
        if let Some(flags) = argument.strip_prefix('-') {
            // "-p 22" takes the next word; "-p22" and "-vA" do not.
            if flags.len() == 1 && WITH_VALUE.contains(flags) {
                arguments.next();
            }
            continue;
        }
        return (!argument.is_empty()).then(|| format!("ssh {}", host_name(&argument)));
    }
    None
}

/// The host of "user@host"; control characters are dropped.
fn host_name(destination: &str) -> String {
    destination
        .rsplit('@')
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_control())
        .take(64)
        .collect()
}

/// Basename of argv[0] from a NUL-separated `/proc/<pid>/cmdline`.
fn program_name(cmdline: &[u8]) -> Option<String> {
    let first = cmdline.split(|byte| *byte == 0).next()?;
    let first = String::from_utf8_lossy(first);
    // Some programs rewrite argv into one space-separated string.
    let first = first.split_whitespace().next()?;
    let name = first.rsplit('/').next()?.trim_start_matches('-');
    (!name.is_empty()).then(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_proc_data_never_panics() {
        for input in
            crate::fuzz::inputs(6, 3000, &["ssh", "\0", "-p", "@", "(", ")", " S 1 2 3 4 5"])
        {
            let _ = parse_tpgid(&input);
            let _ = program_name(input.as_bytes());
            let _ = ssh_title(input.as_bytes());
            let _ = parse_foreground(&input);
        }
    }

    #[test]
    fn reads_the_foreground_file() {
        assert_eq!(parse_foreground("htop\n"), Some("htop".to_owned()));
        assert_eq!(parse_foreground("ssh prod\n"), Some("ssh prod".to_owned()));
        assert_eq!(parse_foreground("\n"), None, "the shell is at the prompt");
        assert_eq!(parse_foreground(""), None);
    }

    #[test]
    fn reads_tpgid_after_the_command_name() {
        let stat = "4242 (bash) S 4000 4242 4242 34817 5151 4194560 0 0";
        assert_eq!(parse_tpgid(stat), Some(5151));
    }

    #[test]
    fn handles_command_names_with_spaces_and_parentheses() {
        let stat = "77 (my (odd) prog) R 1 77 77 34818 77 0 0";
        assert_eq!(parse_tpgid(stat), Some(77));
        assert_eq!(parse_tpgid("garbage"), None);
    }

    #[test]
    fn names_programs_from_argv() {
        assert_eq!(program_name(b"/usr/bin/htop\0"), Some("htop".to_owned()));
        assert_eq!(program_name(b"npm i\0"), Some("npm".to_owned()));
        assert_eq!(program_name(b"-bash\0"), Some("bash".to_owned()));
        assert_eq!(program_name(b"vim\0src/lib.rs\0"), Some("vim".to_owned()));
        assert_eq!(program_name(b""), None);
    }

    #[test]
    fn names_the_ssh_host() {
        assert_eq!(ssh_title(b"ssh\0prod\0"), Some("ssh prod".to_owned()));
        assert_eq!(
            ssh_title(b"ssh\0-p\x00222\0-A\0deploy@web-1.example.com\0uptime\0"),
            Some("ssh web-1.example.com".to_owned())
        );
        assert_eq!(
            ssh_title(b"ssh\0-o\0Port=22\0--\0db\0"),
            Some("ssh db".to_owned())
        );
        assert_eq!(ssh_title(b"ssh\0-v\0"), None);
    }

    #[test]
    fn current_process_is_not_a_foreground_job_of_itself() {
        // A pid with no /proc entry yields nothing rather than an error.
        assert_eq!(foreground_program(i32::MAX), None);
    }
}
