//! Small, local startup reports. Record only known fields. Never serialize argv,
//! dynamic error messages, game data, or file paths supplied by the caller.
pub mod diagnostics;
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
static REPORT: OnceLock<Mutex<(File, usize)>> = OnceLock::new();
use crate::presenter::Renderer;
static RECOVERY: OnceLock<Renderer> = OnceLock::new();

/// A failed session may leave no error message if it died inside the driver.
/// Only switch on the next interactive launch, never by restarting live play.
fn recovery(report: &str) -> Option<Renderer> {
    if !report.lines().next()?.ends_with(" interactive=true") {
        return None;
    }
    let mut next = None;
    let mut vulnerable = false;
    for line in report.lines() {
        match line {
            "renderer=Shared" => {
                next = Some(Renderer::Upload);
                vulnerable = true;
            }
            "renderer=Upload" | "SDL upload" => {
                next = Some(Renderer::Software);
                vulnerable = true;
            }
            "renderer=Software" | "guest-renderer=software" => next = None,
            "startup complete" | "opening complete" => vulnerable = false,
            "opening after name" => vulnerable = true,
            "finished" | "interrupted" => return None,
            "failed: SDL texture unavailable"
            | "failed: GPU device lost"
            | "failed: Vulkan error"
            | "failed: GPU allocation" => return next,
            s if s.starts_with("failed:") => return None,
            _ => {}
        }
    }
    next.filter(|_| vulnerable)
}

pub(crate) fn initial_renderer() -> Renderer {
    RECOVERY.get().copied().unwrap_or(Renderer::Shared)
}

#[test]
fn abnormal_startup_and_opening_can_recover_on_the_next_launch() {
    let boot = "IV interactive=true\nrenderer=Shared\nfirst tick";
    assert_eq!(recovery(boot), Some(Renderer::Upload));
    let live = format!("{boot}\nstartup complete");
    let movie = format!("{live}\nopening after name");
    assert_eq!(recovery(&live), None);
    assert_eq!(recovery(&movie), Some(Renderer::Upload));
    assert_eq!(recovery(&format!("{movie}\nopening complete")), None);
    for end in [
        "finished",
        "interrupted",
        "failed: DLC rejected",
        "guest-renderer=software",
    ] {
        assert_eq!(recovery(&format!("{movie}\n{end}")), None);
    }
    assert_eq!(
        recovery(&format!("{live}\nfailed: GPU device lost")),
        Some(Renderer::Upload)
    );
    assert_eq!(
        recovery(&movie.replace("Shared", "Upload")),
        Some(Renderer::Software)
    );
    assert_eq!(recovery(&movie.replace("true", "false")), None);
}
const LIMIT: usize = 32 * 1024;

fn archive(dir: &Path, game: &str, log: &Path) -> PathBuf {
    // Launcher actions can only open folders in the game library. Keep
    // bundles in that game's local data, separate from cloud saves.
    crate::profile::launcher()
        .as_deref()
        .unwrap_or(dir)
        .join("diagnostics")
        .join(format!(
            "{game}-{}.zip",
            log.file_stem().unwrap().to_string_lossy()
        ))
}
fn root(game: &str) -> Option<PathBuf> {
    Some(
        crate::profile::data_root()?
            .join("Mido")
            .join("reports")
            .join(game),
    )
}
fn start(dir: &Path, interactive: bool, game: &str) -> Option<PathBuf> {
    fs::create_dir_all(dir).ok()?;
    let mut logs = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .map(|f| f.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("session-") && s.ends_with(".log"))
        })
        .collect::<Vec<_>>();
    logs.sort();
    // A signal or an abort can bypass the Rust panic hook. The OS releases
    // the lock when the process dies, including during SDL initialization.
    if let Some(last) = logs.last() {
        if let Ok(mut previous) = fs::OpenOptions::new().read(true).append(true).open(last) {
            if previous.try_lock().is_ok() {
                use std::io::Read;
                let mut report = String::new();
                if (&mut previous)
                    .take(LIMIT as u64)
                    .read_to_string(&mut report)
                    .is_ok()
                    && report.len() + 32 < LIMIT
                {
                    if let Some(mode) = recovery(&report).filter(|_| interactive) {
                        let _ = RECOVERY.set(mode);
                    }
                    if !report.lines().any(|line| {
                        line == "finished"
                            || line.starts_with("failed:")
                            || line.starts_with("panic")
                            || line == "interrupted"
                    }) {
                        let _ = writeln!(previous, "interrupted");
                        if report.lines().any(|l| l == "diagnostics active") {
                            let path = archive(dir, game, last);
                            if path.is_file() {
                                eprintln!("Interrupted diagnostic ZIP: {}", path.display());
                                if interactive {
                                    reveal(path.parent().unwrap());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for p in logs.iter().take(logs.len().saturating_sub(9)) {
        if let Ok(f) = File::open(p) {
            if f.try_lock().is_ok() {
                if fs::remove_file(p).is_ok() {
                    let _ = fs::remove_file(archive(dir, game, p));
                }
            }
        }
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis();
    let p = dir.join(format!("session-{now}-{}.log", std::process::id()));
    let f = File::create_new(&p).ok()?;
    f.try_lock().ok()?;
    REPORT.set(Mutex::new((f, 0))).ok()?;
    Some(p)
}
fn append(text: &str, terminal: bool) {
    diagnostics::record(text, terminal);
    if let Some(mut guard) = REPORT.get().and_then(|m| m.try_lock().ok()) {
        let (f, len) = &mut *guard;
        if *len + text.len() + 1 <= if terminal { LIMIT } else { LIMIT - 4096 } {
            let _ = writeln!(f, "{text}");
            *len += text.len() + 1;
        }
    }
}
pub(crate) fn audio(refills: u64, discarded: u64, callback: usize) {
    append(
        &format!("audio refills={refills} discarded={discarded} callback_samples={callback}"),
        false,
    );
}
pub fn tick(frame: u64) {
    append(&format!("tick={frame}"), false);
}
pub fn stage(name: &'static str) {
    append(name, false)
}
pub fn content(kind: &'static str, version: u32, count: usize) {
    append(&format!("{kind} version={version} contents={count}"), false)
}
pub fn backend(kind: &'static str, name: &str) {
    if name.len() < 48
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        append(&format!("{kind}={name}"), false)
    }
}
// SDL may report the lost device as an unusable texture on the following
// upload. Only classify specific backend errors, not ordinary missing assets.
pub(crate) fn display_failure(error: &str) -> Option<&'static str> {
    let error = error.to_ascii_lowercase();
    if error.contains("vk_error_device_lost")
        || error.contains("device has been lost")
        || error.contains("gpu device lost")
    {
        Some("GPU device lost")
    } else if error.contains("texture is not currently available") {
        Some("SDL texture unavailable")
    } else {
        None
    }
}

#[test]
fn display_faults_follow_the_actual_presenter_on_relaunch() {
    let header = "IV interactive=true\nrenderer=Shared\n";
    for (error, reason) in [
        (
            "SDL error: Texture is not currently available",
            "SDL texture unavailable",
        ),
        (
            "could not submit, The logical device has been lost",
            "GPU device lost",
        ),
        ("GPU device lost", "GPU device lost"),
    ] {
        assert_eq!(diagnosis(error), reason);
        for (display, next) in [
            ("first tick", Some(Renderer::Upload)),
            ("SDL upload", Some(Renderer::Software)),
            ("renderer=Upload", Some(Renderer::Software)),
            ("renderer=Software", None),
        ] {
            let report = format!("{header}{display}\nstartup complete\nfailed: {reason}");
            assert_eq!(recovery(&report), next);
        }
    }
}

fn diagnosis(error: &str) -> &'static str {
    if let Some(reason) = display_failure(error) {
        return reason;
    }
    let e = error.to_ascii_lowercase();
    for (token, reason) in [
        ("device_lost", "GPU device lost"),
        ("out_of_device_memory", "GPU allocation"),
        ("out of memory", "out of memory"),
        ("permission denied", "permission denied"),
        ("os error 2)", "missing file"),
        ("not found", "missing file"),
        ("decrypt", "check decryption or region"),
        ("incomplete", "incomplete file"),
        ("revision", "unsupported revision"),
        ("update", "update rejected"),
        ("dlc", "DLC rejected"),
        ("vulkan", "Vulkan error"),
        ("audio", "audio error"),
        ("argument", "argument error"),
    ] {
        if e.contains(token) {
            return reason;
        }
    }
    "unclassified error"
}
fn trace(text: &str) -> String {
    // Only symbol names from numbered frames, never source paths.
    text.lines()
        .filter_map(|line| {
            let (index, name) = line.trim().split_once(": ")?;
            index.parse::<u32>().ok()?;
            (!name.contains(['/', '\\']) && name.len() < 180).then_some(name)
        })
        .take(16)
        .collect::<Vec<_>>()
        .join("\n")
}
fn reveal(dir: &Path) {
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(dir).spawn();
}
fn dialog(game: &str, msg: &str, report: Option<&Path>) {
    use sdl3::messagebox::*;
    let Some(p) = report else {
        let _ = show_simple_message_box(MessageBoxFlag::ERROR, game, msg, None);
        return;
    };
    let buttons = ["Close", "Open logs", "Copy report"].map(|text| ButtonData {
        flags: MessageBoxButtonFlag::empty(),
        button_id: match text {
            "Close" => 0,
            "Open logs" => 1,
            _ => 2,
        },
        text,
    });
    let body = format!("{msg}\n\nSupport report: {}", p.display());
    match show_message_box(MessageBoxFlag::ERROR, &buttons, game, &body, None, None) {
        Ok(ClickedButton::CustomButton(b)) if b.button_id == 1 => reveal(p.parent().unwrap()),
        Ok(ClickedButton::CustomButton(b)) if b.button_id == 2 => {
            if let (Ok(s), Ok(text)) = (sdl3::init(), fs::read_to_string(p)) {
                if let Ok(video) = s.video() {
                    let _ = video.clipboard().set_clipboard_text(&text);
                }
            }
        }
        Err(_) => {
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, game, &body, None);
        }
        _ => {}
    }
}
fn interactive() -> bool {
    !std::env::args_os().skip(1).any(|v| {
        matches!(
            v.to_string_lossy().split('=').next(),
            Some(
                "--headless"
                    | "--prepare"
                    | "--record"
                    | "--verify"
                    | "--backup"
                    | "--restore"
                    | "--list-backups"
                    | "--frames"
                    | "--install-mod"
                    | "--replay"
                    | "--raw-replay"
                    | "--help"
                    | "--dump"
            )
        )
    })
}
pub fn run(game: &'static str, version: &str, f: impl FnOnce() -> crate::Result<()>) {
    let dir = root(game);
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--logs")) {
        if let Some(path) = dir {
            let _ = fs::create_dir_all(&path);
            reveal(&path);
        }
        return;
    }
    let display = interactive();
    let report = dir.as_deref().and_then(|d| start(d, display, game));
    let diagnose = std::env::args_os().skip(1).any(|a| a == "--diagnose")
        && !std::env::args_os().any(|a| a == "--help" || a == "-h");
    if diagnose
        && !report
            .as_deref()
            .is_some_and(|p| diagnostics::begin(game, p).is_ok())
    {
        let msg = "Could not start diagnostics. Check free space and write access to the local reports folder.";
        eprintln!("{msg}");
        if display {
            dialog(game, msg, None);
        }
    }
    if report.is_some() {
        let old = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |p| {
            let mut entry = String::from("panic");
            if let Some(loc) = p.location() {
                let file = loc.file().rsplit(['/', '\\']).next().unwrap_or("");
                entry.push_str(&format!(" {file}:{}", loc.line()));
            }
            entry.push('\n');
            entry.push_str(&trace(
                &std::backtrace::Backtrace::force_capture().to_string(),
            ));
            append(&entry, true);
            diagnostics::finish(display);
            old(p)
        }));
    }
    append(
        &format!(
            "{game} {version} {} {} launcher={} steam={} appimage={} interactive={display}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            crate::profile::launcher().is_some(),
            std::env::var_os("SteamAppId").is_some(),
            std::env::var_os("APPIMAGE").is_some()
        ),
        false,
    );
    if diagnostics::enabled() {
        stage("diagnostics active");
    }
    stage("parse options");
    match f() {
        Ok(()) => {
            append("finished", true);
            diagnostics::finish(display || std::env::args_os().any(|a| a == "--prepare"));
        }
        Err(e) => {
            eprintln!("{game}: {e}");
            append(&format!("failed: {}", diagnosis(&e.to_string())), true);
            diagnostics::finish(display || std::env::args_os().any(|a| a == "--prepare"));
            if display {
                dialog(game, &e.to_string(), report.as_deref());
            }
            std::process::exit(1)
        }
    }
}
#[test]
fn strips_dynamic_paths_and_messages() {
    assert_eq!(
        trace("0: foo::bar\n at /home/me/source.rs\n1: C:\\name"),
        "foo::bar"
    );
    assert_eq!(diagnosis("DLC /home/player/private.cia"), "DLC rejected");
}
