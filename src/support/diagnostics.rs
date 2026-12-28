//! Opt-in support bundles. Only accept structured facts and the same bounded,
//! in-process events as support.rs. Never ingest stderr, settings files, old
//! session files, environment values, paths, screenshots or player inputs.
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Instant,
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

static BUNDLE: OnceLock<Mutex<Bundle>> = OnceLock::new();

/// Keep this switch out of the game parsers, including first-run file pickers.
pub fn arguments() -> impl Iterator<Item = OsString> {
    std::env::args_os().skip(1).filter(|a| a != "--diagnose")
}

pub fn enabled() -> bool {
    BUNDLE.get().is_some()
}

struct Bundle {
    path: PathBuf,
    start: Instant,
    events: String,
    facts: BTreeMap<&'static str, u64>,
    presents: u64,
    slow: u64,
    longest: u64,
}

fn flags(args: impl IntoIterator<Item = OsString>) -> String {
    let mut out = String::new();
    for arg in args {
        let Some(s) = arg.to_str() else { continue };
        let (key, state) = match s.split_once('=') {
            Some((k, "")) => (k, "empty"),
            Some((k, _)) => (k, "set"),
            None => (s, "present"),
        };
        if matches!(
            key,
            "--game"
                | "--update"
                | "--no-update"
                | "--dlc"
                | "--no-dlc"
                | "--ds"
                | "--jp-donor"
                | "--data"
                | "--prepare"
                | "--verify"
                | "--headless"
                | "--safe-mode"
                | "--manage-mods"
                | "--profile"
                | "--mod"
                | "--textures"
                | "--install-mod"
                | "--install-textures"
                | "--with-mods"
                | "--replay"
                | "--raw-replay"
                | "--fullscreen"
                | "--windowed"
                | "--mute"
                | "--unmute"
                | "--resolution"
                | "--no-interpolation"
                | "--campaign"
                | "--art"
        ) && out.len() < 1024
        {
            let _ = write!(out, " {key}={state}");
        }
    }
    out
}

impl Bundle {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            start: Instant::now(),
            events: String::new(),
            facts: BTreeMap::new(),
            presents: 0,
            slow: 0,
            longest: 0,
        }
    }
    fn event(&mut self, text: &str, terminal: bool) {
        if self.events.len() + text.len() + 32
            <= if terminal {
                super::LIMIT
            } else {
                super::LIMIT - 4096
            }
        {
            let _ = writeln!(
                self.events,
                "+{}ms {text}",
                self.start.elapsed().as_millis()
            );
        }
    }
    fn save(&self, terminal: bool) -> io::Result<()> {
        // Keep a valid ZIP even on SIGKILL or a driver abort. Replace the last
        // snapshot only after the new central directory has been written.
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        let mut zip = ZipWriter::new(file.as_file_mut());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("session.txt", options)?;
        writeln!(
            zip,
            "Mido diagnostics v1\nstatus={}\n{}",
            if terminal {
                "ended"
            } else {
                "running or interrupted"
            },
            self.events
        )?;
        zip.start_file("diagnostics.json", options)?;
        serde_json::to_writer_pretty(
            &mut zip,
            &serde_json::json!({
                "schema":1, "snapshot_ms":self.start.elapsed().as_millis() as u64,
                "terminal":terminal, "facts":self.facts, "present_intervals":self.presents,
                "over_25ms":self.slow, "longest_interval_us":self.longest
            }),
        )?;
        zip.finish()?;
        file.persist(&self.path)?;
        Ok(())
    }
}

pub(super) fn begin(game: &'static str, log: &Path) -> io::Result<()> {
    let dir = log.parent().unwrap().join("diagnostics");
    fs::create_dir_all(&dir)?;
    let mut b = Bundle::new(super::archive(log.parent().unwrap(), game, log));
    b.event(&format!("options{}", flags(arguments())), false);
    b.facts.insert(
        "logical_cpus",
        std::thread::available_parallelism().map_or(0, |n| n.get() as u64),
    );
    BUNDLE
        .set(Mutex::new(b))
        .map_err(|_| io::Error::other("Already recording"))
}

fn update(f: impl FnOnce(&mut Bundle)) {
    if let Some(mut b) = BUNDLE.get().and_then(|b| b.try_lock().ok()) {
        f(&mut b)
    }
}

pub fn display(
    gpu: &zakuro_gpu::Gpu,
    scale: u32,
    fullscreen: bool,
    safe: bool,
    volume: u8,
    mute: bool,
) {
    if !enabled() {
        return;
    }
    if let Some((vendor, device, driver)) = gpu.adapter_ids() {
        facts(&[
            ("gpu_vendor", vendor as u64),
            ("gpu_device", device as u64),
            ("gpu_driver", driver as u64),
        ]);
    }
    facts(&[
        ("requested_scale", scale as u64),
        ("gpu", gpu.draws_on_gpu() as u64),
        ("effective_scale", gpu.scale() as u64),
        ("interpolation", gpu.interpolates() as u64),
        ("fullscreen", fullscreen as u64),
        ("safe_mode", safe as u64),
        ("volume", volume as u64),
        ("muted", mute as u64),
    ]);
}

pub fn facts(fields: &[(&'static str, u64)]) {
    update(|b| b.facts.extend(fields.iter().copied()));
}

/// Never forward arbitrary configuration strings, including custom locale names.
pub fn language(key: &'static str, code: &str) {
    let safe = match code {
        "en" | "de" | "es" | "fr" | "it" | "ru" | "ja" | "ko" | "zh-Hans" | "zh-Hant" | "pt-BR"
        | "auto" => code,
        _ => "other",
    };
    update(|b| b.event(&format!("{key}={safe}"), false));
}

pub(crate) fn present(p: &crate::pacing::Playback, now: Instant) {
    update(|b| {
        if let Some(last) = p.last_present {
            let us = now.saturating_duration_since(last).as_micros() as u64;
            b.presents += 1;
            b.slow += u64::from(us > 25000);
            b.longest = b.longest.max(us);
        }
        b.facts.insert("audio_refills", p.starved);
        b.facts.insert("audio_discarded", p.discarded);
        b.facts.insert("skipped", p.skipped);
    });
}

pub(super) fn record(text: &str, terminal: bool) {
    update(|b| {
        b.event(text, terminal);
        // Startup milestones, the existing 600-tick heartbeat and exit only.
        // Never create files on every presentation or audio underrun.
        if terminal || !text.starts_with("audio refills=") {
            if let Err(e) = b.save(terminal) {
                eprintln!("Cannot write diagnostic ZIP: {e}");
            }
        }
    });
}

pub(super) fn finish(display: bool) {
    update(|b| {
        if b.path.is_file() {
            eprintln!("Diagnostic ZIP: {}", b.path.display());
            if display {
                super::reveal(b.path.parent().unwrap());
            }
        } else {
            eprintln!("No diagnostic ZIP was created. Use --logs to locate the session log.");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_switches_do_not_export_values_or_files() {
        let args = [
            "--game",
            "/home/secret",
            "--dlc=C:\\secret",
            "--update=",
            "--secret",
            "--profile",
            "secret",
        ];
        assert_eq!(
            flags(args.map(Into::into)),
            " --game=present --dlc=set --update=empty --profile=present"
        );
    }
    #[test]
    fn checkpoint_is_readable_before_and_after_exit() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        fs::write(tmp.path().join("settings.toml"), "secret")?;
        let mut b = Bundle::new(tmp.path().join("test.zip"));
        b.facts.insert("volume", 42);
        for end in [false, true] {
            b.event(if end { "finished" } else { "first tick" }, end);
            b.save(end)?;
            let mut z = zip::ZipArchive::new(fs::File::open(&b.path)?)?;
            assert_eq!(z.len(), 2);
            let j: serde_json::Value = serde_json::from_reader(z.by_name("diagnostics.json")?)?;
            assert_eq!(j["terminal"], end);
            assert_eq!(j["facts"]["volume"], 42);
            let t = io::read_to_string(z.by_name("session.txt")?)?;
            assert!(!t.contains("secret"));
            assert_eq!(t.contains("finished"), end);
        }
        Ok(())
    }
}
