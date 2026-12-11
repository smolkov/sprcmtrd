//! `convert` command: writes a recording as another revision, data format or
//! file layout (`.cfg` + `.dat` or combined `.cff`).

use super::usage;
use crate::term::outln;
use std::path::Path;

use anyhow::anyhow;

use crate::args::{ConvertArgs, FormatArg, RevisionArg};
use crate::comtrade::save::{self, SaveError, Saved};
use crate::comtrade::{Comtrade, DataFormat, Revision};
use crate::context::Context;
use crate::format::bytes;

impl From<FormatArg> for DataFormat {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Ascii => Self::Ascii,
            FormatArg::Binary => Self::Binary,
            FormatArg::Binary32 => Self::Binary32,
            FormatArg::Float32 => Self::Float32,
        }
    }
}

impl From<RevisionArg> for Revision {
    fn from(r: RevisionArg) -> Self {
        match r {
            RevisionArg::Rev1991 => Self::Rev1991,
            RevisionArg::Rev1999 => Self::Rev1999,
            RevisionArg::Rev2013 => Self::Rev2013,
        }
    }
}

impl ConvertArgs {
    /// Runs the `convert` command. `format` and `rev` default to the source's,
    /// except that revision 2013 is chosen when the format or a `.cff` output
    /// needs it. Existing files are only replaced with `force`, and never the
    /// source recording itself.
    pub fn run(self, _ctx: &Context) -> anyhow::Result<()> {
        let Self {
            file,
            output,
            format,
            rev,
            force,
        } = self;
        let src = Comtrade::open(&file)?;
        let saved = save(
            &src,
            &src,
            &output,
            format.map(DataFormat::from),
            rev.map(Revision::from),
            force,
        )?;
        outln!(
            "{} ({} {}) -> {} ({} {})",
            file.display(),
            src.config.revision,
            src.config.data_format,
            output.display(),
            saved.revision,
            saved.format
        )?;
        print(&saved)?;
        Ok(())
    }
}

/// Writes a recording, see [`save::save`], with errors that name the option
/// to change.
pub fn save(
    source: &Comtrade,
    rec: &Comtrade,
    output: &Path,
    format: Option<DataFormat>,
    rev: Option<Revision>,
    force: bool,
) -> anyhow::Result<Saved> {
    save::save(source, rec, output, format, rev, force).map_err(|e| match e {
        // The options asked for a target that can't hold the recording.
        SaveError::CffRevision(_) | SaveError::Target(_) => usage(e.to_string()),
        SaveError::Exists(_) => anyhow!("{e} (use --force to overwrite)"),
        // As itself, for the exit code.
        SaveError::Encode(e) => e.into(),
        e => e.into(),
    })
}

/// Prints the files, notes and read-back result of `saved` as indented lines.
pub fn print(saved: &Saved) -> std::io::Result<()> {
    for (path, size) in &saved.files {
        outln!("  wrote {}  {}", path.display(), bytes(*size as u64))?;
    }
    for note in &saved.notes {
        outln!("  note: {note}")?;
    }
    outln!(
        "  read back: {} samples, {} analog, {} binary channels",
        saved.back.len(),
        saved.back.analog_channels().len(),
        saved.back.binary_channels().len()
    )
}
