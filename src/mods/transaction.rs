//! A single update may change several indexes and settings. Under the game
//! session lock, keep the old files until the last fallible step succeeds.
//! Only small control files are copied. Large payloads live in immutable
//! generations and must have an ownership marker to be retired.
use crate::Result;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Default)]
#[must_use = "finish the batch after the last write or drop it to roll back"]
pub struct Batch {
    backups: Vec<(PathBuf, Option<NamedTempFile>)>,
    added: Vec<Generation>,
    retired: Vec<Generation>,
}

struct Generation {
    path: PathBuf,
    marker: &'static str,
    value: String,
}

impl Generation {
    fn remove(self) {
        if self.path.symlink_metadata().is_ok_and(|m| m.is_dir())
            && fs::read_to_string(self.path.join(self.marker))
                .ok()
                .as_ref()
                == Some(&self.value)
        {
            if let Err(err) = fs::remove_dir_all(&self.path) {
                log::warn!("Cannot retire {}: {err}", self.path.display());
            }
        }
    }
}

impl Batch {
    /// Call before each atomic replacement, including writes from settings
    /// code. Several operations may touch one index in the same batch.
    pub fn protect(&mut self, path: &Path) -> Result<()> {
        if self.backups.iter().any(|(p, _)| p == path) {
            return Ok(());
        }
        let backup = match path.symlink_metadata() {
            Ok(meta) if meta.is_file() => {
                let mut backup = NamedTempFile::new_in(path.parent().ok_or("Missing parent")?)?;
                let mut original = fs::File::open(path)?;
                io::copy(&mut original, backup.as_file_mut())?;
                backup.as_file().sync_all()?;
                Some(backup)
            }
            Ok(_) => return Err(format!("Expected a regular file: {}", path.display()).into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        self.backups.push((path.to_owned(), backup));
        Ok(())
    }

    /// Register only directories created by this batch, never an existing install.
    pub fn created(&mut self, path: PathBuf, marker: &'static str, value: String) {
        self.added.push(Generation {
            path,
            marker,
            value,
        });
    }

    pub fn retire(&mut self, path: PathBuf, marker: &'static str, value: String) {
        self.retired.push(Generation {
            path,
            marker,
            value,
        });
    }

    /// A later operation in the same batch can reselect an earlier generation.
    pub fn retain(&mut self, path: &Path) {
        self.retired.retain(|g| g.path != path);
    }

    pub fn finish(mut self) {
        self.backups.clear();
        self.added.clear();
        for g in self.retired.drain(..) {
            g.remove();
        }
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        let mut restored = true;
        for (path, backup) in self.backups.drain(..).rev() {
            match backup {
                Some(before) => {
                    if let Err(e) = before.persist(&path) {
                        restored = false;
                        let backup = e.file.keep().map(|(_, path)| path);
                        log::error!(
                            "Cannot restore {}: {}. Backup: {backup:?}",
                            path.display(),
                            e.error
                        );
                    }
                }
                None => {
                    if let Err(e) = fs::remove_file(&path) {
                        if e.kind() != io::ErrorKind::NotFound {
                            log::error!("Cannot undo {}: {e}", path.display());
                            restored = false;
                        }
                    }
                }
            }
        }
        // Preserve both generations if an external change blocked recovery.
        if restored {
            for g in self.added.drain(..) {
                g.remove();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_setup_undoes_multiple_updates_but_not_manual_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("index");
        let new = root.path().join("receipt");
        let pack = root.path().join("generation");
        let old = root.path().join("old");
        let manual = root.path().join("other");
        for p in [&pack, &old, &manual] {
            fs::create_dir(p)?;
        }
        fs::write(pack.join("owner"), "pack")?;
        fs::write(old.join("owner"), "old")?;
        fs::write(&file, b"original")?;
        {
            let mut b = Batch::default();
            for version in ["first", "second"] {
                b.protect(&file)?;
                fs::write(&file, version)?;
            }
            b.protect(&new)?;
            fs::write(&new, "partial")?;
            b.created(pack.clone(), "owner", "pack".into());
            b.retire(old.clone(), "owner", "old".into());
            assert!(b.protect(&manual).is_err());
        }
        assert_eq!(fs::read(&file)?, b"original");
        assert!(!new.exists() && !pack.exists() && old.is_dir());
        let mut b = Batch::default();
        b.protect(&file)?;
        fs::write(&file, "final")?;
        b.retire(old.clone(), "owner", "old".into());
        b.retire(manual.clone(), "owner", "old".into());
        b.finish();
        assert!(manual.is_dir() && !old.exists());
        assert_eq!(fs::read(&file)?, b"final");
        Ok(())
    }
}
