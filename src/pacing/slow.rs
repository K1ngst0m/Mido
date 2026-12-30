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
    guard: usize,
    index: usize,
    scratch: Vec<Stereo>,
}

impl Slow {
    pub(super) fn reset(&mut self) {
        self.last = None;
        self.guard = 0;
        self.gaps.fill(0);
        self.index = 0;
    }
    // Keep a shorter queue during normal operation. Each actual gap buys
    // half a tick of margin, decaying over roughly two seconds of clean PCM.
    // Count source time, never the extra samples produced by this adapter.
    pub(super) fn observe(&mut self, filled: usize, source: usize) {
        let half_tick = (AUDIO_SAMPLE_RATE * 0.008) as usize;
        self.guard = if filled > 0 {
            (self.guard + half_tick).min(2 * half_tick)
        } else {
            self.guard.saturating_sub(source.div_ceil(128))
        };
    }
    pub(super) fn target(&self, callback: usize) -> usize {
        let base = callback
            .saturating_add((AUDIO_SAMPLE_RATE * 0.008) as usize)
            .max((AUDIO_SAMPLE_RATE * 0.025) as usize);
        base.saturating_add(self.guard).min(super::PREBUFFER)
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
    stretched: u64,
    partial: u64,
    joined: Vec<Stereo>,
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
    fn held(&self, at: usize) -> Stereo {
        let span = END - MAX_BUFFER;
        let left = END.saturating_sub(at).min(span);
        self.tail[at % self.tail.len()].map(|v| (v as i32 * left as i32 / span as i32) as i16)
    }

    // An SDL request can end in the middle of a period. Continue from that
    // phase on the next request. Never put unused samples ahead of real PCM.
    fn chunk<'a>(&'a self, temp: &'a mut [Stereo; 480], demand: usize) -> &'a [Stereo] {
        let start = self.used % self.tail.len();
        let count = demand.min(self.tail.len() - start).min(END - self.used);
        if self.used + count <= MAX_BUFFER {
            return &self.tail[start..start + count];
        }
        for (i, frame) in temp[..count].iter_mut().enumerate() {
            *frame = self.held(self.used + i);
        }
        &temp[..count]
    }

    // A cut period or a long fade can end far from the next source sample.
    // Join in-place in playback time without delaying the next block.
    fn resume<'a>(&'a mut self, pcm: &'a [Stereo]) -> &'a [Stereo] {
        if self.used == 0
            || pcm.len() < 2
            || self.tail.is_empty()
            || (self.used <= MAX_BUFFER && self.used % self.tail.len() == 0)
        {
            return pcm;
        }
        let n = pcm.len().min(96) - 1;
        self.joined.clear();
        for (i, frame) in pcm[..=n].iter().enumerate() {
            let held = self.held(self.used + i);
            self.joined.push(std::array::from_fn(|c| {
                ((held[c] as i32 * (n - i) as i32 + frame[c] as i32 * i as i32) / n as i32) as i16
            }));
        }
        self.joined.extend_from_slice(&pcm[n + 1..]);
        &self.joined
    }
}
#[test]
fn long_scene_transition_decays_and_a_hang_stops() {
    let mut gap = Gap {
        tail: vec![[16384, -16384]; 192],
        ..Default::default()
    };
    let mut temp = [[0; 2]; 480];
    assert_eq!(gap.chunk(&mut temp, 480)[0], [16384, -16384]);
    gap.used = (AUDIO_SAMPLE_RATE * 0.5) as usize;
    let [l, r] = gap.chunk(&mut temp, 480)[0];
    assert!(gap.ready() && l > 0 && l < 4096 && r == -l);
    gap.used = END;
    assert!(!gap.ready());
}
#[test]
fn partial_period_keeps_phase_and_never_delays_real_pcm() {
    let mut gap = Gap {
        tail: (0..411).map(|i| [i, -i]).collect(),
        ..Default::default()
    };
    let mut temp = [[0; 2]; 480];
    for demand in [1, 8, 400, 3, 706, 128] {
        let mut left = demand;
        while left > 0 {
            let chunk = gap.chunk(&mut temp, left);
            assert!(!chunk.is_empty() && chunk.len() <= left);
            for (i, &v) in chunk.iter().enumerate() {
                assert_eq!(v, gap.tail[(gap.used + i) % 411]);
            }
            left -= chunk.len();
            gap.used += chunk.len();
        }
    }
    let pcm = [[-300, 300]; 480];
    let expected = gap.held(gap.used);
    let out = gap.resume(&pcm);
    assert_eq!(out.len(), pcm.len());
    assert_eq!(out[0], expected);
    assert_eq!(&out[95..], &pcm[95..]);
    gap.used = END - 1;
    assert_eq!(gap.chunk(&mut temp, 480).len(), 1);
    gap.used = END;
    assert_eq!(gap.resume(&pcm)[0], [0; 2]);
}

struct Locked<'a>(&'a Output);
impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // SAFETY: only constructed after a successful stream lock.
        unsafe {
            sdl3::sys::audio::SDL_UnlockAudioStream(self.0.raw());
        }
    }
}
impl Output {
    pub(super) fn new(stream: sdl3::audio::AudioStreamOwner) -> Self {
        Self {
            stream,
            gap: Default::default(),
        }
    }
    pub(super) fn put_software(
        &self,
        pcm: &[Stereo],
        source: usize,
        normal: bool,
    ) -> crate::Result<usize> {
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
        let tail = if normal && pcm.len() >= 240 {
            let block = &pcm[pcm.len().saturating_sub(576)..];
            let lag = period(block, (block.len() - 96).min(480));
            &block[block.len() - lag..]
        } else {
            &[]
        };
        // Keep publication of the new tail atomic with its PCM. SDL's
        // get callback holds this same recursive stream lock before Gap.
        // Only put data here, never call a device API while locked.
        if !unsafe { sdl3::sys::audio::SDL_LockAudioStream(self.raw()) } {
            return Err(sdl3::get_error().into());
        }
        let _locked = Locked(self);
        let mut state = self
            .gap
            .get()
            .unwrap()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let output = if normal { state.resume(pcm) } else { pcm };
        self.stream.put_data_i16(output.as_flattened())?;
        state.stretched += pcm.len().saturating_sub(source) as u64;
        state.tail.clear();
        let filled = std::mem::take(&mut state.used);
        state.tail.extend_from_slice(tail);
        Ok(filled)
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
                crate::support::diagnostics::facts(&[
                    ("audio_bridge_frames", s.supplied),
                    ("audio_stretch_frames", s.stretched),
                    ("audio_partial_periods", s.partial),
                    ("audio_short_callbacks", s.missed),
                ]);
                eprintln!(
                    "software_audio bridge_frames={} short_callbacks={} stretch_frames={} partial_periods={}",
                    s.supplied, s.missed, s.stretched, s.partial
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
    let mut need = (missing as usize).div_ceil(std::mem::size_of::<Stereo>());
    // Never loop indefinitely across a pause or a hung game.
    let mut temp = [[0; 2]; 480];
    while need > 0 && s.ready() {
        let pcm = s.chunk(&mut temp, need);
        let count = pcm.len();
        let bytes = std::mem::size_of_val(pcm);
        if !unsafe {
            sdl3::sys::audio::SDL_PutAudioStreamData(stream, pcm.as_ptr().cast(), bytes as i32)
        } {
            break;
        }
        s.used += count;
        s.supplied += count as u64;
        need -= count;
        if need == 0 && s.used % s.tail.len() != 0 {
            s.partial += 1;
        }
    }
    if need > 0 {
        s.missed += 1;
    }
}

#[test]
fn reserve_tracks_real_fills_and_clears_on_reset() {
    let mut slow = Slow::default();
    let base = slow.target(570);
    slow.observe(1, 480);
    let one = slow.target(570);
    assert!(one > base);
    slow.observe(500, 480);
    let two = slow.target(570);
    assert!(two > one);
    slow.observe(500, 480);
    assert_eq!(slow.target(570), two);
    assert_eq!(slow.target(usize::MAX), PREBUFFER);
    for _ in 0..140 {
        slow.observe(0, 480);
    }
    assert_eq!(slow.target(570), base);
    slow.observe(1, 480);
    slow.reset();
    assert_eq!(slow.target(570), base);
}
