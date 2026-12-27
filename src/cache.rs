//! Disposable, non-executable derivatives. Callers supply verified inputs
//! and versioned generators. A cache entry is never a substitute for a game.
use crate::Result;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir};

pub enum Files {
    Cached(PathBuf),
    Temporary(TempDir),
}

impl Files {
    pub fn path(&self) -> &Path {
        match self {
            Self::Cached(dir) => dir,
            Self::Temporary(dir) => dir.path(),
        }
    }
}

/// Stable paths for packs whose files can be opened lazily throughout play.
/// Keep the generation and lock names constant across compatible upgrades.
pub fn load_or_build(
    root: &Path,
    generation: &str,
    lock_name: &str,
    verify_sources: impl FnOnce() -> Result<()>,
    restore: impl Fn(&Path) -> Result<()>,
    generate: impl Fn(&Path) -> Result<()>,
    owned: impl Fn(&Path) -> bool,
) -> Result<Files> {
    for name in [generation, lock_name] {
        if Path::new(name).file_name() != Some(name.as_ref()) {
            return Err("Invalid cache name".into());
        }
    }
    let cache = root.join("cache");
    let dir = cache.join(generation);
    if dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        verify_sources()?;
        if restore(&dir).is_ok() {
            log::info!("Reused {generation} cache");
            return Ok(Files::Cached(dir));
        }
    }
    let stage = match (|| -> Result<TempDir> {
        fs::create_dir_all(&cache)?;
        let t = tempfile::tempdir_in(&cache)?;
        generate(t.path())?;
        Ok(t)
    })() {
        Ok(t) => t,
        Err(e) if e.is::<std::io::Error>() => {
            log::warn!("Cache unavailable ({e}). Using temporary files.");
            let t = tempfile::tempdir()?;
            generate(t.path())?;
            return Ok(Files::Temporary(t));
        }
        Err(e) => return Err(e),
    };
    // Serialize publishers, never readers. Recheck after taking the lock.
    let publish = || -> Result<()> {
        let lock = fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(cache.join(lock_name))?;
        lock.try_lock()?;
        let old = tempfile::tempdir_in(&cache)?;
        let invalid = old.path().join("invalid");
        if let Ok(meta) = dir.symlink_metadata() {
            if !meta.is_dir() {
                return Err("Invalid cache directory".into());
            }
            if restore(&dir).is_ok() {
                return Ok(());
            }
            if !owned(&dir) && dir.read_dir()?.next().is_some() {
                return Err("Unrecognized cache directory".into());
            }
            fs::rename(&dir, &invalid)?;
        }
        if let Err(e) = fs::rename(stage.path(), &dir) {
            if invalid.exists() {
                let _ = fs::rename(invalid, &dir);
            }
            return Err(e.into());
        }
        log::info!("Built {generation} cache");
        Ok(())
    };
    if let Err(e) = publish() {
        log::warn!("Could not publish {generation} ({e}). Using temporary files.");
        return Ok(Files::Temporary(stage));
    }
    Ok(Files::Cached(dir))
}

/// One slot per logical resource. A changed input replaces only that slot.
/// Length delimiters distinguish ordered inputs, including empty fields.
pub struct Assets(PathBuf);
fn digest(inputs: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for input in inputs {
        hash.update((input.len() as u64).to_le_bytes());
        hash.update(input);
    }
    hash.finalize().into()
}
// Key the complete set of effective inputs with SHA-256. The local payload
// is disposable art, never executable. Use the same fast checksum as the
// texture decoder to detect truncated or corrupt output on each launch.
const HEADER: usize = 32 + 8;
fn checksum(bytes: &[u8]) -> [u8; 8] {
    zakuro_gpu::pack::texture_id(bytes).to_le_bytes()
}
impl Assets {
    pub fn new(data: &Path, title: u64) -> Self {
        Self(data.join("cache").join(format!("assets-{title:016x}")))
    }
    pub fn bytes(
        &self,
        name: &str,
        inputs: &[&[u8]],
        limit: usize,
        build: impl FnOnce() -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let path = self
            .0
            .join(format!("{:x}.bin", Sha256::digest(name.as_bytes())));
        let key = digest(inputs);
        let read = || -> Option<Vec<u8>> {
            let meta = path.symlink_metadata().ok()?;
            if !meta.is_file() || meta.len() > limit as u64 + HEADER as u64 {
                return None;
            }
            let mut file = fs::File::open(&path).ok()?;
            let mut header = [0; HEADER];
            file.read_exact(&mut header).ok()?;
            if header[..32] != key {
                return None;
            }
            let mut bytes = Vec::with_capacity(meta.len().saturating_sub(HEADER as u64) as usize);
            file.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
            (bytes.len() <= limit && checksum(&bytes) == header[32..]).then_some(bytes)
        };
        if let Some(bytes) = read() {
            log::debug!("Reused asset {name}");
            return Ok(bytes);
        }
        let bytes = build()?;
        if bytes.len() <= limit {
            let write = || -> std::io::Result<()> {
                fs::create_dir_all(&self.0)?;
                if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
                    return Err(std::io::Error::other("Invalid asset cache path"));
                }
                let mut f = NamedTempFile::new_in(&self.0)?;
                f.write_all(&key)?;
                f.write_all(&checksum(&bytes))?;
                f.write_all(&bytes)?;
                f.persist(path)?;
                Ok(())
            };
            if let Err(e) = write() {
                log::debug!("Cache write skipped for {name}: {e}")
            }
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_checks_effective_inputs_version_title_and_content() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = Assets::new(dir.path(), 1);
        let input: &[&[u8]] = &[b"v1", b"abc"];
        a.bytes("ui", input, 10, || Ok(vec![7]))?;
        assert_eq!(a.bytes("ui", input, 10, || panic!())?, [7]);
        let p = fs::read_dir(&a.0)?.next().unwrap()?.path();
        let mut damaged = fs::read(&p)?;
        damaged[HEADER] ^= 1;
        fs::write(&p, damaged)?;
        assert_eq!(a.bytes("ui", input, 10, || Ok(vec![6]))?, [6]);
        assert_eq!(a.bytes("ui", &[b"v1a", b"bc"], 10, || Ok(vec![8]))?, [8]);
        assert_eq!(
            Assets::new(dir.path(), 2).bytes("ui", input, 10, || Ok(vec![9]))?,
            [9]
        );
        assert_eq!(fs::read_dir(&a.0)?.count(), 1);
        fs::write(dir.path().join("file"), b"keep")?;
        assert_eq!(
            Assets::new(&dir.path().join("file"), 2).bytes("ui", input, 10, || Ok(vec![1]))?,
            [1]
        );
        Ok(())
    }
}
