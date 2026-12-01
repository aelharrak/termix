use gtk::glib;
use std::path::Path;

#[derive(Debug, Default)]
pub struct GitStatus {
    pub branch: String,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
    pub ahead: usize,
    pub behind: usize,
}

pub fn status_for_directory(directory: &Path) -> Option<GitStatus> {
    if !directory.is_dir() {
        return None;
    }

    let output = crate::sandbox::host_command("git")
        .args([
            "-c",
            "core.fsmonitor=false",
            "-C",
            directory.to_str()?,
            "status",
            "--porcelain=v2",
            "--branch",
            "--ahead-behind",
            "--untracked-files=normal",
        ])
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_PREFIX")
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    Some(parse_porcelain(&String::from_utf8_lossy(&output.stdout)))
}

/// Parses `git status --porcelain=v2 --branch` output.
fn parse_porcelain(text: &str) -> GitStatus {
    let mut status = GitStatus::default();
    for line in text.lines() {
        if let Some(branch) = line.strip_prefix("# branch.head ") {
            status.branch = if branch == "(detached)" {
                "detached".to_owned()
            } else {
                branch.to_owned()
            };
        } else if let Some(ahead_behind) = line.strip_prefix("# branch.ab ") {
            for count in ahead_behind.split_whitespace() {
                if let Some(ahead) = count.strip_prefix('+') {
                    status.ahead = ahead.parse().unwrap_or(0);
                } else if let Some(behind) = count.strip_prefix('-') {
                    status.behind = behind.parse().unwrap_or(0);
                }
            }
        } else if line.starts_with("? ") {
            status.untracked += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields
                .get(1)
                .is_some_and(|xy| xy.chars().any(|state| state != '.'))
            {
                status.modified += 1;
            }
            if line.starts_with("u ") {
                status.conflicts += 1;
            }
        }
    }
    status
}

impl GitStatus {
    /// Status-bar markup: colored branch dot and name, then modified, untracked,
    /// conflict, and ahead/behind counts.
    pub fn display_markup(&self, ansi: &crate::config::Ansi) -> String {
        let color = if self.conflicts > 0 {
            ansi.red
        } else if self.modified > 0 || self.untracked > 0 {
            ansi.yellow
        } else {
            ansi.green
        };
        let branch = glib::markup_escape_text(&self.branch);
        let conflicts = if self.conflicts > 0 {
            format!(
                "<span foreground=\"{}\">✖ {}</span>",
                ansi.red, self.conflicts
            )
        } else {
            "✖ 0".to_owned()
        };
        format!(
            "<span foreground=\"{color}\" weight=\"bold\">●  {branch}</span>     <span alpha=\"80%\">✚ {}</span>     <span alpha=\"80%\">… {}</span>     {conflicts}     <span alpha=\"80%\">⇡{} ⇣{}</span>",
            self.modified, self.untracked, self.ahead, self.behind
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSI: crate::config::Ansi = crate::config::Ansi {
        red: "#ff0000",
        green: "#00ff00",
        yellow: "#ffff00",
        blue: "#0000ff",
        magenta: "#ff00ff",
        cyan: "#00ffff",
        dim: "#808080",
    };

    #[test]
    fn parses_branch_counts_and_upstream() {
        let status = parse_porcelain(
            "# branch.oid 0123\n\
             # branch.head main\n\
             # branch.upstream origin/main\n\
             # branch.ab +3 -1\n\
             1 .M N... 100644 100644 100644 aaa bbb src/lib.rs\n\
             1 M. N... 100644 100644 100644 aaa bbb README.md\n\
             2 R. N... 100644 100644 100644 aaa bbb R100 new.rs\told.rs\n\
             u UU N... 100644 100644 100644 100644 aaa bbb ccc Cargo.lock\n\
             ? notes.txt\n\
             ? docs/new.md\n",
        );
        assert_eq!(status.branch, "main");
        assert_eq!((status.ahead, status.behind), (3, 1));
        assert_eq!(
            status.modified, 4,
            "staged, unstaged, renamed, and unmerged"
        );
        assert_eq!(status.untracked, 2);
        assert_eq!(status.conflicts, 1);
    }

    #[test]
    fn reports_detached_head_and_clean_tree() {
        let status = parse_porcelain("# branch.oid 0123\n# branch.head (detached)\n");
        assert_eq!(status.branch, "detached");
        assert_eq!(
            (status.modified, status.untracked, status.conflicts),
            (0, 0, 0)
        );
        assert_eq!((status.ahead, status.behind), (0, 0));
    }

    #[test]
    fn colors_branch_by_state() {
        let clean = GitStatus {
            branch: "main".into(),
            ..GitStatus::default()
        };
        assert!(clean.display_markup(&ANSI).contains(ANSI.green));

        let changed = GitStatus {
            modified: 1,
            ..clean_with("main")
        };
        assert!(
            changed
                .display_markup(&ANSI)
                .starts_with(&format!("<span foreground=\"{}\"", ANSI.yellow))
        );

        let conflicted = GitStatus {
            modified: 1,
            conflicts: 2,
            ..clean_with("main")
        };
        let markup = conflicted.display_markup(&ANSI);
        assert!(markup.starts_with(&format!("<span foreground=\"{}\"", ANSI.red)));
        assert!(markup.contains("✖ 2"));
    }

    #[test]
    fn escapes_branch_names_in_markup() {
        let markup = clean_with("feat/<b>&").display_markup(&ANSI);
        assert!(markup.contains("feat/&lt;b&gt;&amp;"));
        assert!(!markup.contains("<b>"));
    }

    fn clean_with(branch: &str) -> GitStatus {
        GitStatus {
            branch: branch.into(),
            ..GitStatus::default()
        }
    }
}
