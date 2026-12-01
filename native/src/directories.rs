//! Recent directories: every directory a shell reports (OSC 7) is counted
//! in `$XDG_STATE_HOME/termix/directories` (private), and the palette offers
//! the best ones as "Go to: …", ranked by how often and how recently they
//! were used. Delete the file to forget them.

use super::*;
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_ENTRIES: usize = 300;
/// Directories offered in the palette.
pub(crate) const PALETTE_ENTRIES: usize = 15;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Visit {
    pub(crate) path: PathBuf,
    pub(crate) count: u32,
    /// Seconds since the Unix epoch.
    pub(crate) last: u64,
}

fn file() -> PathBuf {
    state_directory().join("directories")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// "count<TAB>last<TAB>path" lines; anything else is skipped.
pub(crate) fn parse_visits(text: &str) -> Vec<Visit> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let count = fields.next()?.parse().ok()?;
            let last = fields.next()?.parse().ok()?;
            let path = fields.next().filter(|path| path.starts_with('/'))?;
            Some(Visit {
                path: PathBuf::from(path),
                count,
                last,
            })
        })
        .take(MAX_ENTRIES)
        .collect()
}

pub(crate) fn serialize_visits(visits: &[Visit]) -> String {
    visits
        .iter()
        .filter_map(|visit| {
            let path = visit
                .path
                .to_str()
                .filter(|path| !path.contains(['\n', '\t']))?;
            Some(format!("{}\t{}\t{path}\n", visit.count, visit.last))
        })
        .collect()
}

/// Frequency weighted by recency, as zoxide and z do.
pub(crate) fn score(visit: &Visit, now: u64) -> f64 {
    let age = now.saturating_sub(visit.last);
    let weight = match age {
        0..3_600 => 4.0,
        3_600..86_400 => 2.0,
        86_400..604_800 => 0.5,
        _ => 0.25,
    };
    f64::from(visit.count) * weight
}

/// Counts a visit to `path`, keeping the best MAX_ENTRIES directories.
pub(crate) fn record_visit(visits: &mut Vec<Visit>, path: &Path, now: u64) {
    match visits.iter_mut().find(|visit| visit.path == path) {
        Some(visit) => {
            visit.count = visit.count.saturating_add(1);
            visit.last = now;
        }
        None => visits.push(Visit {
            path: path.to_owned(),
            count: 1,
            last: now,
        }),
    }
    if visits.len() > MAX_ENTRIES {
        visits.sort_by(|a, b| score(b, now).total_cmp(&score(a, now)));
        visits.truncate(MAX_ENTRIES);
    }
}

/// Records that a shell entered `path` (home itself is not worth listing).
pub(crate) fn remember_directory(path: &Path) {
    if !path.is_absolute() || path == glib::home_dir() {
        return;
    }
    let mut visits = fs::read_to_string(file())
        .map(|text| parse_visits(&text))
        .unwrap_or_default();
    record_visit(&mut visits, path, now());
    let directory = state_directory();
    let temporary = directory.join(format!("directories.{}.tmp", std::process::id()));
    let written = fs::create_dir_all(&directory).and_then(|()| {
        fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&temporary)?
            .write_all(serialize_visits(&visits).as_bytes())?;
        fs::rename(&temporary, file())
    });
    if let Err(error) = written {
        eprintln!("TermiX: could not remember the directory: {error}");
    }
}

/// The best existing directories, best first.
pub(crate) fn recent_directories(limit: usize) -> Vec<PathBuf> {
    let mut visits = fs::read_to_string(file())
        .map(|text| parse_visits(&text))
        .unwrap_or_default();
    let now = now();
    visits.sort_by(|a, b| score(b, now).total_cmp(&score(a, now)));
    visits
        .into_iter()
        .map(|visit| visit.path)
        .filter(|path| path.is_dir())
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequent_and_recent_directories_rank_first() {
        let mut visits = Vec::new();
        let day = 86_400;
        record_visit(&mut visits, Path::new("/old"), 0);
        for _ in 0..3 {
            record_visit(&mut visits, Path::new("/old"), 0);
        }
        record_visit(&mut visits, Path::new("/new"), 10 * day);
        let now = 10 * day + 60;
        // 4 old visits (×0.25) score 1, one visit within the hour scores 4.
        assert!(score(&visits[1], now) > score(&visits[0], now));
        assert_eq!(visits[0].count, 4);
    }

    #[test]
    fn visits_round_trip_and_skip_bad_lines() {
        let visits = vec![Visit {
            path: PathBuf::from("/home/me/a b"),
            count: 3,
            last: 42,
        }];
        assert_eq!(parse_visits(&serialize_visits(&visits)), visits);
        assert!(parse_visits("x\ty\t/z\n3\t4\trelative\n").is_empty());
    }

    #[test]
    fn random_files_never_panic() {
        for input in crate::fuzz::inputs(11, 2000, &["3\t", "42\t", "/tmp", "\n"]) {
            for visit in parse_visits(&input) {
                assert!(visit.path.is_absolute(), "input: {input:?}");
            }
        }
    }
}
