//! Work in the background: loading a recording and scanning a directory.
//! Each runs in a thread, sends its results and wakes the window. A newer
//! request replaces a running one.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui;
use sprcmtrd_core::Comtrade;
use sprcmtrd_core::view::{PickerEntry, picker};

/// A result of the work in the background.
pub enum Message {
    /// A recording, or why it can't be loaded.
    Loaded(PathBuf, Result<Box<Comtrade>, String>),
    /// A directory scan found an entry.
    Entry(u64, PickerEntry),
    /// A directory scan ended, with the error that stopped it.
    ScanDone(u64, Option<String>),
}

/// Starts the work and receives its results.
pub struct Loader {
    ctx: egui::Context,
    tx: Sender<Sent>,
    rx: Receiver<Sent>,
    loads: u64,
    /// Number of the current scan; older ones stop.
    scan: Arc<AtomicU64>,
}

/// A message, with the number of the load it is from.
enum Sent {
    Load(u64, PathBuf, Result<Box<Comtrade>, String>),
    Scan(Message),
}

impl Loader {
    /// Wakes the window of `ctx`.
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        Self {
            ctx,
            tx,
            rx,
            loads: 0,
            scan: Arc::default(),
        }
    }

    /// Loads the recording `path`.
    pub fn load(&mut self, path: &Path) {
        self.loads += 1;
        let (number, tx, ctx, path) = (self.loads, self.tx.clone(), self.ctx.clone(), path.to_path_buf());
        std::thread::spawn(move || {
            let result = Comtrade::open(&path).map(Box::new).map_err(|e| e.to_string());
            let _ = tx.send(Sent::Load(number, path, result));
            ctx.request_repaint();
        });
    }

    /// Scans `dir` and returns the number of the scan.
    pub fn scan(&mut self, dir: &Path, recursive: bool, valid_only: bool) -> u64 {
        let number = self.stop_scan();
        let current = Arc::clone(&self.scan);
        let (tx, ctx, dir) = (self.tx.clone(), self.ctx.clone(), dir.to_path_buf());
        std::thread::spawn(move || {
            let stop = || current.load(Ordering::Relaxed) != number;
            let result = picker::scan(&dir, recursive, valid_only, &stop, &mut |entry| {
                let sent = tx.send(Sent::Scan(Message::Entry(number, entry)));
                ctx.request_repaint();
                match sent {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(_) => ControlFlow::Break(()),
                }
            });
            let error = result.err().map(|e| e.to_string());
            let _ = tx.send(Sent::Scan(Message::ScanDone(number, error)));
            ctx.request_repaint();
        });
        number
    }

    /// Stops a running scan. Returns the number of the next one.
    pub fn stop_scan(&mut self) -> u64 {
        self.scan.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// What has arrived, without the results of replaced requests.
    pub fn receive(&mut self) -> Vec<Message> {
        let scan = self.scan.load(Ordering::Relaxed);
        self.rx
            .try_iter()
            .filter_map(|sent| match sent {
                Sent::Load(number, path, result) => (number == self.loads).then_some(Message::Loaded(path, result)),
                Sent::Scan(m @ (Message::Entry(n, _) | Message::ScanDone(n, _))) => (n == scan).then_some(m),
                Sent::Scan(Message::Loaded(..)) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn data(file: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../sprcmtrd/tests/data")
            .join(file)
    }

    /// Receives until `done`.
    fn wait(loader: &mut Loader, done: impl Fn(&[Message]) -> bool) -> Vec<Message> {
        let start = Instant::now();
        let mut all = Vec::new();
        while !done(&all) {
            assert!(start.elapsed() < Duration::from_secs(20), "nothing arrived");
            all.extend(loader.receive());
            std::thread::sleep(Duration::from_millis(2));
        }
        all
    }

    #[test]
    fn a_newer_load_replaces_a_running_one() {
        let mut loader = Loader::new(egui::Context::default());
        loader.load(&data("fault_1999.cfg"));
        loader.load(&data("broken.cfg"));
        loader.load(&data("fault_2013.cfg"));
        let all = wait(&mut loader, |m| !m.is_empty());
        std::thread::sleep(Duration::from_millis(50));
        assert!(loader.receive().is_empty() && all.len() == 1);
        assert!(matches!(&all[0], Message::Loaded(path, Ok(_)) if path.ends_with("fault_2013.cfg")));
    }

    #[test]
    fn a_newer_scan_replaces_a_running_one() {
        let mut loader = Loader::new(egui::Context::default());
        let first = loader.scan(&data(""), true, false);
        let second = loader.scan(&data(""), false, true);
        let all = wait(&mut loader, |m| m.iter().any(|m| matches!(m, Message::ScanDone(..))));
        assert!(first != second);
        assert!(all.iter().all(|m| match m {
            Message::Entry(n, _) | Message::ScanDone(n, _) => *n == second,
            Message::Loaded(..) => false,
        }));
        assert!(all.len() > 2);
    }
}
