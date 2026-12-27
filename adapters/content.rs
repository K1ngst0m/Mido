//! Local choices for optional files. Keep Dagda's existing TOML format.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
#[derive(Serialize, Deserialize)]
struct Choice {
    path: PathBuf,
}

pub fn local_session(interactive: bool) -> bool {
    interactive && mido::profile::launcher().is_none() && std::env::var_os("RL_SESSION").is_none()
}
pub fn read(data: &Path, key: &str) -> mido::Result<Option<PathBuf>> {
    match fs::read_to_string(data.join(key)) {
        Ok(text) => Ok(Some(toml::from_str::<Choice>(&text)?.path)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub fn remember(data: &Path, key: &str, path: Option<&Path>) -> mido::Result<()> {
    let file = data.join(key);
    if let Some(path) = path {
        let value = Choice {
            path: std::path::absolute(path)?,
        };
        mido::mods::transaction::stage_text(data, &toml::to_string(&value)?)?.persist(file)?;
    } else if let Err(e) = fs::remove_file(file) {
        if e.kind() != ErrorKind::NotFound {
            return Err(e.into());
        }
    }
    Ok(())
}

#[test]
fn local_choice_can_be_replaced_and_removed() -> mido::Result<()> {
    let tmp = tempfile::tempdir()?;
    let key = "dlc.toml";
    let data = tmp.path();
    for s in ["Initial file.cia", "Replacement.cia"] {
        let path = data.join(s);
        remember(data, key, Some(&path))?;
        assert_eq!(read(data, key)?, Some(path));
    }
    remember(data, key, None)?;
    remember(data, key, None)?;
    assert_eq!(read(data, key)?, None);
    Ok(())
}

/// Empty optional placeholders from the launcher have the same meaning as omitted inputs.
pub fn omitted(path: &Path) -> bool {
    path.as_os_str().is_empty() && !local_session(true)
}
