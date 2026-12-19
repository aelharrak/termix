//! Saved window layout: tabs, split trees, and each pane's directory.
//!
//! Stored as plain text in `$XDG_STATE_HOME/termix/session`:
//!
//! ```text
//! termix-session 1
//! current 1
//! tab
//! split horizontal 640
//! pane /home/me/project
//! pane /home/me/project/native
//! tab
//! pane /home/me
//! ```
//!
//! After each `tab` line come optional `title NAME`, `pinned`, and `color N`
//! lines, then the split tree in pre-order: a `split` line is followed by
//! its start child, then its end child.

use std::{
    fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const HEADER: &str = "termix-session 1";
/// Bounds that keep a damaged or hostile file from building huge layouts.
const MAX_TABS: usize = 64;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    /// A terminal; `None` when its directory was unknown.
    Pane(Option<PathBuf>),
    Split {
        horizontal: bool,
        position: i32,
        start: Box<Node>,
        end: Box<Node>,
    },
}

/// What a tab keeps besides its panes: its name, pin, and color.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabMeta {
    pub title: Option<String>,
    pub pinned: bool,
    /// Index into the tab colors (0 to 7).
    pub color: Option<u8>,
}

/// Tab colors a session may name (see TAB_COLORS).
const COLORS: u8 = 8;
const MAX_TITLE: usize = 100;

fn valid_title(title: &str) -> bool {
    !title.is_empty() && title.len() <= MAX_TITLE && !title.chars().any(char::is_control)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    pub tabs: Vec<Node>,
    /// One entry per tab (missing entries mean defaults).
    pub meta: Vec<TabMeta>,
    pub current: usize,
}

pub fn load() -> Option<Session> {
    parse(&fs::read_to_string(path()).ok()?)
}

/// Writes the session atomically; an empty session removes the file, so
/// closing every tab starts the next launch fresh.
pub fn save(session: &Session) -> io::Result<()> {
    let path = path();
    if session.tabs.is_empty() {
        return match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "session path has no parent"))?;
    fs::create_dir_all(parent)?;
    let temporary = path.with_extension("tmp");
    // Private: the layout lists the directories the user works in.
    Write::write_all(
        &mut fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?,
        serialize(session).as_bytes(),
    )?;
    fs::rename(temporary, path)
}

pub fn remove() -> io::Result<()> {
    save(&Session::default())
}

/// Lines of each pane kept by `restore_contents`.
pub const MAX_CONTENT_LINES: usize = 200;
const CONTENTS_HEADER: &str = "termix-contents 1";
/// Bound on panes read back, against a damaged file.
const MAX_PANES: usize = 4096;

/// Saves each pane's last lines, in the session's pane order, next to the
/// session file (private, like it). No contents removes the file.
pub fn save_contents(contents: &[String]) -> io::Result<()> {
    let path = path().with_file_name("session-contents");
    if contents.iter().all(String::is_empty) {
        return match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    Write::write_all(
        &mut fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?,
        serialize_contents(contents).as_bytes(),
    )?;
    fs::rename(temporary, path)
}

pub fn load_contents() -> Vec<String> {
    fs::read_to_string(path().with_file_name("session-contents"))
        .ok()
        .and_then(|text| parse_contents(&text))
        .unwrap_or_default()
}

/// `pane` starts each pane; its lines follow, each prefixed with `| `.
pub fn serialize_contents(contents: &[String]) -> String {
    let mut text = format!("{CONTENTS_HEADER}\n");
    for pane in contents {
        text.push_str("pane\n");
        for line in pane.lines() {
            text.push_str("| ");
            text.push_str(line);
            text.push('\n');
        }
    }
    text
}

pub fn parse_contents(text: &str) -> Option<Vec<String>> {
    let mut lines = text.lines();
    if lines.next()? != CONTENTS_HEADER {
        return None;
    }
    let mut contents: Vec<Vec<&str>> = Vec::new();
    for line in lines {
        if line == "pane" {
            if contents.len() >= MAX_PANES {
                return None;
            }
            contents.push(Vec::new());
        } else {
            let pane = contents.last_mut()?;
            if pane.len() < MAX_CONTENT_LINES {
                pane.push(line.strip_prefix("| ").or_else(|| line.strip_prefix('|'))?);
            }
        }
    }
    Some(contents.into_iter().map(|pane| pane.join("\n")).collect())
}

fn path() -> PathBuf {
    // XDG state directory, as the shell integrations use for history.
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|directory| directory.is_absolute())
        .unwrap_or_else(|| gtk::glib::home_dir().join(".local").join("state"))
        .join("termix")
        .join("session")
}

pub fn serialize(session: &Session) -> String {
    let mut text = format!("{HEADER}\ncurrent {}\n", session.current);
    for (index, tab) in session.tabs.iter().enumerate() {
        text.push_str("tab\n");
        if let Some(meta) = session.meta.get(index) {
            if let Some(title) = meta.title.as_deref().filter(|title| valid_title(title)) {
                text.push_str(&format!("title {title}\n"));
            }
            if meta.pinned {
                text.push_str("pinned\n");
            }
            if let Some(color) = meta.color.filter(|color| *color < COLORS) {
                text.push_str(&format!("color {color}\n"));
            }
        }
        write_node(tab, &mut text);
    }
    text
}

fn write_node(node: &Node, text: &mut String) {
    match node {
        Node::Pane(directory) => {
            // Lines are the format's separator, so a path with a newline is dropped.
            let directory = directory
                .as_deref()
                .and_then(Path::to_str)
                .filter(|path| !path.contains('\n'))
                .unwrap_or("");
            text.push_str(&format!("pane {directory}\n"));
        }
        Node::Split {
            horizontal,
            position,
            start,
            end,
        } => {
            let orientation = if *horizontal {
                "horizontal"
            } else {
                "vertical"
            };
            text.push_str(&format!("split {orientation} {position}\n"));
            write_node(start, text);
            write_node(end, text);
        }
    }
}

pub fn parse(text: &str) -> Option<Session> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let current = lines.next()?.strip_prefix("current ")?.parse().ok()?;
    let mut lines = lines.peekable();
    let mut tabs = Vec::new();
    let mut meta = Vec::new();
    while let Some(line) = lines.next() {
        if line != "tab" || tabs.len() >= MAX_TABS {
            return None;
        }
        let mut tab = TabMeta::default();
        while let Some(next) = lines.peek() {
            if let Some(title) = next.strip_prefix("title ") {
                tab.title = valid_title(title).then(|| title.to_owned());
            } else if *next == "pinned" {
                tab.pinned = true;
            } else if let Some(color) = next.strip_prefix("color ") {
                tab.color = color.parse::<u8>().ok().filter(|color| *color < COLORS);
            } else {
                break;
            }
            lines.next();
        }
        tabs.push(parse_node(&mut lines, 0)?);
        meta.push(tab);
    }
    let current = if current < tabs.len() { current } else { 0 };
    Some(Session {
        tabs,
        meta,
        current,
    })
}

fn parse_node<'a>(lines: &mut impl Iterator<Item = &'a str>, depth: usize) -> Option<Node> {
    if depth > MAX_DEPTH {
        return None;
    }
    let line = lines.next()?;
    if let Some(directory) = line.strip_prefix("pane ") {
        let directory = (!directory.is_empty()).then(|| PathBuf::from(directory));
        return Some(Node::Pane(directory));
    }
    let mut fields = line.strip_prefix("split ")?.split(' ');
    let horizontal = match fields.next()? {
        "horizontal" => true,
        "vertical" => false,
        _ => return None,
    };
    let position = fields.next()?.parse::<i32>().ok()?.max(0);
    Some(Node::Split {
        horizontal,
        position,
        start: Box::new(parse_node(lines, depth + 1)?),
        end: Box::new(parse_node(lines, depth + 1)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_files_parse_and_round_trip() {
        let fragments = [
            "termix-session 1\n",
            "current 0\n",
            "current 9\n",
            "tab\n",
            "split horizontal 10\n",
            "split vertical -5\n",
            "pane /tmp\n",
            "pane \n",
            "title Build server\n",
            "pinned\n",
            "color 3\n",
            "color 9\n",
            "\n",
        ];
        for input in crate::fuzz::inputs(2, 3000, &fragments) {
            if let Some(session) = parse(&input) {
                assert_eq!(
                    parse(&serialize(&session)),
                    Some(session),
                    "input: {input:?}"
                );
            }
        }
    }

    fn sample() -> Session {
        Session {
            meta: vec![
                TabMeta {
                    title: Some("Build server".to_owned()),
                    pinned: true,
                    color: Some(3),
                },
                TabMeta::default(),
            ],
            current: 1,
            tabs: vec![
                Node::Split {
                    horizontal: true,
                    position: 640,
                    start: Box::new(Node::Pane(Some("/home/me/project".into()))),
                    end: Box::new(Node::Split {
                        horizontal: false,
                        position: 300,
                        start: Box::new(Node::Pane(Some("/home/me/dir with space".into()))),
                        end: Box::new(Node::Pane(None)),
                    }),
                },
                Node::Pane(Some("/tmp".into())),
            ],
        }
    }

    #[test]
    fn round_trips_pane_contents() {
        let contents = vec![
            "$ ls\nREADME.md\n| not a marker\npane".to_owned(),
            String::new(),
            "only line".to_owned(),
        ];
        assert_eq!(
            parse_contents(&serialize_contents(&contents)),
            Some(contents)
        );
        assert_eq!(parse_contents("other\n"), None);
        assert_eq!(
            parse_contents("termix-contents 1\n| orphan\n"),
            None,
            "lines before a pane"
        );
    }

    #[test]
    fn round_trips_tabs_splits_and_directories() {
        let session = sample();
        assert_eq!(parse(&serialize(&session)), Some(session));
    }

    #[test]
    fn writes_a_readable_pre_order_layout() {
        let text = serialize(&sample());
        assert!(text.starts_with("termix-session 1\ncurrent 1\ntab\ntitle Build server\npinned\ncolor 3\nsplit horizontal 640\npane /home/me/project\nsplit vertical 300\n"));
        assert!(text.ends_with("tab\npane /tmp\n"));
    }

    #[test]
    fn rejects_unknown_or_truncated_files() {
        assert_eq!(parse(""), None);
        assert_eq!(parse("other-format\ncurrent 0\n"), None);
        assert_eq!(
            parse("termix-session 1\ncurrent 0\ntab\nsplit horizontal 10\npane /a\n"),
            None,
            "a split needs two children"
        );
        assert_eq!(
            parse("termix-session 1\ncurrent 0\ntab\nsplit diagonal 1\n"),
            None
        );
        assert_eq!(parse("termix-session 1\ncurrent 0\nwindow\n"), None);
    }

    #[test]
    fn clamps_the_current_tab_and_negative_positions() {
        let session =
            parse("termix-session 1\ncurrent 9\ntab\nsplit vertical -5\npane /a\npane /b\n")
                .unwrap();
        assert_eq!(session.current, 0);
        assert!(matches!(session.tabs[0], Node::Split { position: 0, .. }));
    }

    #[test]
    fn limits_depth_against_damaged_files() {
        let mut text = "termix-session 1\ncurrent 0\ntab\n".to_owned();
        for _ in 0..=MAX_DEPTH + 1 {
            text.push_str("split vertical 1\n");
        }
        assert_eq!(parse(&text), None);
    }

    #[test]
    fn drops_directories_that_would_break_the_line_format() {
        let session = Session {
            current: 0,
            tabs: vec![Node::Pane(Some("/tmp/evil\ntab".into()))],
            meta: Vec::new(),
        };
        assert_eq!(
            parse(&serialize(&session)).unwrap().tabs,
            vec![Node::Pane(None)]
        );
    }
}
