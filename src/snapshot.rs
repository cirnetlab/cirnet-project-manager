//! Caller-retained, integrity-checked project snapshots.

use crate::{
    Error, ImportedProject, ProjectSession, Result,
    format::{
        Digest, Limits, ProjectPath, hash_reader, storage::FilePublicationOutcome,
        transaction::DurabilityStatus,
    },
};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Seek, SeekFrom},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

/// A retained package and its exact archive revision. Retention is owned by the caller.
#[derive(Clone, Debug)]
pub struct ProjectSnapshot {
    path: PathBuf,
    revision: Digest,
    limits: Limits,
}

/// The retained snapshot and its publication outcome.
pub struct CapturedSnapshot {
    pub snapshot: ProjectSnapshot,
    /// Exact source working manifest revision prior to canonical package serialization.
    pub source_manifest_revision: Digest,
    pub publication: FilePublicationOutcome,
}

impl ProjectSession {
    /// Capture a coherent project in a new caller-owned `.cirpkg` file.
    /// Keep the file and returned digest for as long as the revision must be restorable.
    pub fn capture_snapshot(&self, path: impl AsRef<Path>) -> Result<CapturedSnapshot> {
        let requested = snapshot_path(path.as_ref())?;
        let name = requested
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| crate::format::Error::Path(requested.display().to_string()))?;
        let name = ProjectPath::new(name)?;
        if name.extension() != Some("cirpkg") {
            return Err(crate::format::Error::Path(name.to_string()).into());
        }
        let parent = requested
            .parent()
            .expect("absolute snapshot has a filename");
        if !snapshot_metadata(parent)?.is_dir() {
            return Err(crate::format::Error::Path(parent.display().to_string()).into());
        }
        let parent = fs::canonicalize(parent).map_err(|source| Error::Io {
            operation: "resolve snapshot directory",
            source,
        })?;
        let path = parent.join(name.as_path());
        let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(|source| Error::Io {
            operation: "stage project snapshot",
            source,
        })?;
        self.write_snapshot_archive(staged.as_file_mut())?;
        staged.as_file().sync_all().map_err(|source| Error::Io {
            operation: "sync staged snapshot",
            source,
        })?;
        rewind(staged.as_file_mut())?;
        let (_, revision) = hash_reader(staged.as_file_mut(), self.limits().max_archive_bytes)?;
        staged
            .into_temp_path()
            .persist_noclobber(&path)
            .map_err(|error| {
                if error.error.kind() == ErrorKind::AlreadyExists {
                    crate::format::Error::Conflict(path.display().to_string()).into()
                } else {
                    Error::Io {
                        operation: "publish project snapshot",
                        source: error.error,
                    }
                }
            })?;
        Ok(CapturedSnapshot {
            snapshot: ProjectSnapshot {
                path,
                revision,
                limits: *self.limits(),
            },
            source_manifest_revision: self.content_revision().clone(),
            publication: snapshot_durability(&parent),
        })
    }
}

impl ProjectSnapshot {
    /// Reopen a snapshot using the archive revision recorded at capture.
    pub fn open(path: impl AsRef<Path>, revision: Digest, limits: Limits) -> Result<Self> {
        let path = snapshot_path(path.as_ref())?;
        check_revision(open_archive(&path)?, &revision, &limits)?;
        Ok(Self {
            path,
            revision,
            limits,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// SHA-256 of the whole retained package, distinct from session and resource revisions.
    pub fn revision(&self) -> &Digest {
        &self.revision
    }

    /// Verify and restore the retained bytes to a new working directory.
    /// The scratch parent must be controlled by the caller. Existing destinations are preserved.
    pub fn restore(
        &self,
        destination: impl AsRef<Path>,
        scratch_parent: impl AsRef<Path>,
    ) -> Result<ImportedProject> {
        let scratch_parent = scratch_parent.as_ref();
        let mut input =
            open_archive(&self.path)?.take(self.limits.max_archive_bytes.saturating_add(1));
        let mut copy = tempfile::tempfile_in(scratch_parent).map_err(|source| Error::Io {
            operation: "create snapshot verification scratch",
            source,
        })?;
        std::io::copy(&mut input, &mut copy).map_err(|source| Error::Io {
            operation: "stage retained snapshot",
            source,
        })?;
        rewind(&mut copy)?;
        check_revision(&mut copy, &self.revision, &self.limits)?;
        rewind(&mut copy)?;
        let mut prepared = ProjectSession::verify_import(copy, scratch_parent, self.limits)?;
        Ok(prepared.publish(destination, |_| ControlFlow::Continue(()))?)
    }
}

fn check_revision(input: impl Read, expected: &Digest, limits: &Limits) -> Result<()> {
    let (_, actual) = hash_reader(input, limits.max_archive_bytes)?;
    if &actual != expected {
        return Err(crate::format::Error::Integrity("retained snapshot revision".into()).into());
    }
    Ok(())
}

fn snapshot_path(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(|source| Error::Io {
        operation: "resolve snapshot path",
        source,
    })
}

fn open_archive(path: &Path) -> Result<File> {
    let open_error = |source| Error::Io {
        operation: "open retained snapshot",
        source,
    };
    if !snapshot_metadata(path)?.is_file() {
        return Err(crate::format::Error::Path(path.display().to_string()).into());
    }
    let file = File::open(path).map_err(open_error)?;
    if !file.metadata().map_err(open_error)?.is_file() {
        return Err(crate::format::Error::Path(path.display().to_string()).into());
    }
    Ok(file)
}

fn snapshot_metadata(path: &Path) -> Result<fs::Metadata> {
    let metadata = fs::symlink_metadata(path).map_err(|source| Error::Io {
        operation: "check snapshot path",
        source,
    })?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x0400 != 0 {
            return Err(crate::format::Error::Path(path.display().to_string()).into());
        }
    }
    Ok(metadata)
}

fn snapshot_durability(parent: &Path) -> FilePublicationOutcome {
    #[cfg(unix)]
    let (durability, warning) = match File::open(parent).and_then(|directory| directory.sync_all())
    {
        Ok(()) => (DurabilityStatus::Confirmed, None),
        Err(source) => (
            DurabilityStatus::Uncertain,
            Some(crate::format::Error::Durability {
                context: parent.display().to_string(),
                source,
            }),
        ),
    };
    #[cfg(not(unix))]
    let (durability, warning) = {
        let _ = parent;
        (DurabilityStatus::PlatformLimited, None)
    };
    FilePublicationOutcome {
        durability,
        warning,
    }
}

fn rewind(file: &mut File) -> Result<()> {
    file.seek(SeekFrom::Start(0)).map_err(|source| Error::Io {
        operation: "rewind retained snapshot",
        source,
    })?;
    Ok(())
}
