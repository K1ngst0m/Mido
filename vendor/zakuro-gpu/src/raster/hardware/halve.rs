//! In-place mip transfers of the padded light buffer. A square transfer
//! can read through the end of the image into an adjacent tiled target.
//! Account for every byte, including padding, or let the CPU do the copy.
use super::*;

const WIDE: u32 = 512;
const HEIGHT: u32 = 400;
const TAIL: u32 = WIDE * (WIDE - HEIGHT) * 2;

#[derive(Default)]
pub(super) struct Halves {
    pub pipeline: Option<Compute>,
    pub images: [Option<Image>; 3],
    // Surface index, content generation and side of the last native mip.
    pub current: Option<(usize, u64, u32)>,
}

const BINDINGS: [vk::DescriptorType; 4] = [
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::STORAGE_IMAGE,
    vk::DescriptorType::STORAGE_BUFFER,
];

fn intact<M: GpuMemory>(s: &Surface, memory: &mut M) -> bool {
    s.dirty == Some((0, s.height))
        && s.stale.is_none()
        && s.cleared.is_none()
        && (s
            .watch
            .is_some_and(|stamp| memory.unchanged(s.addr, s.size(), stamp))
            || memory
                .slice(s.addr, s.size() as usize)
                .is_some_and(|bytes| s.shadows(0..bytes.len(), bytes)))
}

impl Hardware {
    pub(super) fn prepare_halves(&mut self) -> Result<(), String> {
        if self.halves.pipeline.is_none() {
            let code = include_bytes!("../../../shaders/halve.comp.spv");
            self.halves.pipeline = Some(self.compute(code, &BINDINGS, 12)?);
        }
        Ok(())
    }

    /// This is a snapshot for the specific additive draw. Any other
    /// interpretation, including a later mip request, reads the updated
    /// wide surface in the ordinary way.
    pub(super) fn glow_image(&self, t: &DrawnTexture) -> Option<&Image> {
        let (index, generation, 64) = self.halves.current? else {
            return None;
        };
        let surface = &self.surfaces[index];
        if t.addr == surface.addr
            && t.format == ColorFormat::Rgb565
            && (t.width, t.height) == (64, 64)
            && surface.generation == generation
            && surface.stale.is_none()
            && surface.cleared.is_none()
            && surface.dirty.is_some()
        {
            self.halves.images[2].as_ref()
        } else {
            None
        }
    }

    /// The caller checked the transfer format, scale and power-of-two
    /// sequence. No other surface may own any of the bytes we're replacing.
    pub(super) fn halve_in_place<M: GpuMemory>(
        &mut self,
        memory: &mut M,
        source: usize,
        t: &Transfer,
    ) -> Result<bool, String> {
        let n = t.output_width;
        let slot = match n {
            256 => 0,
            128 => 1,
            64 => 2,
            _ => return Ok(false),
        };
        let s = &self.surfaces[source];
        if self.halves.pipeline.is_none()
            || s.addr != t.input
            || t.output != t.input
            || (s.width, s.height) != (WIDE, HEIGHT)
            || !s.tiled
            || s.kind != Kind::Color(ColorFormat::Rgb565)
            || (slot != 0 && self.halves.current != Some((source, s.generation, n * 2)))
            || !intact(s, memory)
        {
            return Ok(false);
        }
        let wide = s.image.view;
        let Some(tail) = s.addr.checked_add(s.size()) else {
            return Ok(false);
        };
        let mut adjacent = wide;
        let mut gap = if slot == 0 { TAIL } else { 0 };
        let Some(end) = tail.checked_add(gap) else {
            return Ok(false);
        };
        for (index, other) in self.surfaces.iter().enumerate() {
            if source == index || !other.dirty_overlaps(s.addr, end - s.addr) {
                continue;
            }
            if gap != TAIL
                || other.addr < tail
                || other.addr >= end
                || (other.addr - tail) % 4 != 0
                || !other.tiled
                || other.kind != Kind::Color(ColorFormat::Rgba8)
                || (other.width, other.height) != (WIDE, WIDE)
                || !intact(other, memory)
            {
                return Ok(false);
            }
            gap = other.addr - tail;
            adjacent = other.image.view;
        }
        let data = if gap == 0 {
            &[0; 4][..]
        } else if let Some(bytes) = memory.slice(tail, gap as usize) {
            bytes
        } else {
            return Ok(false);
        };
        self.begin()?;
        self.end_rendering();
        let size = data.len() as u64;
        let offset = self.stage(size, self.storage_alignment)?;
        self.ring(offset, size).copy_from_slice(data);
        if self.halves.images[slot].is_none() {
            let usage = vk::ImageUsageFlags::STORAGE
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC;
            self.halves.images[slot] =
                Some(self.image(n, n, COLOR_FORMAT, usage, vk::ImageAspectFlags::COLOR)?);
        }
        self.mark(Work::Transfer, false);
        let pipe = self.halves.pipeline.as_ref().unwrap();
        let (pipeline, layout) = (pipe.pipeline, pipe.layout);
        let mip = self.halves.images[slot].as_ref().unwrap().view;
        let images = [wide, mip, adjacent].map(|view| {
            [vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::GENERAL)]
        });
        let buffer = [vk::DescriptorBufferInfo::default()
            .buffer(self.ring.buffer)
            .offset(offset)
            .range(size)];
        let writes: [_; 4] = std::array::from_fn(|i| {
            let write = vk::WriteDescriptorSet::default()
                .dst_binding(i as u32)
                .descriptor_type(BINDINGS[i]);
            if i == 3 {
                write.buffer_info(&buffer)
            } else {
                write.image_info(&images[i])
            }
        });
        self.barrier();
        // SAFETY: recording outside a render pass, with storage views in
        // GENERAL and an aligned, nonempty region of this batch's ring.
        unsafe {
            self.device
                .cmd_bind_pipeline(self.commands, vk::PipelineBindPoint::COMPUTE, pipeline);
            self.push.cmd_push_descriptor_set(
                self.commands,
                vk::PipelineBindPoint::COMPUTE,
                layout,
                0,
                &writes,
            );
        }
        for store in [0, 1] {
            let args = [self.scale, gap / 4, store].map(u32::to_ne_bytes);
            // SAFETY: all sides are multiples of eight. Finish reading
            // the old tiles before writing the same guest range.
            unsafe {
                self.device.cmd_push_constants(
                    self.commands,
                    layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    args.as_flattened(),
                );
                self.device.cmd_dispatch(self.commands, n / 8, n / 8, 1);
            }
            self.unfenced = true;
            self.barrier();
        }
        self.uploads = true;
        let changed = (0, n * n / WIDE);
        let surface = &mut self.surfaces[source];
        surface.drew(changed);
        surface.guard(memory);
        surface.guard_writes(memory);
        self.halves.current = Some((source, surface.generation, n));
        self.overdrawn(source, changed, None);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Vram(Vec<u8>);

    impl GpuMemory for Vram {
        fn read(&mut self, at: u32, out: &mut [u8]) {
            out.copy_from_slice(self.slice(at, out.len()).unwrap());
        }

        fn write(&mut self, at: u32, data: &[u8]) {
            self.0[at as usize..][..data.len()].copy_from_slice(data);
        }

        fn slice(&mut self, at: u32, len: usize) -> Option<&[u8]> {
            self.0.get(at as usize..)?.get(..len)
        }
    }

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

    #[test]
    fn overlapping_halves_keep_every_guest_byte_even_across_a_second_render_target() {
        const LEN: usize = 512 * 400 * 2;
        for (scale, gap, last) in [(1, 0, 256), (2, 2176, 64), (3, TAIL, 128)] {
            let Ok(mut gpu) = Hardware::new() else { return };
            gpu.set_scale(scale);
            gpu.prepare_halves().unwrap();
            let adjacent = LEN + gap as usize;
            let mut state = 47u32;
            let mut expected: Vec<_> = (0..adjacent + 512 * 512 * 4)
                .map(|_| {
                    state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                    (state >> 24) as u8
                })
                .collect();
            let mut mem = Vram(expected.clone());
            gpu.begin().unwrap();
            for (addr, h, format, end) in [
                (0, 400, ColorFormat::Rgb565, LEN),
                (adjacent, 512, ColorFormat::Rgba8, expected.len()),
            ] {
                // Leave memory at the previous generation. In particular, the
                // padding after row 400 is only partly available to the CPU.
                mem.0[addr..end].fill(0);
                let index = gpu
                    .surface(
                        &mut mem,
                        addr as u32,
                        (512, h),
                        Kind::Color(format),
                        true,
                        SurfaceRead::All,
                    )
                    .unwrap();
                gpu.upload(index, &expected[addr..end], 0).unwrap();
                gpu.surfaces[index].changed();
            }
            gpu.submit().unwrap();
            assert!(gpu.last_submission().is_some());
            gpu.bloom.chain = Some(bloom::Chain::start(0, 0, 0));
            for n in [256, 128, 64] {
                let mut mip = vec![0; (n * n * 2) as usize];
                crate::halve_565(&expected, n * 2, &mut mip, n, (n, n));
                expected[..mip.len()].copy_from_slice(&mip);
                assert!(gpu.display_transfer(&mut mem, &half(n)).unwrap());
                assert_eq!(
                    gpu.last_submission(),
                    None,
                    "mip must not publish the previous LCD batch"
                );
                if n == last {
                    break;
                }
            }
            let texture = DrawnTexture {
                addr: 0,
                width: 64,
                height: 64,
                format: ColorFormat::Rgb565,
            };
            assert_eq!(gpu.holds_glow(&texture), last == 64);
            assert!(!gpu.holds_glow(&DrawnTexture {
                addr: 128,
                ..texture
            }));
            if last == 64 {
                gpu.surfaces[0].cleared = Some((0, 8));
                assert!(!gpu.holds_glow(&texture));
                gpu.surfaces[0].cleared = None;
            }
            assert_eq!(mem.0[0], 0);
            gpu.flush(&mut mem).unwrap();
            assert!(!gpu.holds_glow(&texture));
            if let Some(i) = expected.iter().zip(&mem.0).position(|(a, b)| a != b) {
                panic!(
                    "scale {scale} mip {last} byte {i}: got {} expected {}",
                    mem.0[i], expected[i]
                );
            }
        }
    }
}
