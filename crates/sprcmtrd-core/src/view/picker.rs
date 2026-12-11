//! File picker: the entries a [`scan`] found, filtered by the typed text.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use regex::{Regex, RegexBuilder};

use crate::comtrade::search::{self, Filters, Found};
use crate::error::Result as FileResult;

/// An entry in the file picker.
#[derive(Debug, Clone)]
pub enum PickerEntry {
    /// A subdirectory.
    Dir {
        /// Directory name.
        name: String,
        /// Full path.
        path: PathBuf,
    },
    /// A recording.
    Recording {
        /// Path relative to the picker directory.
        name: String,
        /// Path of the main file.
        path: PathBuf,
        /// Station name, start time and channel counts, or the parse error.
        details: Result<(String, String, usize, usize), String>,
    },
}

impl PickerEntry {
    /// Name used for filtering and display.
    pub fn name(&self) -> &str {
        match self {
            Self::Dir { name, .. } | Self::Recording { name, .. } => name,
        }
    }
}

/// File picker state.
#[derive(Debug, Clone)]
pub struct Picker {
    /// Directory being shown.
    pub dir: PathBuf,
    /// Filter text.
    pub query: String,
    /// All entries found so far.
    pub entries: Vec<PickerEntry>,
    /// Indices into `entries` matching the filter.
    pub filtered: Vec<usize>,
    /// Selected position in `filtered`.
    pub selected: usize,
    /// Scan still running.
    pub scanning: bool,
    /// Filter or scan error.
    pub error: Option<String>,
    /// Subdirectories are searched too.
    pub recursive: bool,
    /// Only recordings that load completely are listed.
    pub valid_only: bool,
    matcher: Matcher,
    /// Number of the scan that fills it.
    pub generation: u64,
}

/// Compiled picker filter.
#[derive(Debug, Clone)]
enum Matcher {
    /// Case-insensitive substring (stored lowercase).
    Substring(String),
    /// Case-insensitive regular expression.
    Regex(Regex),
}

impl Matcher {
    fn matches(&self, name: &str) -> bool {
        match self {
            Self::Substring(q) => name.to_lowercase().contains(q.as_str()),
            Self::Regex(re) => re.is_match(name),
        }
    }
}

impl Picker {
    /// An empty picker for `dir`, filtered by `query`, to be filled by scan
    /// `generation`.
    pub fn new(dir: PathBuf, query: String, recursive: bool, valid_only: bool, generation: u64) -> Self {
        let mut p = Self {
            dir,
            query,
            entries: Vec::new(),
            filtered: Vec::new(),
            selected: 0,
            scanning: true,
            error: None,
            recursive,
            valid_only,
            matcher: Matcher::Substring(String::new()),
            generation,
        };
        p.refilter();
        p
    }

    /// Recompiles the filter after a query change and filters all entries.
    pub fn refilter(&mut self) {
        self.matcher = if let Some(re) = self.query.strip_prefix('/') {
            match RegexBuilder::new(re).case_insensitive(true).build() {
                Ok(re) => Matcher::Regex(re),
                Err(e) => {
                    // Keep the previous list while the regex is invalid.
                    self.error = Some(format!("invalid regex: {}", e.to_string().lines().last().unwrap_or("")));
                    return;
                }
            }
        } else {
            Matcher::Substring(self.query.to_lowercase())
        };
        self.error = None;
        self.filtered = (0..self.entries.len())
            .filter(|&i| self.matcher.matches(self.entries[i].name()))
            .collect();
        self.selected = self.selected.min(self.filtered.len().saturating_sub(1));
    }

    /// Adds a scanned entry, filtering only the new one (scans can be large).
    pub fn push(&mut self, entry: PickerEntry) {
        if self.matcher.matches(entry.name()) {
            self.filtered.push(self.entries.len());
        }
        self.entries.push(entry);
    }

    /// The selected entry.
    pub fn current(&self) -> Option<&PickerEntry> {
        self.filtered.get(self.selected).map(|&i| &self.entries[i])
    }
}

/// Scans `dir` for subdirectories and recordings (in all subdirectories
/// when `recursive`) and calls `f` for each. With `valid_only`, recordings
/// that fail to load completely are skipped. Stops when `f` breaks or `stop`
/// is true.
pub fn scan(
    dir: &Path,
    recursive: bool,
    valid_only: bool,
    stop: &dyn Fn() -> bool,
    f: &mut dyn FnMut(PickerEntry) -> ControlFlow<()>,
) -> FileResult<()> {
    // Immediate subdirectories first, for navigation.
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    for path in dirs {
        let name = format!("{}/", path.file_name().unwrap_or_default().to_string_lossy());
        if stop() || f(PickerEntry::Dir { name, path }).is_break() {
            return Ok(());
        }
    }

    let filters = Filters {
        valid: valid_only,
        ..Filters::default()
    };
    // Why it ended doesn't matter: `f` knows when it stopped the search.
    let _ = search::search(dir, recursive, &filters, stop, &mut |found| {
        let Found::Recording(entry) = found else {
            return ControlFlow::Continue(());
        };
        let details = entry.config.map(|c| {
            (
                c.station_name,
                c.start_time.strftime("%Y-%m-%d %H:%M:%S").to_string(),
                c.analog.len(),
                c.binary.len(),
            )
        });
        f(PickerEntry::Recording {
            name: entry.name,
            path: entry.rec.main_file().to_path_buf(),
            details,
        })
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_filters_new_entries() {
        let mut p = Picker::new(PathBuf::from("/"), "/^a/b".into(), true, false, 1);
        for name in ["a/b/x.cfg", "c/a/b.cfg"] {
            p.push(PickerEntry::Recording {
                name: name.into(),
                path: name.into(),
                details: Err(String::new()),
            });
        }
        assert_eq!(p.filtered, [0]);
        p.query = "B.CFG".into();
        p.refilter();
        assert_eq!(p.filtered, [1]);
    }
}
