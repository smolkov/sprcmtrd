//! The background scan of the file picker ([`crate::view::picker`]).

use std::ops::ControlFlow;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use tokio::sync::mpsc::UnboundedSender;

use super::event::Message;
use crate::view::picker;

/// Scans `dir` (see [`picker::scan`]), sending entries as they are found.
/// Stops early when `current` no longer equals `generation` (a newer scan
/// started or the picker closed).
pub(super) fn scan(
    dir: &Path,
    recursive: bool,
    valid_only: bool,
    generation: u64,
    current: &AtomicU64,
    tx: &UnboundedSender<Message>,
) {
    let stale = || current.load(Ordering::Relaxed) != generation;
    let result = picker::scan(dir, recursive, valid_only, &stale, &mut |entry| {
        if tx.send(Message::ScanEntry { generation, entry }).is_err() {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    let _ = tx.send(Message::ScanDone {
        generation,
        error: result.err().map(|e| e.to_string()),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_names(dir: &Path, recursive: bool, valid_only: bool, generation: u64, current: u64) -> Vec<String> {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        scan(dir, recursive, valid_only, generation, &AtomicU64::new(current), &tx);
        drop(tx);
        let mut names = Vec::new();
        while let Ok(msg) = rx.try_recv() {
            if let Message::ScanEntry { entry, .. } = msg {
                names.push(entry.name().to_owned());
            }
        }
        names
    }

    #[test]
    fn picker_scan_is_recursive_and_cancellable() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("top.cfg"), "").unwrap();
        std::fs::write(d.join("a/b/deep.cfg"), "").unwrap();

        let deep = Path::new("a").join("b").join("deep.cfg").display().to_string();
        assert_eq!(scan_names(d, true, false, 1, 1), ["a/", "top.cfg", deep.as_str()]);
        assert_eq!(scan_names(d, false, false, 1, 1), ["a/", "top.cfg"]);
        // A newer scan has started: nothing is sent.
        assert!(scan_names(d, true, false, 1, 2).is_empty());
    }

    #[test]
    fn picker_scan_valid_only_skips_broken_recordings() {
        let tmp = tempfile::tempdir().unwrap();
        let d = tmp.path();
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
        for f in ["broken.cfg", "fault_1999.cfg", "fault_1999.dat", "old_1991.cfg"] {
            std::fs::copy(data.join(f), d.join(f)).unwrap();
        }
        // old_1991.cfg parses but has no data file.
        assert_eq!(
            scan_names(d, false, false, 1, 1),
            ["broken.cfg", "fault_1999.cfg", "old_1991.cfg"]
        );
        assert_eq!(scan_names(d, false, true, 1, 1), ["fault_1999.cfg"]);
    }
}
