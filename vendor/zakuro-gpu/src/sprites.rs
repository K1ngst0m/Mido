//! The small sprites a title lays on its lower screen (flashes, rings, sparks,
//! slashes, damage figures), kept where they were drawn so a host HUD can lay the same
//! ones over its own art.

use crate::pack::Pack;
use crate::registers::*;
use crate::texture::TextureFormat;
use crate::GpuMemory;
use std::collections::HashMap;
use std::sync::Arc;

/// One quad, its corners in the order of a triangle strip.
#[derive(Clone)]
pub struct Sprite {
    /// lower screen pixels, x right and y down
    pub corners: [[f32; 2]; 4],
    /// v = 1 is the first row of `pixels`
    pub uv: [[f32; 2]; 4],
    /// multiplies the texture
    pub color: [[f32; 4]; 4],
    pub size: [u32; 2],
    pub pixels: Arc<Vec<[u8; 4]>>,
    /// added to what's under it instead of blended over
    pub additive: bool,
    /// part of a damage or recovery figure, or of the word over one
    pub number: bool,
}

/// Title-specific geometry and texture identities. No capture runs by default.
#[derive(Clone, Copy, Default)]
pub struct SpriteCapture {
    pub portrait_size: [f32; 2],
    pub figure_hashes: &'static [u64],
}

/// A sprite's picture and its size.
type Image = (Arc<Vec<[u8; 4]>>, [u32; 2]);

/// Where clip space lands on the lower screen: for x and y, which clip axis
/// and which way.
#[derive(Clone, Copy)]
pub(crate) struct Mapping([(usize, f32); 2]);

// The screen lies on its side in the buffer.
const UPRIGHT: Mapping = Mapping([(1, -1.), (0, -1.)]);

impl Mapping {
    fn screen(self, clip: [f32; 4]) -> [f32; 2] {
        let w = if clip[3] == 0. { 1. } else { clip[3] };
        let [(i, a), (j, b)] = self.0;
        [160. + a * 160. * clip[i] / w, 120. + b * 120. * clip[j] / w]
    }

    // The one that puts these clip positions on these screen pixels, if any.
    fn fitting(clip: &[[f32; 4]], screen: &[[f32; 2]]) -> Option<Self> {
        [(0, 1), (1, 0)]
            .into_iter()
            .flat_map(|(i, j)| {
                [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)].map(|(a, b)| Mapping([(i, a), (j, b)]))
            })
            .find(|m| {
                clip.iter().zip(screen).all(|(&c, &s)| {
                    let at = m.screen(c);
                    (at[0] - s[0]).abs() < 1.5 && (at[1] - s[1]).abs() < 1.5
                })
            })
    }
}

#[derive(Default)]
pub(crate) struct Sprites {
    rules: SpriteCapture,
    mapping: Option<Mapping>,
    building: Vec<Sprite>,
    drawing_lower: bool,
    pub(crate) shown: Arc<Vec<Sprite>>,
    placing: Vec<[f32; 2]>,
    pub(crate) portraits: Vec<[f32; 2]>,
    textures: HashMap<(u64, u32, u32, u32), Image>,
    // This frame's textures, by address, size and format: a picture drawn by
    // many sprites is only read once.
    hashes: HashMap<[u32; 4], u64>,
    /// Sprites the upper screen goes without.
    pub(crate) omitted: &'static [Omission],
    drawing: Backdrop,
    // By the address each picture was sent to.
    sent: Vec<(u32, Backdrop)>,
}

/// What an upper screen picture has behind a menu.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Backdrop {
    /// The scene is a picture the title froze.
    pub frozen: bool,
    /// Squares and shades laid over it.
    pub tiles: u8,
    /// Someone stands on the page, as large as the screen is high.
    pub figure: bool,
}

/// Sprites of one picture to leave out of the upper screen.
#[derive(Debug, PartialEq)]
pub struct Omission {
    /// The FNV-1a hash of its data.
    pub picture: u64,
    /// Only the sprites that lie within these rows of the screen, from 0 at
    /// the top to 240.
    pub rows: [f32; 2],
}

fn upper(r: &[u32]) -> bool {
    let size = r[REG_FRAMEBUFFER_DIMENSIONS];
    ((size >> 12) & 0x3FF) + 1 == 400
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

fn lower(r: &[u32]) -> bool {
    let size = r[REG_FRAMEBUFFER_DIMENSIONS];
    (size & 0x7FF, ((size >> 12) & 0x3FF) + 1) == (240, 320)
}

impl Sprites {
    pub(crate) fn new(rules: SpriteCapture) -> Self {
        Self { rules, ..Self::default() }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self {
            omitted: self.omitted,
            ..Self::new(self.rules)
        };
    }

    /// Called for every draw: the lower screen's frame is over once drawing
    /// moves elsewhere.
    pub(crate) fn pass(&mut self, r: &[u32]) {
        if lower(r) {
            self.drawing_lower = true;
        } else if self.drawing_lower {
            self.drawing_lower = false;
            self.shown = Arc::new(std::mem::take(&mut self.building));
            self.portraits = std::mem::take(&mut self.placing);
            self.hashes.clear();
        }
    }

    /// Looks at a sprite draw of the upper screen.
    pub(crate) fn behind(&mut self, r: &[u32], vertices: &[[[f32; 4]; 16]]) {
        if vertices.len() != 4 || !upper(r) || r[REG_TEXTURE_CONFIG] & 1 == 0 {
            return;
        }
        match ((r[0x82] >> 16) & 0x7FF, r[0x82] & 0x7FF, r[0x8E] & 0xF) {
            (256, 256, 3) => self.drawing.frozen = true,
            (256, 64, 5) => self.drawing.tiles = self.drawing.tiles.saturating_add(1),
            // Cut into tiles, all at a depth of their own. Small signs share it.
            (256, 256, 13) => {
                let [first, last] = [vertices[0][0], vertices[3][0]];
                self.drawing.figure |= first[2] == 125. / 256. && last[0] - first[0] > 16.;
            }
            _ => (),
        }
    }

    /// Called for every draw of a mesh. The scene itself, over the frozen one:
    /// a title may draw both for a frame. Over squares it is only a figure on
    /// a page.
    pub(crate) fn mesh(&mut self, r: &[u32]) {
        if self.drawing.tiles == 0 && upper(r) {
            self.drawing.frozen = false;
        }
    }

    /// The picture drawn last goes to `address`.
    pub(crate) fn send(&mut self, address: u32) {
        let drawn = std::mem::take(&mut self.drawing);
        match self.sent.iter_mut().find(|(at, _)| *at == address) {
            Some((_, sent)) => *sent = drawn,
            None => {
                if self.sent.len() >= 16 {
                    self.sent.clear();
                }
                self.sent.push((address, drawn));
            }
        }
    }

    pub(crate) fn sent_to(&self, address: u32) -> Backdrop {
        let found = self.sent.iter().find(|(at, _)| *at == address);
        found.map_or_else(Backdrop::default, |(_, sent)| *sent)
    }

    /// Whether a sprite draw is of a picture the upper screen goes without.
    pub(crate) fn omits<M: GpuMemory>(
        &mut self,
        r: &[u32],
        memory: &mut M,
        vertex_shader: &crate::shader::ShaderUnit,
        vertices: &[[[f32; 4]; 16]],
    ) -> bool {
        if self.omitted.is_empty() || vertices.len() != 4 || !upper(r) {
            return false;
        }
        let (width, height) = ((r[0x82] >> 16) & 0x7FF, r[0x82] & 0x7FF);
        if !(8..=512).contains(&width) || !(8..=512).contains(&height) {
            return false;
        }
        let key = [r[0x85], width, height, r[0x8E] & 0xF];
        let hash = *self.hashes.entry(key).or_insert_with(|| {
            let format = TextureFormat::from_raw(key[3]);
            let mut data = vec![0; (width * height * format.bits_per_pixel() / 8) as usize];
            let at = memory.translate(key[0] << 3);
            memory.read(at, &mut data);
            fnv(&data)
        });
        let Some(omission) = self.omitted.iter().find(|o| o.picture == hash) else {
            return false;
        };
        let [top, bottom] = omission.rows;
        // This screen lies on its side as well.
        crate::raster::shade_sprite(r, vertex_shader, vertices).iter().all(|(clip, ..)| {
            let w = if clip[3] == 0. { 1. } else { clip[3] };
            (top..=bottom).contains(&(120. - 120. * clip[0] / w))
        })
    }

    /// Looks at a sprite draw of the lower screen before it's rasterized.
    pub(crate) fn see<M: GpuMemory>(
        &mut self,
        r: &[u32],
        memory: &mut M,
        vertex_shader: &crate::shader::ShaderUnit,
        vertices: &[[[f32; 4]; 16]],
        pack: Option<&Arc<Pack>>,
    ) {
        if !lower(r) || vertices.len() != 4 || r[REG_TEXTURE_CONFIG] & 1 == 0 {
            return;
        }
        let (width, height) = ((r[0x82] >> 16) & 0x7FF, r[0x82] & 0x7FF);
        let format = TextureFormat::from_raw(r[0x8E] & 0xF);
        // Effects are one unit square that the shader places, whatever their
        // picture. Everything else is laid out in screen pixels.
        let unit = vertices
            .iter()
            .all(|v| v[0][..2].iter().all(|n| (n.abs() - 0.5).abs() < 1e-3));
        if !unit {
            // The portrait geometry identifies where the title placed it and
            // how the screen lies.
            let [first, last] = [vertices[0][0], vertices[3][0]];
            let portrait = format == TextureFormat::Etc1A4
                && (last[0] - first[0] - self.rules.portrait_size[0]).abs() < 0.5
                && (last[1] - first[1] - self.rules.portrait_size[1]).abs() < 0.5;
            if portrait && self.placing.len() < 8 {
                self.placing.push([first[0], first[1]]);
                if self.mapping.is_none() {
                    let shaded = crate::raster::shade_sprite(r, vertex_shader, vertices);
                    let clip: Vec<_> = shaded.iter().map(|v| v.0).collect();
                    let placed: Vec<_> = vertices.iter().map(|v| [v[0][0], v[0][1]]).collect();
                    self.mapping = Mapping::fitting(&clip, &placed);
                }
            }
        }
        // The figures' sheets are 128 wide, with 8 bits of light and 8 of alpha.
        let figures = !unit
            && format == TextureFormat::La8
            && width == 128
            && (height == 64 || height == 128);
        if !unit && !figures {
            return;
        }
        if !(8..=512).contains(&width) || !(8..=512).contains(&height) || self.building.len() >= 256
        {
            return;
        }
        let shaded = crate::raster::shade_sprite(r, vertex_shader, vertices);
        let read = |memory: &mut M| {
            let mut data = vec![0; (width * height * format.bits_per_pixel() / 8) as usize];
            let at = memory.translate(r[0x85] << 3);
            memory.read(at, &mut data);
            data
        };
        let key = [r[0x85], width, height, r[0x8E] & 0xF];
        let mut data = Vec::new();
        let hash = match self.hashes.get(&key) {
            Some(&hash) => hash,
            None => {
                data = read(memory);
                let hash = fnv(&data);
                self.hashes.insert(key, hash);
                hash
            }
        };
        if !unit && !self.rules.figure_hashes.contains(&hash) {
            return;
        }
        let id = (hash, width, height, key[3]);
        let (pixels, size) = match self.textures.get(&id) {
            Some(image) => image.clone(),
            None => {
                if data.is_empty() {
                    data = read(memory);
                }
                // The texture pack's picture of it, if the player's pack has one.
                let material = pack.and_then(|pack| {
                    let found = pack.find(&data, format, width, height, &mut Vec::new())?;
                    Some((pack, found))
                });
                let replaced = material
                    .as_ref()
                    .and_then(|(pack, material)| pack.ui_picture(material, 256))
                    .and_then(|picture| {
                        let level = *picture.levels.first()?;
                        let len = (level.width * level.height) as usize * 4;
                        let texels = picture.texels.get(level.offset..level.offset + len)?;
                        let pixels = texels.as_chunks::<4>().0.to_vec();
                        Some((Arc::new(pixels), [level.width, level.height]))
                    });
                let image = match &replaced {
                    Some(image) => image.clone(),
                    None => {
                        let mut pixels = vec![[0; 4]; (width * height) as usize];
                        if !crate::raster::decode_texture(format, width, height, &data, &mut pixels)
                        {
                            return;
                        }
                        (Arc::new(pixels), [width, height])
                    }
                };
                // One still being read from the pack is asked for again.
                if material.is_none() || replaced.is_some() {
                    if self.textures.len() >= 256 {
                        self.textures.clear();
                    }
                    self.textures.insert(id, image.clone());
                }
                image
            }
        };
        let mapping = self.mapping.unwrap_or(UPRIGHT);
        let corners = std::array::from_fn(|i| mapping.screen(shaded[i].0));
        self.building.push(Sprite {
            corners,
            color: std::array::from_fn(|i| shaded[i].1),
            uv: std::array::from_fn(|i| shaded[i].2),
            size,
            pixels,
            additive: (r[REG_BLEND_FUNC] >> 20) & 0xF == 1,
            number: !unit,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_is_frozen_until_it_is_drawn_again() {
        let quad = |width: u32, height: u32, format| {
            let mut r = vec![0; 0x300];
            r[REG_FRAMEBUFFER_DIMENSIONS] = 480 | 399 << 12;
            r[REG_TEXTURE_CONFIG] = 1;
            (r[0x82], r[0x8E]) = (width << 16 | height, format);
            r
        };
        let (photo, tile) = (quad(256, 256, 3), quad(256, 64, 5));
        let mut s = Sprites::default();
        let sprite = |z: f32, wide: f32| {
            let mut v = [[[0f32; 4]; 16]; 4];
            v[0][0] = [200., 20., z, 1.];
            v[3][0] = [200. + wide, 60., z, 1.];
            v
        };
        let plain = sprite(0.25, 64.);
        // A figure on a page stands before the frozen scene.
        s.behind(&photo, &plain);
        s.behind(&tile, &plain);
        s.behind(&tile, &plain);
        s.mesh(&photo);
        s.send(1);
        assert_eq!(s.sent_to(1), Backdrop { frozen: true, tiles: 2, figure: false });
        // The scene covers it, on a screen of its own.
        s.behind(&photo, &plain);
        s.mesh(&photo);
        s.send(2);
        assert_eq!(s.sent_to(2), Backdrop::default());
        assert!(s.sent_to(1).frozen && !s.sent_to(3).frozen);
        // Neither the plates of a page nor small signs are someone.
        let piece = quad(256, 256, 13);
        for (z, wide, someone) in [(0.25, 64., false), (125. / 256., 7., false), (125. / 256., 64., true)] {
            s.behind(&piece, &sprite(z, wide));
            s.send(4);
            assert_eq!(s.sent_to(4).figure, someone);
        }
    }
}
