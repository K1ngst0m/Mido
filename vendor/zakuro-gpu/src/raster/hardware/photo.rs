//! A title freezes its picture behind a menu by copying the frame into a
//! padded texture and halving that in place. On the console the result is as
//! fine as the screen is drawn. Drawn scaled, it is a blur. Keep the frame
//! as it was drawn, and read it wherever the frozen picture is read.
use super::*;

const WIDE: u32 = 512;
const SIDE: u32 = WIDE / 2;
/// The part of the padded texture the frame fills.
const FRAME: (u32, u32) = (480, 400);

#[derive(Default)]
pub(super) struct Photo {
    pub image: Option<Image>,
    addr: u32,
    /// What memory holds while the picture stands, empty without one.
    bytes: Vec<u8>,
    /// The texels last found to be those bytes. Holding them keeps the
    /// address from going to another texture.
    texels: Option<Arc<[[u8; 4]]>>,
    /// The title goes on halving, so what it wants is a glow.
    glows: bool,
}

impl Photo {
    pub fn forget(&mut self) {
        self.bytes = Vec::new();
        self.texels = None;
    }

    fn shows(&self, bound: &BoundTexture) -> bool {
        self.texels.as_ref().is_some_and(|t| Arc::ptr_eq(t, &bound.texels))
    }
}

impl Hardware {
    /// Whether a transfer freezes the frame. The CPU then does it, and hands
    /// the bytes it wrote to `developed`.
    pub(crate) fn photograph(&mut self, t: &Transfer) -> Result<bool, String> {
        let in_place = t.input == t.output
            && t.scale == (2, 2)
            && !t.flip
            && !t.input_linear
            && t.output_tiled
            && (t.input_format, t.output_format) == (ColorFormat::Rgb565, ColorFormat::Rgb565);
        if in_place && t.input == self.photo.addr && t.input_width == SIDE {
            self.photo.glows = true;
            self.photo.forget();
        }
        if !in_place
            || self.scale == 1
            || self.photo.glows
            || t.input_width != WIDE
            || (t.output_width, t.output_height) != (SIDE, SIDE)
            || t.copy != (SIDE, SIDE)
        {
            return Ok(false);
        }
        let Some(source) = self.surfaces.iter().position(|s| {
            s.addr == t.input
                && (s.width, s.height) == (WIDE, FRAME.1)
                && s.tiled
                && s.kind == Kind::Color(ColorFormat::Rgb565)
                && s.dirty == Some((0, s.height))
                && s.stale.is_none()
                && s.cleared.is_none()
        }) else {
            return Ok(false);
        };
        self.photo.forget();
        self.begin()?;
        self.end_rendering();
        let n = self.scale;
        if self.photo.image.is_none() {
            let usage = vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST;
            let image = self.image(WIDE * n, WIDE * n, COLOR_FORMAT, usage, vk::ImageAspectFlags::COLOR)?;
            self.photo.image = Some(image);
        }
        let image = self.photo.image.as_ref().unwrap();
        let (view, image) = (image.view, image.image);
        // The rows of a texture run the other way from a surface's.
        let format = format_index(ColorFormat::Rgb565);
        let (width, rows) = ((WIDE * n) as i32, (FRAME.1 * n) as i32);
        let constants = [width, rows, rows, rows, 1, 1, 1, format, format, 0, rows, 0];
        let from = self.surfaces[source].image.view;
        self.dispatch_transfer((from, view), constants, (WIDE * n, FRAME.1 * n))?;
        // Samples along the frame's edges reach one texel past it.
        let layers = vk::ImageSubresourceLayers::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .layer_count(1);
        let copy = |from: (u32, u32), to: (u32, u32), size: (u32, u32)| {
            let at = |(x, y): (u32, u32)| vk::Offset3D { x: (x * n) as i32, y: (y * n) as i32, z: 0 };
            vk::ImageCopy::default()
                .src_subresource(layers)
                .dst_subresource(layers)
                .src_offset(at(from))
                .dst_offset(at(to))
                .extent(vk::Extent3D { width: size.0 * n, height: size.1 * n, depth: 1 })
        };
        let (w, h) = FRAME;
        for region in [copy((w - 1, 0), (w, 0), (1, h)), copy((0, h - 1), (0, h), (w + 1, 1))] {
            self.barrier();
            // SAFETY: recording outside a render pass, between parts of one
            // image in GENERAL that do not overlap and lie inside it.
            unsafe {
                self.device.cmd_copy_image(
                    self.commands,
                    image,
                    vk::ImageLayout::GENERAL,
                    image,
                    vk::ImageLayout::GENERAL,
                    &[region],
                );
            }
            self.unfenced = true;
        }
        self.uploads = true;
        self.photo.addr = t.input;
        self.bloom.chain = None;
        self.halves.current = None;
        Ok(true)
    }

    /// What the CPU left in memory of the frame `photograph` kept.
    pub(crate) fn developed(&mut self, bytes: &[u8]) {
        self.photo.bytes = bytes.to_vec();
    }

    /// Look at the texture a unit reads from memory. Once memory changed, the
    /// picture is gone for good.
    pub(in crate::raster) fn recognise<M: GpuMemory>(&mut self, memory: &mut M, texture: &DrawnTexture, bound: &BoundTexture) {
        let photo = &mut self.photo;
        if photo.bytes.is_empty()
            || texture.addr != photo.addr
            || (texture.width, texture.height, bound.levels) != (SIDE, SIDE, 1)
            || texture.format != ColorFormat::Rgb565
            || photo.shows(bound)
        {
            return;
        }
        let same = match memory.slice(photo.addr, photo.bytes.len()) {
            Some(now) => now == &photo.bytes[..],
            None => {
                let mut now = vec![0; photo.bytes.len()];
                memory.read(photo.addr, &mut now);
                now == photo.bytes
            }
        };
        if same {
            photo.texels = Some(bound.texels.clone());
        } else {
            photo.forget();
        }
    }

    pub(super) fn photo_view(&self, bound: &BoundTexture) -> Option<vk::ImageView> {
        if bound.replacement.is_some() || !self.photo.shows(bound) {
            return None;
        }
        self.photo.image.as_ref().map(|image| image.view)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Vram;
    use super::*;

    fn half(n: u32) -> Transfer {
        Transfer {
            input: 0,
            output: 0,
            input_width: n * 2,
            output_width: n,
            output_height: n,
            copy: (n, n),
            scale: (2, 2),
            flip: false,
            input_linear: false,
            output_tiled: true,
            input_format: ColorFormat::Rgb565,
            output_format: ColorFormat::Rgb565,
        }
    }

    fn drawn(gpu: &mut Hardware, mem: &mut Vram) {
        gpu.begin().unwrap();
        let kind = Kind::Color(ColorFormat::Rgb565);
        let index = gpu.surface(mem, 0, (WIDE, FRAME.1), kind, true, SurfaceRead::All).unwrap();
        gpu.surfaces[index].changed();
    }

    fn bound() -> BoundTexture {
        BoundTexture {
            layer: 0,
            texels: vec![[0; 4]; (SIDE * SIDE) as usize].into(),
            drawn: None,
            linear: true,
            wrap_s: Wrap::ClampToEdge,
            wrap_t: Wrap::ClampToEdge,
            width: SIDE,
            height: SIDE,
            border: [0.; 4],
            replacement: None,
            levels: 1,
            lod: Default::default(),
        }
    }

    #[test]
    fn a_frozen_frame_stays_sharp_until_memory_changes() {
        let texture = DrawnTexture { addr: 0, width: SIDE, height: SIDE, format: ColorFormat::Rgb565 };
        for scale in [1, 2] {
            let Ok(mut gpu) = Hardware::new() else { return };
            gpu.set_scale(scale);
            let mut mem = Vram(vec![7; (WIDE * WIDE * 2) as usize]);
            drawn(&mut gpu, &mut mem);
            // At the console's size the console's own picture is right.
            assert_eq!(gpu.photograph(&half(SIDE)).unwrap(), scale > 1);
            if scale == 1 {
                continue;
            }
            let bytes = vec![7; (SIDE * SIDE * 2) as usize];
            gpu.developed(&bytes);
            let (first, other) = (bound(), bound());
            assert!(gpu.photo_view(&first).is_none(), "not looked at yet");
            gpu.recognise(&mut mem, &DrawnTexture { addr: 128, ..texture }, &first);
            assert!(gpu.photo_view(&first).is_none(), "another texture");
            gpu.recognise(&mut mem, &texture, &first);
            assert!(gpu.photo_view(&first).is_some());
            assert!(gpu.photo_view(&other).is_none());
            mem.0[4000] = 8;
            gpu.recognise(&mut mem, &texture, &other);
            assert!(gpu.photo_view(&first).is_none() && gpu.photo_view(&other).is_none());
            mem.0[4000] = 7;
            gpu.recognise(&mut mem, &texture, &other);
            assert!(gpu.photo_view(&other).is_none(), "gone for good");
        }
    }

    #[test]
    fn a_title_that_goes_on_halving_keeps_its_glow_on_the_gpu() {
        let Ok(mut gpu) = Hardware::new() else { return };
        gpu.set_scale(2);
        let mut mem = Vram(vec![7; (WIDE * WIDE * 2) as usize]);
        drawn(&mut gpu, &mut mem);
        // Halved into other memory, as in a battle.
        assert!(!gpu.photograph(&Transfer { output: 0x10_0000, ..half(SIDE) }).unwrap());
        assert!(gpu.photograph(&half(SIDE)).unwrap());
        gpu.developed(&[7; 8]);
        assert!(!gpu.photograph(&half(SIDE / 2)).unwrap());
        assert!(gpu.photo.bytes.is_empty());
        assert!(!gpu.photograph(&half(SIDE)).unwrap(), "every later frame");
    }
}
