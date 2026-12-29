//! Keep the device fed when the software rasterizer cannot run in real time.
//! Adapt only the copy sent to SDL. A second copy of a short matching waveform
//! is crossfaded into the original, preserving pitch and both stereo channels.
#[cfg(test)]
use super::PREBUFFER;
use super::{Instant, AUDIO_SAMPLE_RATE, MAX_BUFFER};
type Stereo = [i16; 2];

#[derive(Default)]
pub(super) struct Slow {
    last: Option<Instant>,
    gaps: [usize; 6],
    index: usize,
    scratch: Vec<Stereo>,
}

impl Slow {
    pub(super) fn reset(&mut self) {
        self.last = None;
        self.gaps.fill(0);
        self.index = 0;
    }
    pub(super) fn adapt<'a>(
        &'a mut self,
        input: &'a [Stereo],
        queued: usize,
        now: Instant,
        target: usize,
    ) -> &'a [Stereo] {
        let Some(last) = self.last.replace(now) else {
            return input;
        };
        let gap = (now.duration_since(last).as_secs_f64() * AUDIO_SAMPLE_RATE) as usize;
        // Raster work usually lands on alternating ticks. Require two slow
        // pairs before stretching. Ignore a single freeze or an idle window.
        self.gaps[self.index] = gap.min(MAX_BUFFER);
        self.index = (self.index + 1) % self.gaps.len();
        let mut pairs = [0; 3];
        for (i, p) in pairs.iter_mut().enumerate() {
            *p = self.gaps[(self.index + 2 * i) % 6] + self.gaps[(self.index + 2 * i + 1) % 6];
        }
        pairs.sort_unstable();
        let pair = pairs[1];
        if pair < (AUDIO_SAMPLE_RATE * 0.042) as usize || input.len() < 240 {
            return input;
        }
        // Leave space for catch-up ticks after a movie or a slow draw.
        // SDL handles the unpredictable remainder only on actual demand.
        let wanted = target.saturating_sub(queued).min(input.len() * 4);
        if wanted < input.len() + 96 {
            return input;
        }
        expand(input, wanted, &mut self.scratch);
        &self.scratch
    }
}

fn period(input: &[Stereo], max_lag: usize) -> usize {
    const OVERLAP: usize = 96;
    let end = input.len() - OVERLAP;
    let tail = &input[end..];
    (OVERLAP..=max_lag)
        .min_by_key(|&lag| {
            (0..OVERLAP)
                .step_by(3)
                .map(|i| {
                    let a = tail[i];
                    let b = input[end - lag + i];
                    (a[0] as i64 - b[0] as i64).pow(2) + (a[1] as i64 - b[1] as i64).pow(2)
                })
                .sum::<i64>()
        })
        .unwrap()
}

fn expand(input: &[Stereo], wanted: usize, dst: &mut Vec<Stereo>) {
    const OVERLAP: usize = 96;
    dst.clear();
    dst.extend_from_slice(input);
    let end = input.len() - OVERLAP;
    // Choose one period for both channels. Crossfade into a matching earlier
    // part of this same block. The output always ends at the original endpoint.
    let max_lag = end.min(wanted - input.len()).min(480);
    let lag = period(input, max_lag);
    while dst.len() + lag <= wanted {
        let start = dst.len() - OVERLAP;
        for (i, s) in dst[start..].iter_mut().enumerate() {
            for (l, r) in s.iter_mut().zip(input[end - lag + i]) {
                let k = i as i32;
                let n = OVERLAP as i32 - 1;
                *l = ((*l as i32 * (n - k) + r as i32 * k) / n) as i16;
            }
        }
        dst.extend_from_slice(&input[input.len() - lag..]);
    }
}

#[test]
fn expansion_preserves_stereo_period_and_edges() {
    let tone = |i: usize| {
        [
            ((i % 143) as i16 - 72) * 440,
            ((i % 143) as i16 - 72) * -123,
        ]
    };
    let pcm: Vec<_> = (0..480).map(tone).collect();
    let mut out = vec![];
    expand(&pcm, 1700, &mut out);
    assert!(out.len() <= 1700 && out.len() > 1500);
    assert!(out.into_iter().enumerate().all(|(i, s)| s == tone(i)));
}

#[test]
fn slow_pairs_only_and_no_debt_after_pause() {
    use std::time::Duration;
    let mut slow = Slow::default();
    let mut now = Instant::now();
    let pcm = [[123, -567]; 480];
    for ms in [0, 17, 16, 17, 17, 95, 1, 17, 16, 17, 16, 17, 16, 90, 1] {
        now += Duration::from_millis(ms);
        assert_eq!(slow.adapt(&pcm, 0, now, PREBUFFER), pcm);
    }
    now += Duration::from_millis(90);
    let stretched = slow.adapt(&pcm, 0, now, PREBUFFER).len();
    assert!(stretched > pcm.len() && stretched <= PREBUFFER);
    assert_eq!(slow.adapt(&pcm, PREBUFFER, now, PREBUFFER), pcm);
    assert_eq!(slow.adapt(&pcm, MAX_BUFFER, now, PREBUFFER), pcm);
    slow.reset();
    assert_eq!(slow.adapt(&pcm, 0, now, PREBUFFER), pcm);
}

// SDL owns the audio thread. Stream destruction synchronizes with the last
// callback. Keep its state at a fixed address until after that destruction.
pub struct Output {
    stream: sdl3::audio::AudioStreamOwner,
    gap: std::sync::OnceLock<Box<std::sync::Mutex<Gap>>>,
}
impl std::ops::Deref for Output {
    type Target = sdl3::audio::AudioStreamOwner;
    fn deref(&self) -> &Self::Target {
        &self.stream
    }
}

#[derive(Default)]
struct Gap {
    tail: Vec<Stereo>,
    used: usize,
    supplied: u64,
    missed: u64,
}
// The playback queue and the outage limit have different purposes. Never
// enqueue this reserve ahead of demand. Fade a held sound over a long scene
// transition, then stop even if the game thread is completely blocked.
const END: usize = (AUDIO_SAMPLE_RATE * 0.6) as usize;
impl Gap {
    fn ready(&self) -> bool {
        !self.tail.is_empty() && self.used < END
    }
    fn chunk<'a>(&'a self, temp: &'a mut [Stereo; 480]) -> &'a [Stereo] {
        if self.used + self.tail.len() <= MAX_BUFFER {
            return &self.tail;
        }
        let span = (END - MAX_BUFFER) as i32;
        for (i, frame) in self.tail.iter().enumerate() {
            let left = END.saturating_sub(self.used + i).min(span as usize) as i32;
            temp[i] = frame.map(|v| (v as i32 * left / span) as i16);
        }
        &temp[..self.tail.len()]
    }
}
#[test]
fn long_scene_transition_decays_and_a_hang_stops() {
    let mut gap = Gap {
        tail: vec![[16384, -16384]; 192],
        ..Default::default()
    };
    let mut temp = [[0; 2]; 480];
    assert_eq!(gap.chunk(&mut temp)[0], [16384, -16384]);
    gap.used = (AUDIO_SAMPLE_RATE * 0.5) as usize;
    let [l, r] = gap.chunk(&mut temp)[0];
    assert!(gap.ready() && l > 0 && l < 4096 && r == -l);
    gap.used = END;
    assert!(!gap.ready());
}
impl Output {
    pub(super) fn new(stream: sdl3::audio::AudioStreamOwner) -> Self {
        Self {
            stream,
            gap: Default::default(),
        }
    }
    pub(super) fn prepare(&self, pcm: &[Stereo]) -> crate::Result<()> {
        if self.gap.get().is_none() {
            let state = self.gap.get_or_init(Default::default);
            // SAFETY: the box stays put even when Output moves. The stream
            // field is dropped first. The callback never owns the box.
            if !unsafe {
                sdl3::sys::audio::SDL_SetAudioStreamGetCallback(
                    self.raw(),
                    Some(bridge),
                    std::ptr::from_ref(state.as_ref()).cast_mut().cast(),
                )
            } {
                return Err(sdl3::get_error().into());
            }
        }
        let mut state = self
            .gap
            .get()
            .unwrap()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        state.tail.clear();
        state.used = 0;
        if pcm.len() >= 240 {
            // Prepare one matching period off the audio thread. Only the
            // missing part of a callback is submitted, rounded to a period.
            let block = &pcm[pcm.len().saturating_sub(576)..];
            let lag = period(block, (block.len() - 96).min(480));
            state.tail.extend_from_slice(&block[block.len() - lag..]);
        }
        Ok(())
    }
    pub(super) fn covered(&self) -> bool {
        self.gap
            .get()
            .is_some_and(|state| state.lock().is_ok_and(|s| s.ready()))
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if let Some(state) = self.gap.get() {
            let _ = self.stream.pause();
            if let Ok(s) = state.lock() {
                eprintln!(
                    "software_audio bridge_frames={} short_callbacks={}",
                    s.supplied, s.missed
                );
            }
        }
    }
}
unsafe extern "C" fn bridge(
    data: *mut std::ffi::c_void,
    stream: *mut sdl3::sys::audio::SDL_AudioStream,
    missing: i32,
    _total: i32,
) {
    if missing <= 0 {
        return;
    }
    // SAFETY: see Output::prepare. SDL calls with the stream locked and
    // explicitly allows putting source data from this callback.
    let state = unsafe { &*data.cast::<std::sync::Mutex<Gap>>() };
    let Ok(mut s) = state.lock() else { return };
    if s.tail.is_empty() {
        return;
    }
    let mut need = missing as usize;
    // Never loop indefinitely across a pause or a hung game.
    let mut temp = [[0; 2]; 480];
    while need > 0 && s.ready() {
        let pcm = s.chunk(&mut temp);
        let bytes = std::mem::size_of_val(pcm);
        if !unsafe {
            sdl3::sys::audio::SDL_PutAudioStreamData(stream, pcm.as_ptr().cast(), bytes as i32)
        } {
            break;
        }
        s.used += s.tail.len();
        s.supplied += s.tail.len() as u64;
        need = need.saturating_sub(bytes);
    }
    if need > 0 {
        s.missed += 1;
    }
}
