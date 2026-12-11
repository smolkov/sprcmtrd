//! File picker: the entries a [`scan`] found, filtered by the typed text.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use super::query::{Fields, Query};
use crate::comtrade::Config;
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
        /// What can be searched.
        fields: Fields,
    },
    /// A recording.
    Recording {
        /// Path relative to the picker directory.
        name: String,
        /// Path of the main file.
        path: PathBuf,
        /// Station name, start time and channel counts, or the parse error.
        details: Result<(String, String, usize, usize), String>,
        /// What can be searched.
        fields: Fields,
    },
}

impl PickerEntry {
    /// The subdirectory `name` at `path`.
    pub fn dir(name: String, path: PathBuf) -> Self {
        let fields = Fields::of_name(&name);
        Self::Dir { name, path, fields }
    }

    /// The recording `name` with its main file at `path` and its
    /// configuration, or why that can't be read.
    pub fn recording(name: String, path: PathBuf, config: Result<Config, String>) -> Self {
        let (details, fields) = match config {
            Ok(c) => {
                let start = c.start_time.strftime("%Y-%m-%d %H:%M:%S").to_string();
                let fields = Fields::of_recording(&name, &start, &c);
                (Ok((c.station_name, start, c.analog.len(), c.binary.len())), fields)
            }
            Err(e) => (Err(e), Fields::of_name(&name)),
        };
        Self::Recording {
            name,
            path,
            details,
            fields,
        }
    }

    /// Name used for display.
    pub fn name(&self) -> &str {
        match self {
            Self::Dir { name, .. } | Self::Recording { name, .. } => name,
        }
    }

    /// What can be searched.
    pub fn fields(&self) -> &Fields {
        match self {
            Self::Dir { fields, .. } | Self::Recording { fields, .. } => fields,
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
    /// The parsed `query`, the last valid one.
    parsed: Query,
    /// Number of the scan that fills it.
    pub generation: u64,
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
            parsed: Query::default(),
            generation,
        };
        p.refilter();
        p
    }

    /// Recompiles the filter after a query change and filters all entries.
    pub fn refilter(&mut self) {
        match Query::parse(&self.query) {
            Ok(query) => self.parsed = query,
            Err(e) => {
                // Keep the previous list while the regex is invalid.
                self.error = Some(e);
                return;
            }
        }
        self.error = None;
        self.filtered = (0..self.entries.len())
            .filter(|&i| self.matches(&self.entries[i]))
            .collect();
        self.selected = self.selected.min(self.filtered.len().saturating_sub(1));
    }

    /// Adds a scanned entry, filtering only the new one (scans can be large).
    pub fn push(&mut self, entry: PickerEntry) {
        if self.matches(&entry) {
            self.filtered.push(self.entries.len());
        }
        self.entries.push(entry);
    }

    fn matches(&self, entry: &PickerEntry) -> bool {
        self.parsed.matches(entry.name(), entry.fields())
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
        if stop() || f(PickerEntry::dir(name, path)).is_break() {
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
        let path = entry.rec.main_file().to_path_buf();
        f(PickerEntry::recording(entry.name, path, entry.config))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::query::tests::config;
    use super::*;

    #[test]
    fn picker_filters_new_entries() {
        let mut p = Picker::new(PathBuf::from("/"), "/^a/b".into(), true, false, 1);
        for name in ["a/b/x.cfg", "c/a/b.cfg"] {
            p.push(PickerEntry::recording(name.into(), name.into(), Err(String::new())));
        }
        assert_eq!(p.filtered, [0]);
        p.query = "B.CFG".into();
        p.refilter();
        assert_eq!(p.filtered, [1]);
    }

    #[test]
    fn picker_searches_the_configuration() {
        let mut p = Picker::new(PathBuf::from("/"), "station:north".into(), true, false, 1);
        p.push(PickerEntry::dir("north/".into(), "north".into()));
        for (i, station) in ["SOUTH", "NORTH"].into_iter().enumerate() {
            let name = format!("REC{i}.cfg");
            let config = config(station, "RELAY", "LINE 4", "TRIP");
            p.push(PickerEntry::recording(name.clone(), name.into(), Ok(config)));
        }
        assert_eq!(p.filtered, [2]);
        for (query, found) in [("north", vec![0, 2]), ("line4", vec![1, 2]), ("south trip", vec![1])] {
            p.query = query.into();
            p.refilter();
            assert_eq!(p.filtered, found, "{query}");
        }
    }

    /// Goal: under 50 ms per key. Measure with
    /// `cargo test --release -p sprcmtrd-core -- --ignored speed`.
    #[test]
    #[ignore = "depends on the machine, only for release builds"]
    fn speed_of_a_key_with_10_000_recordings() {
        let mut p = Picker::new(PathBuf::from("/"), String::new(), true, false, 1);
        for i in 0..10_000 {
            let mut config = config(&format!("SUBSTATION {i}"), "RELAY 21", "LINE 4", "TRIP_A");
            let (analog, binary) = (config.analog[0].clone(), config.binary[0].clone());
            for k in 0..60 {
                config.analog.push(crate::comtrade::AnalogInfo {
                    id: format!("ANALOG_{k}"),
                    ..analog.clone()
                });
                config.binary.push(crate::comtrade::BinaryInfo {
                    id: format!("STATUS_{k}"),
                    ..binary.clone()
                });
            }
            let name = format!("2026/10/REC{i:05}.cfg");
            p.push(PickerEntry::recording(name.clone(), name.into(), Ok(config)));
        }
        for query in [
            "s",
            "substation 99",
            "line4 2026-10 trip",
            "sustation nothing",
            "channel:status_59",
        ] {
            p.query = query.into();
            let start = std::time::Instant::now();
            p.refilter();
            let time = start.elapsed();
            assert!(time.as_millis() < 50, "{query}: {time:?}");
        }
    }
}
