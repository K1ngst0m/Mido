//! Keep the device fed when the software rasterizer cannot run in real time.
//! Adapt only the copy sent to SDL. A second copy of a short matching waveform
//! is crossfaded into the original, preserving pitch and both stereo channels.
use super::{Instant, AUDIO_SAMPLE_RATE, MAX_BUFFER, PREBUFFER};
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
        // Keep one slow pair and one callback in reserve. Do not accumulate
        // latency on the cheap tick or carry a large backlog into normal play.
        let target = (pair + PREBUFFER / 2).clamp(PREBUFFER, MAX_BUFFER - 1);
        let wanted = target.saturating_sub(queued).min(input.len() * 5);
        if wanted < input.len() + 96 {
            return input;
        }
        expand(input, wanted, &mut self.scratch);
        &self.scratch
    }
}

fn expand(input: &[Stereo], wanted: usize, dst: &mut Vec<Stereo>) {
    const OVERLAP: usize = 96;
    dst.clear();
    dst.extend_from_slice(input);
    let end = input.len() - OVERLAP;
    let tail = &input[end..];
    // Choose one period for both channels. Crossfade into a matching earlier
    // part of this same block. The output always ends at the original endpoint.
    let max_lag = end.min(wanted - input.len()).min(480);
    let lag = (OVERLAP..=max_lag)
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
        .unwrap();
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
        assert_eq!(slow.adapt(&pcm, 0, now), pcm);
    }
    now += Duration::from_millis(90);
    assert!(slow.adapt(&pcm, 0, now).len() > pcm.len());
    assert_eq!(slow.adapt(&pcm, MAX_BUFFER, now), pcm);
    slow.reset();
    assert_eq!(slow.adapt(&pcm, 0, now), pcm);
}
