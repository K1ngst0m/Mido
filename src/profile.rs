//! Host data discovery and the launcher wire format. Each game chooses
//! its own campaign directory, migration policy and preference schema.
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

fn path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
}
pub fn launcher() -> Option<PathBuf> {
    path("RECOMPLAUNCHER_DATA")
}
pub fn data_root() -> Option<PathBuf> {
    if cfg!(windows) {
        path("APPDATA").or_else(|| path("LOCALAPPDATA"))
    } else if cfg!(target_os = "macos") {
        path("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        path("XDG_DATA_HOME")
            .filter(|p| p.is_absolute())
            .or_else(|| path("HOME").map(|home| home.join(".local/share")))
    }
}

pub fn read_settings<T: Default + std::str::FromStr>(data: &Path) -> crate::Result<T>
where
    T::Err: std::fmt::Display,
{
    let file = data.join("settings.toml");
    match std::fs::read_to_string(&file) {
        Ok(s) => s
            .parse()
            .map_err(|e| format!("{}: {e}", file.display()).into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

/// One protocol record per error, even for a multi-line parser diagnostic.
pub fn wrong_input(key: &str, err: impl std::fmt::Display) {
    if crate::support::diagnostics::enabled() {
        crate::support::stage(match key {
            "game" => "setup rejected game",
            "update" => "setup rejected update",
            "dlc" => "setup rejected DLC",
            "ds" => "setup rejected DS",
            "textures" => "setup rejected textures",
            "mod" => "setup rejected mod",
            "jp-donor" => "setup rejected donor",
            _ => "setup rejected input",
        });
    }
    println!(
        "wrong-input {key} {}",
        err.to_string().replace(['\n', '\r'], " ")
    );
}

pub fn pick_file(
    window: Option<&sdl3::video::Window>,
    all: &str,
    events: &mut sdl3::EventPump,
    name: &str,
    pattern: &str,
) -> crate::Result<Option<PathBuf>> {
    use sdl3::dialog::{show_open_file_dialog, DialogError, DialogFileFilter};
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let (tx, rx) = channel();
    let callback: sdl3::dialog::DialogCallback = Box::new(move |result, _| {
        let _ = tx.send(match result {
            Ok(paths) => Ok(paths.into_iter().find(|p| !p.as_os_str().is_empty())),
            Err(DialogError::Canceled) => Ok(None),
            Err(e) => Err(e.to_string()),
        });
    });
    if pattern.is_empty() {
        sdl3::dialog::show_open_folder_dialog(None::<PathBuf>, false, window, callback);
    } else {
        show_open_file_dialog(
            &[
                DialogFileFilter { name, pattern },
                DialogFileFilter {
                    name: all,
                    pattern: "*",
                },
            ],
            None::<PathBuf>,
            false,
            window,
            callback,
        )
        .map_err(|e| e.to_string())?;
    }
    loop {
        events.pump_events();
        match rx.recv_timeout(std::time::Duration::from_millis(25)) {
            Ok(result) => return Ok(result?),
            Err(RecvTimeoutError::Disconnected) => return Err("File picker disconnected".into()),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
