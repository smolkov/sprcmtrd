//! `list` command: recordings in a directory.

use std::io::{IsTerminal, Write};
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Context as _;
use regex::{Regex, RegexBuilder};

use crate::args::{ListArgs, SortKey};
use crate::comtrade::search::{self, Entry, Filters, Found};
use crate::context::Context;
use crate::format::{bytes, rate, table, time};
use crate::term::{self, LiveTable, Spinner};

/// Compiles the regular expression of the option `option`, if given.
fn regex(pattern: Option<&str>, option: &str, case_insensitive: bool) -> anyhow::Result<Option<Regex>> {
    pattern
        .map(|p| RegexBuilder::new(p).case_insensitive(case_insensitive).build())
        .transpose()
        .with_context(|| format!("invalid {option} regular expression"))
}

const HEADERS: [&str; 11] = [
    "file", "station", "rev", "format", "start", "duration", "rate", "#A", "#D", "size", "error",
];

/// Index of the error column.
const ERROR: usize = HEADERS.len() - 1;

/// Widths of the columns after the file name in rows printed as they are
/// found (station … size); the file column takes 18 to 48 characters.
const LIVE_WIDTHS: [usize; 9] = [12, 4, 8, 19, 8, 8, 3, 3, 8];

impl ListArgs {
    /// Runs the `list` command.
    pub fn run(self, _ctx: &Context) -> anyhow::Result<()> {
        let filters = Filters {
            name: regex(self.filter.as_deref(), "--filter", false)?,
            station: regex(self.station.as_deref(), "--station", true)?,
            since: self.since,
            until: self.until,
            min_duration: self.min_duration,
            max_duration: self.max_duration,
            valid: self.valid,
        };
        list(&self.dir, !self.no_recursive, filters, self.sort)
    }
}

/// Lists the recordings in `dir` (and its subdirectories when `recursive`)
/// that pass `filters`.
///
/// The search runs on its own thread. In a terminal without `sort`, rows are
/// printed as they are found; otherwise they are sorted (by start time when
/// `sort` is `None`) and printed as one table at the end. While searching, a
/// spinner is shown on stderr when it is a terminal.
fn list(dir: &Path, recursive: bool, filters: Filters, sort: Option<SortKey>) -> anyhow::Result<()> {
    let what = if filters.by_content() || filters.name.is_some() {
        "COMTRADE recordings matching the filters"
    } else if filters.valid {
        "valid COMTRADE recordings"
    } else {
        "COMTRADE recordings"
    };
    let live = sort.is_none() && std::io::stdout().is_terminal();
    let table_live = LiveTable::new(&LIVE_WIDTHS, 18..=48, term::terminal_width());
    let mut spinner = Spinner::stderr();
    let mut found = 0;
    let mut current = String::from(".");

    let (tx, rx) = mpsc::channel();
    let searching = {
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            // Stopping early only happens when nobody is listening any more.
            search::search(
                &dir,
                recursive,
                &filters,
                &|| false,
                &mut |found| match tx.send(found) {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(_) => ControlFlow::Break(()),
                },
            )
        })
    };

    let mut rows = Vec::new();
    let mut out = std::io::stdout().lock();
    loop {
        // A printed row cleared the spinner; draw it again right away.
        let mut redraw = false;
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(Found::Dir(d)) => {
                current = d.strip_prefix(dir).unwrap_or(&d).display().to_string();
                if current.is_empty() {
                    current = ".".into();
                }
            }
            Ok(Found::Recording(row)) if live => {
                spinner.clear();
                if found == 0 {
                    // Errors follow the file name, the error column is not used.
                    writeln!(out, "{}", table_live.row(&HEADERS[..ERROR]))?;
                }
                writeln!(out, "{}", live_line(&table_live, &row_cells(&row, true)))?;
                out.flush()?;
                found += 1;
                redraw = true;
            }
            Ok(Found::Recording(row)) => {
                rows.push(*row);
                found += 1;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        spinner.set(format!("searching · {found} found · {current}"));
        if redraw {
            spinner.draw();
        } else {
            // Also when messages keep arriving faster than the timeout above.
            spinner.tick();
        }
    }
    spinner.clear();
    let _ = searching.join().expect("search thread panicked")?;

    if found == 0 {
        eprintln!("no {what} found in {}", dir.display());
        return Ok(());
    }
    if live {
        return Ok(());
    }

    match sort.unwrap_or(SortKey::Time) {
        SortKey::Name => rows.sort_by(|a, b| a.name.cmp(&b.name)),
        SortKey::Size => rows.sort_by_key(|r| std::cmp::Reverse(r.size)),
        SortKey::Time => rows.sort_by(|a, b| {
            let key = |r: &Entry| r.config.as_ref().ok().map(|c| c.start_time);
            // Recordings that failed to parse go last.
            match (key(a), key(b)) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.name.cmp(&b.name),
            }
        }),
    }
    let table_rows: Vec<Vec<String>> = rows.iter().map(|r| row_cells(r, false)).collect();
    write!(out, "{}", table(&HEADERS, &table_rows))?;
    Ok(())
}

/// Table cells of `r`. A missing data file is marked after the file name, or
/// for `live` rows (narrow file column) in the size or error cell.
fn row_cells(r: &Entry, live: bool) -> Vec<String> {
    let no_data = !r.rec.has_data();
    let marker = if no_data && !live { " (!no data)" } else { "" };
    let size = match r.size {
        Some(n) => bytes(n),
        None if no_data && live => "no data".into(),
        None => "-".into(),
    };
    match &r.config {
        Ok(c) => vec![
            format!("{}{marker}", r.name),
            c.station_name.clone(),
            c.revision.to_string(),
            c.data_format.to_string(),
            c.start_time.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            c.duration().map_or_else(|| "-".into(), |d| time(d, d)),
            c.sample_rates
                .first()
                .filter(|r| r.rate > 0.0)
                .map_or_else(|| "-".into(), |r| rate(r.rate)),
            c.analog.len().to_string(),
            c.binary.len().to_string(),
            size,
            String::new(),
        ],
        Err(e) => {
            let mut cells = vec![format!("{}{marker}", r.name)];
            cells.extend(std::iter::repeat_n("-".to_owned(), ERROR - 2));
            cells.push(size);
            cells.push(if no_data && live {
                format!("no data · {e}")
            } else {
                e.clone()
            });
            cells
        }
    }
}

/// A live row of `cells`. A recording that failed to parse shows its error
/// right after the file name instead of empty columns; the full text is in
/// the sorted table.
fn live_line(table: &LiveTable, cells: &[String]) -> String {
    match cells.get(ERROR).filter(|e| !e.is_empty()) {
        Some(error) => table.row_with_text(&cells[0], error),
        None => table.row(&cells[..ERROR]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comtrade::{Comtrade, RecordingPath};

    #[test]
    fn live_lines_have_fixed_columns() {
        let row = |name: &str, error: &str, width: usize| {
            let mut cells = vec![name.to_owned()];
            cells.extend(
                [
                    "S",
                    "1999",
                    "BINARY32",
                    "2024-03-15 08:30:00",
                    "1.0 s",
                    "2 kHz",
                    "4",
                    "4",
                    "7.2 kB",
                ]
                .map(String::from),
            );
            cells.push(error.to_owned());
            live_line(&LiveTable::new(&LIVE_WIDTHS, 18..=48, Some(width)), &cells)
        };
        let short = row("a.cfg", "", 120);
        assert!(short.ends_with("7.2 kB"));
        assert!(short.contains("  1999  BINARY32  2024-03-15"));
        // A 110 column terminal shows the whole row.
        assert!(row("a.cfg", "", 110).ends_with("7.2 kB"));
        // Errors follow the file name and never make the line wrap.
        let broken = row("broken.cfg", &"bad ".repeat(40), 80);
        assert!(broken.starts_with("broken.cfg   "));
        assert!(broken.contains("  bad bad"));
        assert_eq!(broken.chars().count(), 80);
    }

    #[test]
    fn live_rows_mark_missing_data_outside_the_file_column() {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        let rec = RecordingPath::from_file(data.join("broken.cfg")).unwrap();
        let row = Entry {
            name: "broken.cfg".into(),
            config: Comtrade::config_of(&rec).map_err(|e| e.to_string()),
            size: rec.data_size(),
            rec,
        };
        assert_eq!(row_cells(&row, false)[0], "broken.cfg (!no data)");
        let live = row_cells(&row, true);
        assert_eq!(live[0], "broken.cfg");
        assert!(live[ERROR].starts_with("no data · cfg line 2"));
    }
}
