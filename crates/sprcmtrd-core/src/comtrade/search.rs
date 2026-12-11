//! Searching directories for recordings, by name and by content.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use regex::Regex;

use super::discover::{self, Visit};
use super::{Comtrade, Config, DateTime, RecordingPath};
use crate::error::Result;

/// Which recordings a [`search`] finds. The content filters (station, time,
/// duration) need the configuration, so recordings that fail to parse are
/// left out when one of them is set.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    /// Regular expression on the file name.
    pub name: Option<Regex>,
    /// Regular expression on the station name.
    pub station: Option<Regex>,
    /// Earliest start time.
    pub since: Option<DateTime>,
    /// Latest start time.
    pub until: Option<DateTime>,
    /// Shortest duration in s; recordings without a known duration are left out.
    pub min_duration: Option<f64>,
    /// Longest duration in s; recordings without a known duration are left out.
    pub max_duration: Option<f64>,
    /// Only recordings that load completely (configuration and data).
    pub valid: bool,
}

impl Filters {
    /// Whether a filter on the configuration's content is set.
    pub fn by_content(&self) -> bool {
        self.station.is_some()
            || self.since.is_some()
            || self.until.is_some()
            || self.min_duration.is_some()
            || self.max_duration.is_some()
    }

    /// Whether the configuration `c` passes the content filters.
    fn matches(&self, c: &Config) -> bool {
        let duration = c.duration();
        self.station.as_ref().is_none_or(|re| re.is_match(&c.station_name))
            && self.since.is_none_or(|t| c.start_time >= t)
            && self.until.is_none_or(|t| c.start_time <= t)
            && self.min_duration.is_none_or(|d| duration.is_some_and(|x| x >= d))
            && self.max_duration.is_none_or(|d| duration.is_some_and(|x| x <= d))
    }

    /// Whether the recording `rec` with the configuration `config` passes
    /// all filters but the one on the name.
    fn accept(&self, rec: &RecordingPath, config: &std::result::Result<Config, String>) -> bool {
        if self.by_content() && !config.as_ref().is_ok_and(|c| self.matches(c)) {
            return false;
        }
        // A parsable configuration is not enough: the data must load too, so
        // the recording can be opened.
        !self.valid || (config.is_ok() && Comtrade::open_recording(rec).is_ok())
    }
}

/// A recording found by [`search`].
#[derive(Debug, Clone)]
pub struct Entry {
    /// Path of the main file relative to the directory searched.
    pub name: String,
    /// The files of the recording.
    pub rec: RecordingPath,
    /// Its configuration, or why it can't be read.
    pub config: std::result::Result<Config, String>,
    /// Size of the data file in bytes.
    pub size: Option<u64>,
}

/// Something found by [`search`].
#[derive(Debug, Clone)]
pub enum Found {
    /// A directory is being searched.
    Dir(PathBuf),
    /// A recording.
    Recording(Box<Entry>),
}

/// Searches `dir` (and its subdirectories when `recursive`) for recordings
/// that pass `filters`, and calls `f` for each and for every directory
/// entered. Returning [`ControlFlow::Break`] from `f` stops the search, and
/// so does `stop`, asked before each recording is read.
///
/// Reads the configuration of each recording, so it can take long: run it
/// where it doesn't block the interface.
pub fn search(
    dir: &Path,
    recursive: bool,
    filters: &Filters,
    stop: &dyn Fn() -> bool,
    f: &mut dyn FnMut(Found) -> ControlFlow<()>,
) -> Result<ControlFlow<()>> {
    discover::walk(dir, recursive, &mut |visit| match visit {
        _ if stop() => ControlFlow::Break(()),
        Visit::Dir(d) => f(Found::Dir(d.to_path_buf())),
        Visit::Recording(rec) => {
            if filters.name.as_ref().is_some_and(|re| !re.is_match(&rec.name())) {
                return ControlFlow::Continue(());
            }
            let config = Comtrade::config_of(&rec).map_err(|e| e.to_string());
            if !filters.accept(&rec, &config) {
                return ControlFlow::Continue(());
            }
            let main = rec.main_file();
            f(Found::Recording(Box::new(Entry {
                name: main.strip_prefix(dir).unwrap_or(main).display().to_string(),
                config,
                size: rec.data_size(),
                rec,
            })))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(filters: &Filters) -> Vec<String> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sprcmtrd/tests/data");
        let mut names = Vec::new();
        let flow = search(&dir, false, filters, &|| false, &mut |found| {
            if let Found::Recording(entry) = found {
                names.push(entry.name);
            }
            ControlFlow::Continue(())
        });
        assert!(flow.unwrap().is_continue());
        names.sort();
        names
    }

    #[test]
    fn filters_by_name() {
        let filters = Filters {
            name: Some(Regex::new("^fault").unwrap()),
            ..Filters::default()
        };
        assert_eq!(
            names(&filters),
            ["fault_1999.cfg", "fault_2013.cfg", "fault_2013_uppercase.cfg"]
        );
    }

    #[test]
    fn filters_by_content() {
        let all = names(&Filters::default());
        assert!(all.contains(&"broken.cfg".to_owned()));
        let valid = names(&Filters {
            valid: true,
            ..Filters::default()
        });
        assert!(valid.len() < all.len() && !valid.contains(&"broken.cfg".to_owned()));
        let long = names(&Filters {
            min_duration: Some(3.0),
            ..Filters::default()
        });
        assert!(long.contains(&"reclose_1999_ascii.cfg".to_owned()));
        assert!(!long.contains(&"broken.cfg".to_owned()));
    }

    #[test]
    fn stops_when_told() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sprcmtrd/tests/data");
        let mut calls = 0;
        let flow = search(&dir, true, &Filters::default(), &|| false, &mut |_| {
            calls += 1;
            ControlFlow::Break(())
        });
        assert!(flow.unwrap().is_break());
        assert_eq!(calls, 1);
    }
}
