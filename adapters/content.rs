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

/// Confirm before forgetting an existing local selection. The running
/// guest keeps its open archive until a new session starts.
pub enum Action {
    Cancel,
    Choose,
    Forget,
}
pub fn action(
    window: &sdl3::video::Window,
    name: &str,
    current: Option<&Path>,
) -> mido::Result<Action> {
    use sdl3::messagebox::*;
    let Some(path) = current else {
        return Ok(Action::Choose);
    };
    let buttons = [
        ButtonData {
            flags: MessageBoxButtonFlag::ESCAPEKEY_DEFAULT,
            button_id: 0,
            text: "Cancel",
        },
        ButtonData {
            flags: MessageBoxButtonFlag::RETURNKEY_DEFAULT,
            button_id: 1,
            text: "Replace",
        },
        ButtonData {
            flags: MessageBoxButtonFlag::empty(),
            button_id: 2,
            text: "Remove",
        },
    ];
    Ok(match show_message_box(MessageBoxFlag::INFORMATION,&buttons,name,&format!("{}\nChanges apply on the next launch. Removing this selection keeps the original file.",path.display()),Some(window),None)?{
        ClickedButton::CustomButton(b) if b.button_id==1=>Action::Choose,
        ClickedButton::CustomButton(b) if b.button_id==2=>Action::Forget,
        _=>Action::Cancel
    })
}
