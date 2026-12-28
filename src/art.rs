//! LZ11 decoding and clamped bilinear sampling for native HUD artwork.
use crate::cache::Assets;
use zakuro_fs::Title;
use zakuro_gpu::texture::TextureFormat;

pub fn read(title: &Title, path: &str) -> Option<Vec<u8>> {
    if let Some((_, replacement)) = title
        .layered
        .as_ref()
        .and_then(|l| l.modded_files(|p| p.eq_ignore_ascii_case(path)).pop())
    {
        return Some(replacement.to_vec());
    }
    let file = title.romfs.as_ref()?.lookup(path).ok()?;
    if file.data_size > 16 << 20 {
        return None;
    }
    Some(
        title
            .read_romfs(&file, 0, file.data_size as usize)?
            .to_vec(),
    )
}
pub fn texture(d: &[u8]) -> Option<(TextureFormat, u32, u32, &[u8])> {
    if d.len() < 128 || &d[..4] != b"STEX" {
        return None;
    }
    let (w, h) = (word(d, 12), word(d, 16));
    if !(8..=4096).contains(&w) || !(8..=4096).contains(&h) || w % 8 != 0 || h % 8 != 0 {
        return None;
    }
    let fmt = match (word(d, 20), word(d, 24)) {
        (0x8034, _) => TextureFormat::Rgba5551,
        (0x8033, _) => TextureFormat::Rgba4,
        (0x8363, _) => TextureFormat::Rgb565,
        (0x1401, 0x6752) => TextureFormat::Rgba8,
        (0x1401, 0x6758) => TextureFormat::La8,
        (0x1401, 0x675b) => TextureFormat::Etc1A4,
        (0x1401, 0x675a) => TextureFormat::Etc1,
        (0x1401, 0x6757) => TextureFormat::A8,
        _ => return None,
    };
    let pixels = d.get(word(d, 32) as usize..)?;
    let len = (w * h * fmt.bits_per_pixel() / 8) as usize;
    Some((fmt, w, h, pixels.get(..len)?))
}

pub fn premultiply(rgba: &mut [[u8; 4]]) {
    // Keep the original straight-to-premultiplied rounding, including
    // transparent sprite edges. Pixels are valid before handing back to skia.
    for [r, g, b, a] in rgba {
        let mul = |v: u8| ((v as u16 * u16::from(*a) + 127) / 255) as u8;
        *r = mul(*r);
        *g = mul(*g);
        *b = mul(*b);
    }
}

/// Decode the effective STEX into the same premultiplied bytes used by both
/// native compositors. Resolve any pack replacement *before* calling this.
pub fn decode_sheet(source: &[u8], cache: Option<(&Assets, &str)>) -> Option<(u32, u32, Vec<u8>)> {
    // Tiny sheets and uncompressed RGBA8 decode faster than validating
    // another file. Keep the cache for larger packed / compressed images.
    let cache = cache.filter(|_| {
        source.first() == Some(&17)
            || (source.len() >= 32768
                && texture(source)
                    .is_some_and(|(fmt, _, _, _)| !matches!(fmt, TextureFormat::Rgba8)))
    });
    let build = || -> Option<Vec<u8>> {
        let raw;
        let d = if source.first() == Some(&17) {
            raw = decompress(source)?;
            &raw[..]
        } else {
            source
        };
        let (fmt, w, h, pixels) = texture(d)?;
        let mut out = vec![0; (w * h * 4) as usize + 8];
        out.truncate(out.len() - 8);
        let rgba = out.as_chunks_mut::<4>().0;
        if !zakuro_gpu::raster::decode_texture(fmt, w, h, pixels, rgba) {
            return None;
        }
        premultiply(rgba);
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        Some(out)
    };
    let mut bytes = match cache {
        Some((a, key)) => a
            .bytes(key, &[b"stex-pma-v1", source], 4096 * 4096 * 4 + 8, || {
                build().ok_or_else(|| "Invalid STEX".into())
            })
            .ok()?,
        None => build()?,
    };
    let n = bytes.len().checked_sub(8)?;
    let (w, h) = (word(&bytes, n), word(&bytes, n + 4));
    if !(8..=4096).contains(&w) || !(8..=4096).contains(&h) || n != (w * h * 4) as usize {
        return None;
    }
    bytes.truncate(n);
    Some((w, h, bytes))
}

fn word(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(d[i..i + 4].try_into().unwrap())
}
pub fn decompress(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 4 || bytes[0] != 17 {
        return None;
    }
    let mut n = (word(bytes, 0) >> 8) as usize;
    let mut stream = bytes[4..].iter().copied().map(usize::from);
    if n == 0 {
        n = word(bytes.get(4..8)?, 0) as usize;
        stream.nth(3)?;
    }
    if n > 32 * 1024 * 1024 {
        return None;
    }
    let mut data = Vec::with_capacity(n);
    while data.len() < n {
        let flags = stream.next()?;
        for k in 0..8 {
            if data.len() >= n {
                break;
            }
            let b = stream.next()?;
            if flags & (128 >> k) == 0 {
                data.push(b as u8);
                continue;
            }
            let (len, tail) = match b >> 4 {
                0 => {
                    let b = (b << 8) + stream.next()?;
                    ((b >> 4) + 17, b & 15)
                }
                1 => {
                    let b = ((b & 15) << 16) + (stream.next()? << 8) + stream.next()?;
                    ((b >> 4) + 273, b & 15)
                }
                len => (len + 1, b & 15),
            };
            let distance = (tail << 8) + stream.next()? + 1;
            if distance > data.len() || len > n - data.len() {
                return None;
            }
            for _ in 0..len {
                data.push(data[data.len() - distance])
            }
        }
    }
    Some(data)
}
pub const UNIT: f32 = 1. / 255.;
pub type Axis = [(usize, f32); 2];

#[inline]
pub fn taps(at: usize, len: u32, scale: f32, offset: f32) -> Axis {
    let p = (at as f32 + 0.5) * scale + offset;
    let frac = (p + 0.5).fract();
    let index = |v: f32| (v as usize).min(len as usize - 1);
    [(index(p - 0.5), 1. - frac), (index(p - 0.5 + 1.), frac)]
}

#[inline]
pub fn over(out: &mut [u8; 4], s: [f32; 4], alpha: f32) {
    if s[3] == 0. {
        return;
    }
    let inv = 1. - s[3] * alpha;
    for k in 0..4 {
        let v = (out[k] as f32 * UNIT) * inv + s[k] * alpha;
        // At 1.5 * 2^23 the f32 spacing is one. Adding a byte
        // rounds to nearest-even and leaves it in the low eight bits.
        out[k] = (v * 255. + 12_582_912.).to_bits() as u8;
    }
}

#[inline]
pub fn blend(out: &mut [[u8; 4]], image: &[[f32; 4]], alpha: f32) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("avx2") {
        // SAFETY: checked above. No extra alignment or padding is required.
        return unsafe { blend_pairs(out, image, alpha) };
    }
    for (out, &s) in out.iter_mut().zip(image) {
        over(out, s, alpha);
    }
}

// Preserve the scalar order of operations through the final nearest-even
// conversion. In particular, do not fuse the two products into an FMA.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn blend_pairs(out: &mut [[u8; 4]], image: &[[f32; 4]], alpha: f32) {
    use std::arch::x86_64::*;
    let (pairs, tail) = out.as_chunks_mut::<2>();
    let (src, rest) = image.as_chunks::<2>();
    for (pixels, layer) in pairs.iter_mut().zip(src) {
        // SAFETY: Each layer is exactly eight floats. AVX2 was checked
        // before entering the row loop.
        unsafe {
            blend_two(pixels, _mm256_loadu_ps(layer.as_ptr().cast()), alpha);
        }
    }
    if let ([dst], [src]) = (tail, rest) {
        over(dst, *src, alpha);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
/// # Safety
/// Requires AVX2 on this CPU.
pub unsafe fn blend_two(pixels: &mut [[u8; 4]; 2], value: std::arch::x86_64::__m256, alpha: f32) {
    use std::arch::x86_64::*;
    // SAFETY: two RGBA pixels occupy exactly eight bytes. Transparent
    // pixels are premultiplied, so the same math is identity.
    unsafe {
        let s = _mm256_mul_ps(value, _mm256_set1_ps(alpha));
        let inv = _mm256_sub_ps(_mm256_set1_ps(1.), _mm256_permute_ps::<255>(s));
        let dst = _mm256_cvtepi32_ps(_mm256_cvtepu8_epi32(_mm_loadl_epi64(
            pixels.as_ptr().cast(),
        )));
        let v = _mm256_add_ps(
            _mm256_mul_ps(_mm256_mul_ps(dst, _mm256_set1_ps(UNIT)), inv),
            s,
        );
        let words = _mm256_castps_si256(_mm256_add_ps(
            _mm256_mul_ps(v, _mm256_set1_ps(255.)),
            _mm256_set1_ps(12_582_912.),
        ));
        let bytes = _mm256_shuffle_epi8(words, _mm256_set1_epi64x(0xffff_ffff_0c08_0400u64 as i64));
        let pair = _mm_unpacklo_epi32(
            _mm256_castsi256_si128(bytes),
            _mm256_extracti128_si256::<1>(bytes),
        );
        _mm_storel_epi64(pixels.as_mut_ptr().cast(), pair);
    }
}

// Process a pair of adjacent pixels per vector. Do not interpolate the
// horizontal pair separately: the reference multiplies the two weights
// before touching the source colour, then accumulates in raster order.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
/// # Safety
/// The caller must verify that AVX2 is available.
pub unsafe fn sample_pairs<const TILE: bool>(
    src: &[[u8; 4]],
    stride: usize,
    xs: &[Axis],
    ys: Axis,
    pixels: &mut [[u8; 4]],
    tile: &mut [[f32; 4]],
    alpha: f32,
) {
    use std::arch::x86_64::*;
    let row = |y: usize| &src[y * stride..][..stride];
    let sample = |row: &[[u8; 4]], (i, u): (usize, f32), (j, v): (usize, f32), wy: f32| {
        let px = _mm_set_epi32(0, 0, i32::from_ne_bytes(row[j]), i32::from_ne_bytes(row[i]));
        let rgba = _mm256_cvtepi32_ps(_mm256_cvtepu8_epi32(px));
        let wx = _mm256_set_m128(_mm_set1_ps(v), _mm_set1_ps(u));
        let weight = _mm256_mul_ps(wx, _mm256_set1_ps(wy));
        _mm256_mul_ps(weight, _mm256_mul_ps(rgba, _mm256_set1_ps(UNIT)))
    };
    let [(top, a), (bottom, b)] = ys;
    let (top, bottom) = (row(top), row(bottom));
    let pair = |&[x, y]: &[Axis; 2]| {
        let mut s = sample(top, x[0], y[0], a);
        s = _mm256_add_ps(s, sample(top, x[1], y[1], a));
        s = _mm256_add_ps(s, sample(bottom, x[0], y[0], b));
        _mm256_add_ps(s, sample(bottom, x[1], y[1], b))
    };
    let (pairs, tail) = xs.as_chunks::<2>();
    if TILE {
        for (xy, d) in pairs.iter().zip(tile.as_chunks_mut::<2>().0) {
            // SAFETY: two pixels occupy exactly eight floats.
            unsafe {
                _mm256_storeu_ps(d.as_mut_ptr().cast(), pair(xy));
            }
        }
    } else {
        for (xy, d) in pairs.iter().zip(pixels.as_chunks_mut::<2>().0) {
            // SAFETY: same AVX2 requirement and exactly two output pixels.
            unsafe {
                blend_two(d, pair(xy), alpha);
            }
        }
    }
    if let [x] = tail {
        let mut s = [0.; 4];
        // SAFETY: a clipped last column has just one complete RGBA pixel.
        unsafe {
            _mm_storeu_ps(s.as_mut_ptr(), _mm256_castps256_ps128(pair(&[*x, *x])));
        }
        if TILE {
            tile[xs.len() - 1] = s;
        } else {
            over(&mut pixels[xs.len() - 1], s, alpha);
        }
    }
}

use std::collections::HashMap;
use zakuro_gpu::pack::texture_id;

/// Title-owned base-level texture identities, including alternate costumes.
/// An unclassified material keeps the renderer's normal scene treatment.
pub fn layer_profile(profile: &str) -> HashMap<u64, u8> {
    profile
        .lines()
        .map(|line| {
            let (id, layer) = line.split_once(' ').expect("texture profile");
            (u64::from_str_radix(id, 16).unwrap(), layer.parse().unwrap())
        })
        .collect()
}

/// Fonts can be replaced by language packs. Classify their live CFNT pages,
/// including the last one, rather than depending on stock hashes.
pub fn font_layers(title: &Title, keys: &mut HashMap<u64, u8>) {
    let Some(rom) = &title.romfs else { return };
    let Ok(root) = rom.root() else { return };
    for (_, dir) in rom
        .subdirs(&root)
        .iter()
        .filter(|(_, d)| d.name.eq_ignore_ascii_case("font"))
    {
        for (_, file) in rom.files(dir) {
            if file.name.ends_with(".bcfnt") {
                if let Some(font) = read(title, &format!("{}/{}", dir.name, file.name)) {
                    glyph_pages(&font, keys);
                }
            }
        }
    }
}
fn glyph_pages(bytes: &[u8], keys: &mut HashMap<u64, u8>) -> Option<()> {
    let word = |at: usize| {
        Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
    };
    let sheet = word(36)?;
    let size = word(sheet + 4)?;
    let pages = word(sheet + 8)? & 65535;
    let start = word(sheet + 20)?;
    if size == 0 || pages == 0 {
        return None;
    }
    let end = start.checked_add(size.checked_mul(pages)?)?;
    for page in bytes.get(start..end)?.chunks_exact(size) {
        keys.insert(texture_id(page), 4);
    }
    Some(())
}

#[test]
fn all_font_sheets_are_ui() {
    let mut bytes = [0u8; 80];
    bytes[36] = 40;
    bytes[44] = 8;
    bytes[48] = 2;
    bytes[60] = 64;
    bytes[79] = 3;
    let mut keys = HashMap::new();
    glyph_pages(&bytes, &mut keys).unwrap();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[&texture_id(&bytes[72..])], 4);
    assert!(glyph_pages(&bytes[..79], &mut keys).is_none());
}
