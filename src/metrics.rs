//! Optional per-tick counters for bounded SDL replays. Intervals are between
//! SDL present returns (including skips), not monitor scanout timestamps.
use crate::pacing::Playback;
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
    time::{Instant, SystemTime},
};

#[derive(Copy, Clone, Debug)]
pub enum Scene {
    Field,
    World,
    Combat,
    Fusion,
    Menu,
    Movie,
    Dialogue,
    Boot,
    Other,
}

pub struct Trace {
    out: BufWriter<File>,
    epoch: u128,
    start: Instant,
    last: Option<Instant>,
    shown: u64,
}

impl Trace {
    pub fn open(data: &Path, replay: bool) -> io::Result<Option<Self>> {
        if !replay || std::env::var_os("MIDO_METRICS").as_deref() != Some("1".as_ref()) {
            return Ok(None);
        }
        let mut out = BufWriter::with_capacity(128 * 1024, File::create(data.join("mido.tsv"))?);
        writeln!(out, "frame\tscene\tbetween\tunix_us\tinterval_us\tguest_us\twork_us\tpresent_us\treserve_us\trefills\tskips\tdropped\tdump")?;
        Ok(Some(Self {
            out,
            epoch: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_micros(),
            start: Instant::now(),
            last: None,
            shown: 0,
        }))
    }

    pub fn record(&mut self, tick: Tick, p: &Playback, presented: u64) -> io::Result<()> {
        let Tick {
            frame,
            scene,
            between,
            dump,
            start,
            guest_end,
        } = tick;
        let now = Instant::now();
        let (stamp, interval, work, submit) = if presented != self.shown {
            let stamp = p.last_present.unwrap_or(now);
            self.shown = presented;
            let interval = self
                .last
                .replace(stamp)
                .map_or(0, |t| stamp.duration_since(t).as_micros());
            (stamp, interval, p.measured.0, p.measured.1)
        } else {
            // The guest and sound still ran on this tick. Never count a
            // skipped or initial picture as a zero-length frame.
            (now, 0, now.duration_since(start).as_micros(), 0)
        };
        let time = self.epoch + stamp.duration_since(self.start).as_micros();
        let guest = guest_end.duration_since(start).as_micros();
        let reserve = p.reserve.map_or(-1, |d| d.as_micros() as i64);
        writeln!(self.out, "{frame}\t{scene:?}\t{}\t{time}\t{interval}\t{guest}\t{work}\t{submit}\t{reserve}\t{}\t{}\t{}\t{}", between as u8, p.starved, p.skipped, p.discarded, dump as u8)
    }

    pub fn finish(mut self) -> io::Result<()> {
        self.out.flush()
    }
}

pub struct Tick {
    pub frame: u64,
    pub scene: Scene,
    pub between: bool,
    pub dump: bool,
    pub start: Instant,
    pub guest_end: Instant,
}

#[test]
fn skipped_ticks_are_included_in_the_next_interval() {
    use std::time::Duration;
    let file = tempfile::tempdir().unwrap();
    let start = Instant::now();
    let path = file.path().join("mido.tsv");
    let mut trace = Trace {
        out: BufWriter::new(File::create(&path).unwrap()),
        epoch: 0,
        start,
        last: None,
        shown: 0,
    };
    let mut playback = Playback::default();
    for (frame, shown) in [(1, 1), (2, 1), (3, 2)] {
        let t = start + Duration::from_millis(frame * 17);
        if frame != 2 {
            playback.last_present = Some(t);
        }
        trace
            .record(
                Tick {
                    frame,
                    scene: Scene::Field,
                    between: false,
                    dump: false,
                    start,
                    guest_end: start,
                },
                &playback,
                shown,
            )
            .unwrap();
    }
    trace.finish().unwrap();
    let rows = std::fs::read_to_string(path).unwrap();
    let gaps: Vec<_> = rows
        .lines()
        .map(|line| line.split('\t').nth(4).unwrap())
        .collect();
    assert_eq!(gaps, ["0", "0", "34000"]);
}
