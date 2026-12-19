//! SSH hosts from `~/.ssh/config` for the command palette.

/// Concrete `Host` names in an OpenSSH config, in file order, without
/// patterns (`*`, `?`, `!`) or names that could not be typed safely.
#[cfg(test)]
fn parse_ssh_hosts(text: &str) -> Vec<String> {
    let mut hosts = Vec::new();
    collect_hosts(text, &mut hosts, &mut |_| None);
    hosts
}

/// Adds the hosts of `text` to `hosts`; `include` returns the text of the
/// files an `Include` line names (None when there is nothing to read).
fn collect_hosts(
    text: &str,
    hosts: &mut Vec<String>,
    include: &mut dyn FnMut(&str) -> Option<Vec<String>>,
) {
    for line in text.lines() {
        let line = line.trim();
        let mut words = line.split_whitespace();
        let Some(keyword) = words.next() else {
            continue;
        };
        // "Host=name" is also valid OpenSSH syntax.
        let (keyword, first) = match keyword.split_once('=') {
            Some((keyword, value)) => (keyword, (!value.is_empty()).then_some(value)),
            None => (keyword, None),
        };
        if keyword.eq_ignore_ascii_case("include") {
            for pattern in first.into_iter().chain(words.by_ref()) {
                for included in include(pattern).unwrap_or_default() {
                    collect_hosts(&included, hosts, include);
                }
            }
            continue;
        }
        if !keyword.eq_ignore_ascii_case("host") {
            continue;
        }
        for host in first.into_iter().chain(words) {
            if valid_host(host) && !hosts.iter().any(|known| known == host) {
                hosts.push(host.to_owned());
            }
        }
    }
}

/// A host name that is safe to type after `ssh `: no pattern, no option,
/// no shell syntax.
pub(crate) fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host.len() <= 255
        && !host.starts_with('-')
        && host
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "._-@:".contains(character))
}

/// Files read through `Include`, against include loops and huge trees.
const MAX_INCLUDED_FILES: usize = 64;

/// Hosts of the user's `~/.ssh/config` and the files it includes (relative
/// to `~/.ssh`, `~` allowed, `*` and `?` in the file name); empty when it
/// is missing.
pub(crate) fn ssh_hosts() -> Vec<String> {
    let home = gtk::glib::home_dir();
    let ssh = home.join(".ssh");
    let Ok(text) = std::fs::read_to_string(ssh.join("config")) else {
        return Vec::new();
    };
    let mut read = 0;
    let mut include = |pattern: &str| {
        let path = match pattern.strip_prefix("~/") {
            Some(rest) => home.join(rest),
            None => ssh.join(pattern),
        };
        let (directory, name) = (
            path.parent()?.to_owned(),
            path.file_name()?.to_str()?.to_owned(),
        );
        let mut files: Vec<_> = std::fs::read_dir(&directory)
            .ok()?
            .flatten()
            .filter(|entry| {
                entry
                    .file_name()
                    .to_str()
                    .is_some_and(|file| wildcard_matches(&name, file))
            })
            .map(|entry| entry.path())
            .filter(|path| path.is_file())
            .collect();
        files.sort();
        let mut texts = Vec::new();
        for file in files {
            if read >= MAX_INCLUDED_FILES {
                break;
            }
            read += 1;
            if let Ok(text) = std::fs::read_to_string(file) {
                texts.push(text);
            }
        }
        Some(texts)
    };
    let mut hosts = Vec::new();
    collect_hosts(&text, &mut hosts, &mut include);
    hosts
}

/// Shell-style match of `text` against `pattern`: `*` is any run of
/// characters, `?` one character.
pub(crate) fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let (pattern, text): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), text.chars().collect());
    // Classic two-pointer match with backtracking to the last `*`.
    let (mut p, mut t, mut star, mut mark) = (0, 0, None, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            p += 1;
            mark = t;
        } else if let Some(position) = star {
            p = position + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|character| *character == '*')
}

/// Whether `host` matches one of the comma- or space-separated patterns
/// of `sensitive_hosts` (`prod-*`, `*.bank.example`).
pub(crate) fn is_sensitive_host(host: &str, patterns: &str) -> bool {
    patterns
        .split([',', ' '])
        .filter(|pattern| !pattern.is_empty())
        .any(|pattern| wildcard_matches(pattern, host))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_concrete_hosts_only() {
        let text = "# comment\nHost web db\n  HostName 10.0.0.1\nhost=backup\nHost *.internal !bad ??\nHost web\nHost -oProxyCommand=x a;b\nMatch host x\nHostName ignored\n";
        assert_eq!(parse_ssh_hosts(text), vec!["web", "db", "backup"]);
    }

    #[test]
    fn follows_includes() {
        let mut hosts = Vec::new();
        collect_hosts(
            "Host first\nInclude config.d/*\nHost last\n",
            &mut hosts,
            &mut |pattern| {
                assert_eq!(pattern, "config.d/*");
                Some(vec![
                    "Host work-1 work-2\n".to_owned(),
                    "Host first\n".to_owned(),
                ])
            },
        );
        assert_eq!(hosts, vec!["first", "work-1", "work-2", "last"]);
    }

    #[test]
    fn matches_wildcards() {
        assert!(wildcard_matches("prod-*", "prod-db"));
        assert!(wildcard_matches("*.bank.example", "api.bank.example"));
        assert!(wildcard_matches("db?", "db1"));
        assert!(wildcard_matches("*", ""));
        assert!(!wildcard_matches("prod-*", "staging"));
        assert!(!wildcard_matches("db?", "db12"));
        assert!(is_sensitive_host("prod-db", "staging, prod-*"));
        assert!(!is_sensitive_host("dev", "prod-* *.bank"));
        assert!(!is_sensitive_host("dev", ""));
    }

    #[test]
    fn refuses_hosts_that_are_not_plain_names() {
        assert!(valid_host("user@build-01.example.com"));
        assert!(!valid_host("-oProxyCommand=evil"));
        assert!(!valid_host("a;rm"));
        assert!(!valid_host("a b"));
        assert!(!valid_host(""));
    }
}
