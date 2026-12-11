//! Writing a recording to disk: its files, without losing the source or
//! other files, read back to be sure.

use std::path::{Path, PathBuf};

use super::{Comtrade, DataFormat, Revision, write};
use crate::error::Error;

/// Why a recording wasn't saved.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// The output is neither a `.cfg` nor a `.cff`.
    #[error("output must end in .cfg or .cff: {}", .0.display())]
    Extension(PathBuf),
    /// A `.cff` can't have this revision.
    #[error("the combined .cff format needs revision 2013, not {0}")]
    CffRevision(Revision),
    /// The revision can't hold the data format.
    #[error("{0}")]
    Target(String),
    /// The recording can't be written in the target.
    #[error(transparent)]
    Encode(Error),
    /// The output would replace a file of the source recording.
    #[error("{} is part of the source recording; choose another output name", .0.display())]
    Source(PathBuf),
    /// The output exists already.
    #[error("{} already exists", list(.0))]
    Exists(Vec<PathBuf>),
    /// A file can't be written.
    #[error("writing {}", path.display())]
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// The written recording can't be opened.
    #[error("reading back the written recording")]
    ReadBack(#[source] Error),
    /// The written recording has another content.
    #[error("the written recording reads back with {read} samples instead of {written}")]
    Differs {
        /// Samples written.
        written: usize,
        /// Samples read back.
        read: usize,
    },
}

fn list(paths: &[PathBuf]) -> String {
    let names: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    names.join(", ")
}

/// A recording written by [`save`].
#[derive(Debug)]
pub struct Saved {
    /// Revision of the written recording.
    pub revision: Revision,
    /// Data format of the written recording.
    pub format: DataFormat,
    /// Files written with their sizes in bytes.
    pub files: Vec<(PathBuf, usize)>,
    /// Changes made to fit the target, see [`write::Encoded::notes`].
    pub notes: Vec<String>,
    /// The recording as read back from disk.
    pub back: Comtrade,
}

/// Writes `rec` to `output` (`NAME.cfg` with its siblings, or `NAME.cff`) in
/// `format` and `rev`, which default to the recording's (2013 when the format
/// or `.cff` needs it), and reads it back. `source` is the recording `rec`
/// was made from; its files are never overwritten, other existing files only
/// with `force`.
pub fn save(
    source: &Comtrade,
    rec: &Comtrade,
    output: &Path,
    format: Option<DataFormat>,
    rev: Option<Revision>,
    force: bool,
) -> Result<Saved, SaveError> {
    let ext = output
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    let combined = match ext.to_ascii_lowercase().as_str() {
        "cff" => true,
        "cfg" => false,
        _ => return Err(SaveError::Extension(output.to_path_buf())),
    };

    let format = format.unwrap_or(rec.config.data_format);
    let needs_2013 = combined || matches!(format, DataFormat::Binary32 | DataFormat::Float32);
    let revision = match rev {
        Some(r) => r,
        None if needs_2013 => Revision::Rev2013,
        None => rec.config.revision,
    };
    if combined && revision != Revision::Rev2013 {
        return Err(SaveError::CffRevision(revision));
    }
    write::check_target(revision, format).map_err(|e| match e {
        Error::Unsupported(message) => SaveError::Target(message),
        e => SaveError::Encode(e),
    })?;

    let encoded = write::encode(rec, revision, format).map_err(SaveError::Encode)?;
    let files: Vec<(PathBuf, Vec<u8>)> = if combined {
        let cff = encoded.cff(rec.info.as_deref(), rec.header.as_deref());
        vec![(output.to_path_buf(), cff)]
    } else {
        // Sibling files take the case of the given extension (NAME.CFG -> NAME.DAT).
        let sibling = |e: &str| {
            let e = if ext.chars().all(|c| c.is_ascii_uppercase()) {
                e.to_ascii_uppercase()
            } else {
                e.to_owned()
            };
            output.with_extension(e)
        };
        let mut files = vec![
            (output.to_path_buf(), encoded.cfg.clone().into_bytes()),
            (sibling("dat"), encoded.dat.clone()),
        ];
        for (e, text) in [("hdr", &rec.header), ("inf", &rec.info)] {
            if let Some(text) = text {
                files.push((sibling(e), text.clone().into_bytes()));
            }
        }
        files
    };

    check_outputs(source, &files, force)?;
    for (path, data) in &files {
        std::fs::write(path, data).map_err(|source| SaveError::Write {
            path: path.clone(),
            source,
        })?;
    }

    // Read the result back, so a recording that this program (or another
    // reader following the standard) can't open is never reported as done.
    let back = Comtrade::open(output).map_err(SaveError::ReadBack)?;
    if back.len() != rec.len()
        || back.analog_channels().len() != rec.analog_channels().len()
        || back.binary_channels().len() != rec.binary_channels().len()
    {
        return Err(SaveError::Differs {
            written: rec.len(),
            read: back.len(),
        });
    }
    Ok(Saved {
        revision,
        format,
        files: files.iter().map(|(p, d)| (p.clone(), d.len())).collect(),
        notes: encoded.notes,
        back,
    })
}

/// Refuses to write over the source recording, and over other existing
/// files unless `force`.
fn check_outputs(src: &Comtrade, files: &[(PathBuf, Vec<u8>)], force: bool) -> Result<(), SaveError> {
    let mut existing = Vec::new();
    for (path, _) in files.iter().filter(|(p, _)| p.exists()) {
        if src.path.as_ref().is_some_and(|p| p.contains(path)) {
            return Err(SaveError::Source(path.clone()));
        }
        existing.push(path.clone());
    }
    if !existing.is_empty() && !force {
        return Err(SaveError::Exists(existing));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Comtrade {
        Comtrade::open(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sprcmtrd/tests/data/fault_1999.cfg"
        ))
        .unwrap()
    }

    #[test]
    fn writes_all_files_once() {
        let dir = tempfile::tempdir().unwrap();
        let c = sample();
        let out = dir.path().join("COPY.CFG");
        let saved = save(&c, &c, &out, None, None, false).unwrap();
        let names: Vec<_> = saved
            .files
            .iter()
            .map(|(p, _)| p.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["COPY.CFG", "COPY.DAT", "COPY.HDR"]);
        assert_eq!(saved.back.len(), c.len());

        let e = save(&c, &c, &out, None, None, false).unwrap_err();
        assert!(matches!(&e, SaveError::Exists(files) if files.len() == 3), "{e}");
        assert!(save(&c, &c, &out, None, None, true).is_ok());
        // The copy is now the source: never replaced.
        let e = save(&saved.back, &c, &out, None, None, true).unwrap_err();
        assert!(matches!(e, SaveError::Source(p) if p == out));
    }

    #[test]
    fn refuses_impossible_targets() {
        let dir = tempfile::tempdir().unwrap();
        let c = sample();
        let save = |name: &str, format, rev| save(&c, &c, &dir.path().join(name), format, rev, false).unwrap_err();
        assert!(matches!(save("a.txt", None, None), SaveError::Extension(_)));
        let old = Some(Revision::Rev1999);
        assert!(matches!(
            save("a.cff", None, old),
            SaveError::CffRevision(Revision::Rev1999)
        ));
        assert!(matches!(
            save("a.cfg", Some(DataFormat::Float32), old),
            SaveError::Target(_)
        ));
        assert!(matches!(save("no/a.cfg", None, None), SaveError::Write { .. }));
    }
}
