//! Capture the HID state delivered to the guest. Play the result with
//! --raw-replay so desktop shortcuts aren't applied a second time.
use crate::Result;
use std::path::{Path, PathBuf};
use zakuro_core::{
    memory::config::host_clock,
    replay::{Recorder, Replay},
};

pub fn select(record: &mut Option<PathBuf>, path: PathBuf) -> Result<()> {
    if record.is_some() {
        return Err("Specify --record only once".into());
    }
    *record = Some(path);
    Ok(())
}

pub fn validate(record: Option<&Path>, isolated: bool, live: bool) -> Result<()> {
    if let Some(path) = record {
        if !isolated || !live {
            return Err("--record requires live desktop input and an explicit --data DIR".into());
        }
        if path.as_os_str().is_empty() || path.try_exists()? {
            return Err(format!("Choose a new recording file: {}", path.display()).into());
        }
    }
    Ok(())
}

// Pick the clock once, before boot. Ordinary play still lets the guest
// choose its own start time.
pub fn clock(replay: Option<&Replay>, fixed: Option<u64>, recording: bool) -> Option<u64> {
    replay
        .map(Replay::clock)
        .or(fixed)
        .or_else(|| recording.then(host_clock))
}

pub fn start(
    path: Option<&Path>,
    clock: Option<u64>,
    startup: &mut ::mido::presenter::Startup,
) -> Result<Option<Recorder>> {
    let Some(path) = path else { return Ok(None) };
    let recorder = Recorder::create_new(path, clock.ok_or("Missing recording clock")?)?;
    // An unattended renderer retry would start a second guest at tick zero.
    startup.interactive();
    Ok(Some(recorder))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zakuro_core::services::hid::{InputState, PadState};

    #[test]
    fn capture_requires_live_isolated_play_and_never_replaces_a_tape() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input.txt");
        let mut output = None;
        select(&mut output, path.clone())?;
        assert!(select(&mut output, dir.path().join("other")).is_err());
        assert!(validate(output.as_deref(), false, true).is_err());
        assert!(validate(output.as_deref(), true, false).is_err());
        validate(output.as_deref(), true, true)?;
        let mut startup = Default::default();
        std::fs::write(&path, "existing")?;
        assert!(start(output.as_deref(), Some(1), &mut startup).is_err());
        assert_eq!(std::fs::read(&path)?, b"existing");
        Ok(())
    }

    #[test]
    fn raw_inputs_round_trip_at_the_boot_clock() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input.txt");
        assert_eq!(clock(None, None, false), None);
        assert_eq!(clock(None, Some(42), true), Some(42));
        let boot = clock(None, None, true);
        let mut recorder = start(Some(&path), boot, &mut Default::default())?.unwrap();
        let held = InputState {
            buttons: PadState::A | PadState::R,
            touch: Some((160, 115)),
            c_stick_x: -0.75,
            ..Default::default()
        };
        let inputs = [held, held, InputState::default()];
        for input in inputs {
            recorder.record(input);
        }
        drop(recorder);
        let mut replay = Replay::open(&path)?;
        assert_eq!(clock(Some(&replay), None, false), boot);
        for (tick, input) in inputs.into_iter().enumerate() {
            assert_eq!(replay.input(tick as u64), input);
        }
        Ok(())
    }
}
