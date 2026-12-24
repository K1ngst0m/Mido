//! Position HD dialogue sprites at their visible ink edges. The console
//! still chooses every character, row and reveal tick. A prefix must look
//! the same when another character appears, so never justify a whole line.
use super::{Draw, Geometry, Inputs, Pass, Replaced};
use crate::pack::{DialogueSheet, Picture};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Layout {
    pub(crate) sheets: &'static [DialogueSheet],
    last: Option<Pen>,
    twin: f32,
}

#[derive(Clone, Copy, Debug)]
struct Ink {
    ch: u8,
    left: f32,
    right: f32,
}

pub(super) struct Metrics {
    sheet: &'static DialogueSheet,
    cells: Vec<Option<Ink>>,
}

impl Layout {
    pub(crate) fn begin_list(&mut self) {
        self.last = None;
        self.twin = 0.;
    }

    // Read the actual uploaded image once, including reconstructed cells.
    // Keep only two bearings per letter when the CPU picture is released.
    pub(super) fn measure(&self, hash: u64, image: &Picture) -> Option<Box<Metrics>> {
        let sheet = self.sheets.iter().find(|s| s.hash == hash)?;
        let (w, h) = sheet.size;
        let (dx, dy) = sheet.pitch;
        if dx < 2
            || dy < 2
            || w < dx
            || h < dy
            || image.width <= w
            || image.width % w != 0
            || image.height % h != 0
            || image.width / w != image.height / h
        {
            return None;
        }
        let scale = image.width / w;
        let columns = w / dx;
        let cells = (0..columns * (h / dy))
            .map(|i| {
                let ch = (sheet.ascii)(i)?;
                let x = (i % columns * dx + 1) * scale;
                let y = (i / columns * dy + 1) * scale;
                let (mut left, mut right) = ((dx - 1) * scale, 0);
                for row in y..y + (dy - 1) * scale {
                    let start = ((row * image.width + x) * 4) as usize;
                    let pixels = image
                        .texels
                        .get(start..start + ((dx - 1) * scale * 4) as usize)?;
                    let solid = |rgba: &[u8]| rgba[3] >= 120;
                    if let Some(l) = pixels.chunks_exact(4).position(solid) {
                        left = left.min(l as u32);
                        right = right.max(1 + pixels.chunks_exact(4).rposition(solid)? as u32);
                    }
                }
                (right > left).then_some(Ink {
                    ch,
                    left: left as f32 / scale as f32,
                    right: right as f32 / scale as f32,
                })
            })
            .collect();
        Some(Box::new(Metrics { sheet, cells }))
    }

    pub(super) fn shift(
        &mut self,
        draw: &Draw,
        replaced: &HashMap<u64, Replaced>,
        pass: Pass,
    ) -> f32 {
        if self.sheets.is_empty() {
            return 0.;
        }
        // The interpolated pass follows its real draw, never typeset it twice.
        if pass == Pass::Twin {
            return self.twin;
        }
        let next = (|| {
            if draw.height != 400 {
                return None;
            }
            let tex = draw.textures[0].as_ref()?;
            let metrics = tex
                .replacement
                .as_ref()
                .and_then(|m| replaced.get(&m.hash()))
                .and_then(|r| r.glyphs.as_deref());
            let size = (tex.width, tex.height);
            let sheet = match metrics {
                Some(m) if size == m.sheet.size => m.sheet,
                // A partial pack can leave a native letter or symbol between
                // two HD glyphs. Only carry the existing offset through it.
                None if self.last.is_some() => self.sheets.iter().find(|s| s.size == size)?,
                _ => return None,
            };
            Quad::read(draw)?.pen(sheet, metrics)
        })();
        let shift = match next {
            Some(p) if p.width == 0. => 0., // a zero-width space draw may be culled entirely
            Some(p) => self.place(p),
            None => {
                self.last = None;
                0.
            }
        };
        self.twin = if pass == Pass::Twinned { shift } else { 0. };
        shift
    }

    fn place(&mut self, mut p: Pen) -> f32 {
        if let Some(prev) = self
            .last
            .filter(|prev| prev.line == p.line && prev.scale == p.scale)
        {
            let gap = (p.x - prev.x) / p.scale - prev.width;
            if (-0.25..=9.).contains(&gap) {
                if p.ink.ch == 0 || prev.ink.ch == 0 {
                    p.shift = prev.shift;
                } else {
                    let space = (p.x - prev.x) / p.scale - prev.ink.right + p.ink.left;
                    let want = spacing(prev.ink.ch, p.ink.ch, gap);
                    // Don't push a glyph past its original right edge. The
                    // game's line fitting and return marker count on that edge.
                    p.shift = (prev.shift + (space - want) * p.scale).max(0.);
                }
            }
        }
        self.last = (p.ink.ch != 0 || p.shift > 0.).then_some(p);
        p.shift
    }
}

fn spacing(a: u8, b: u8, gap: f32) -> f32 {
    if gap >= 3.5 {
        return 4.4;
    }
    match (a, b) {
        (b'y' | b'v' | b'w' | b'T' | b'V' | b'Y', b',' | b'.') => 0.15,
        (_, b',' | b'.' | b';' | b':') => 0.88,
        (_, b'?' | b'!') => 1.15,
        (b'\'', _) | (_, b'\'') => 1.,
        (
            b't' | b'r' | b'f' | b'V' | b'W' | b'T' | b'y' | b'v' | b'w',
            b'a' | b'e' | b'o' | b'u',
        ) => 1.08,
        (b'o' | b'e' | b'a', b'v' | b'w' | b'y') => 1.16,
        (b'i' | b'l' | b'n' | b'h' | b'm' | b'u', b'i' | b'l' | b'n' | b'h' | b'm' | b'u') => 1.72,
        _ => 1.48,
    }
}

#[derive(Clone, Copy)]
struct Pen {
    x: f32,
    line: f32,
    width: f32,
    scale: f32,
    ink: Ink,
    shift: f32,
}

struct Quad {
    x: f32,
    line: f32,
    z: f32,
    width: f32,
    u: f32,
    v: f32,
    du: f32,
    dv: f32,
}

impl Quad {
    // The GPU shader receives logical pixels. For CPU placement (including
    // Deck), undo the upper screen's rotation and its vertical supersampling.
    fn read(d: &Draw) -> Option<Self> {
        match d.geometry {
            Geometry::Shaded(s) => {
                let Inputs::Decoded([a, b, c, _]) = s.inputs else {
                    return None;
                };
                if s.unit.float_uniforms[1] != [-0.005, 0., 0., 1.] {
                    return None;
                }
                Some(Self {
                    x: a[0][0],
                    line: a[0][1],
                    z: a[0][2],
                    width: c[0][0] - a[0][0],
                    u: a[2][0],
                    v: a[2][1],
                    du: c[2][0] - a[2][0],
                    dv: b[2][1] - a[2][1],
                })
            }
            Geometry::Placed {
                vertices: [a, b, c, _],
                ..
            } if a.inv_w == 1. => {
                let [u, v] = a.texcoords_over_w[0];
                Some(Self {
                    x: 400. - a.y,
                    line: 240. - a.x * 240. / d.width as f32,
                    z: -a.z,
                    width: a.y - c.y,
                    u,
                    v: 1. - v,
                    du: c.texcoords_over_w[0][0] - u,
                    dv: v - b.texcoords_over_w[0][1],
                })
            }
            _ => None,
        }
    }

    fn pen(self, sheet: &DialogueSheet, metrics: Option<&Metrics>) -> Option<Pen> {
        let q = self;
        // Top-screen dialogue plane only. The same sheets are used for
        // portraits, battle statistics, location names and choice rows.
        if (q.z - 0.80078125).abs() > 0.0001 || !(178.0..=224.0).contains(&q.line) {
            return None;
        }
        let (w, h) = sheet.size;
        let (dx, dy) = sheet.pitch;
        let u = (q.u * w as f32).round() as u32;
        let v = (q.v * h as f32).round() as u32;
        if u >= w
            || v >= h
            || u % dx != 1
            || v % dy != 1
            || (q.dv * h as f32 - (dy - 1) as f32).abs() > 0.01
        {
            return None;
        }
        let width = (q.du * w as f32).round();
        let cell = (v / dy * (w / dx) + u / dx) as usize;
        let mut ink = metrics
            .and_then(|m| m.cells.get(cell).copied().flatten())
            .unwrap_or(Ink {
                ch: 0,
                left: 0.,
                right: width,
            });
        ink.right = ink.right.min(width);
        let scale = if width == 0. {
            1.
        } else {
            (q.width / width * 16.).round() / 16.
        };
        if !(0.75..=1.125).contains(&scale)
            || width < 0.
            || width > dx as f32
            || (width > 0. && ink.right <= ink.left)
        {
            return None;
        }
        Some(Pen {
            x: q.x,
            line: q.line,
            width,
            scale,
            ink,
            shift: 0.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: DialogueSheet = DialogueSheet {
        hash: 1,
        size: (16, 8),
        pitch: (8, 8),
        ascii: |i| (i == 0).then_some(b'y'),
    };

    #[test]
    fn only_bound_hd_cells_contribute_ink_in_guest_texels() {
        let layout = Layout {
            sheets: &[SHEET],
            ..Layout::default()
        };
        let mut picture = Picture {
            width: 32,
            height: 16,
            texels: vec![0; 32 * 16 * 4],
            levels: vec![],
        };
        for (x, y, alpha) in [(2, 5, 10), (3, 5, 170), (11, 13, 255), (18, 4, 255)] {
            picture.texels[(y * 32 + x) * 4 + 3] = alpha;
        }
        let m = layout.measure(1, &picture).unwrap();
        assert_eq!(m.cells.len(), 2);
        let ink = m.cells[0].unwrap();
        assert_eq!((ink.left, ink.right), (0.5, 5.));
        assert!(m.cells[1].is_none());
        assert!(layout.measure(2, &picture).is_none());
        picture.height = 8;
        assert!(layout.measure(1, &picture).is_none());
        picture.width = 16;
        assert!(layout.measure(1, &picture).is_none());
    }

    #[test]
    fn only_body_quads_on_the_font_grid_qualify() {
        let sample = |line, z, u| {
            Quad {
                x: 50.,
                line,
                z,
                width: 7.,
                u,
                v: 1. / 8.,
                du: 7. / 16.,
                dv: 7. / 8.,
            }
            .pen(&SHEET, None)
        };
        let plane = 0.80078125;
        assert!(sample(190., plane, 1. / 16.).is_some());
        assert!(sample(162., plane, 1. / 16.).is_none());
        assert!(sample(190., 0.75, 1. / 16.).is_none());
        assert!(sample(190., plane, 2. / 16.).is_none());
    }

    fn glyph(ch: u8, x: f32) -> Pen {
        Pen {
            x,
            line: 190.,
            width: 7.,
            scale: 1.,
            ink: Ink {
                ch,
                left: 0.5,
                right: 6.5,
            },
            shift: 0.,
        }
    }

    #[test]
    fn revealed_prefix_stays_put_and_new_lines_keep_their_anchor() {
        let mut layout = Layout::default();
        let text = [
            glyph(b'a', 50.),
            glyph(b'y', 59.),
            glyph(b',', 68.),
            glyph(b'w', 81.),
        ];
        let offsets = text.map(|g| layout.place(g));
        assert_eq!(offsets[0], 0.);
        let [letters, comma, word] = std::array::from_fn(|i| {
            let (l, r) = (text[i], text[i + 1]);
            (r.x - offsets[i + 1] + r.ink.left) - (l.x - offsets[i] + l.ink.right)
        });
        assert!(comma > 0. && comma < letters && letters < word && word < 6.);
        for count in 1..=text.len() {
            layout.begin_list();
            for i in 0..count {
                assert_eq!(layout.place(text[i]), offsets[i]);
            }
        }
        assert_eq!(
            layout.place(Pen {
                line: 206.,
                ..glyph(b'p', 90.)
            }),
            0.
        );
        assert_eq!(layout.place(glyph(b'a', 50.)), 0.);
        assert_eq!(layout.place(glyph(b'i', 57.)), 0.);
    }

    #[test]
    fn partial_pack_keeps_a_native_symbol_in_the_same_run() {
        let mut layout = Layout::default();
        assert_eq!(layout.place(glyph(0, 40.)), 0.);
        assert_eq!(layout.place(glyph(b'a', 50.)), 0.);
        let shift = layout.place(glyph(b'b', 59.));
        assert!(shift > 0.);
        assert_eq!(layout.place(glyph(0, 68.)), shift);
        assert_eq!(layout.place(glyph(b'd', 77.)), shift);
        assert_eq!(layout.place(glyph(b'e', 112.)), 0.);
    }
}
