//! Predict fragment specializations before a scene change. These are the
//! masked register fields used by pipeline_for, never shader code or driver
//! cache bytes. A hint cannot change which pipeline a draw selects.
use super::*;
use std::fmt;

const LIMIT: usize = 96;

// First four fields repeat for each of the six texture combiners. The
// remaining five are update, texture config, lighting, alpha and depth.
// A placed vertex never sets the device-shaded bit in the depth field.
pub(super) const MASKS: [u32; 9] = [
    0x0fff_0fff,
    0x0077_7fff,
    0x000f_000f,
    0x0003_0003,
    0xff00,
    0x2707,
    1,
    0x71,
    1 | WRITES_DEPTH,
];

struct Profile<'a>(&'a PipelineKey);

impl fmt::Display for Profile<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", u8::from(self.0.depth))?;
        for word in &self.0.fragment[..FRAGMENT_CONSTANTS - 1] {
            write!(f, " {word:x}")?;
        }
        Ok(())
    }
}

pub(super) fn log_key(key: &PipelineKey) {
    if key.vertex == VertexStage::Placed
        && key.blend.is_none()
        && key.logic_op.is_none()
        && key.mask == 15
    {
        log::debug!(target:"zakuro_gpu::fragments", "{}", Profile(key));
    }
}

fn hint(line: &str, layered: bool) -> Option<PipelineKey> {
    let mut fields = line
        .strip_prefix('+')
        .unwrap_or(line)
        .split_ascii_whitespace();
    let depth = match fields.next()? {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    let mut fragment = [0; FRAGMENT_CONSTANTS];
    for (i, word) in fragment[..FRAGMENT_CONSTANTS - 1].iter_mut().enumerate() {
        *word = u32::from_str_radix(fields.next()?, 16).ok()?;
        let mask = MASKS[if i < 24 { i / 6 } else { i - 20 }];
        if *word & !mask != 0 {
            return None;
        }
    }
    if fields.next().is_some() {
        return None;
    }
    Some(PipelineKey {
        layered,
        depth,
        fragment,
        vertex: VertexStage::Placed,
        blend: None,
        logic_op: None,
        mask: 15,
    })
}

impl Hardware {
    fn accepts_hints(&self) -> bool {
        self.dynamic.blend
            && !self.waits
            && !self.generic
            && !self.compiler.threads.is_empty()
            && std::env::var_os("ZAKURO_FRAGMENT_HINTS").is_none_or(|v| v != "0")
    }

    pub(crate) fn warm_fragments(&mut self, profile: &str, layered: bool) {
        // Hybrid renderers use Placed even while large vertex programs are
        // being translated. Discrete GPUs normally use another vertex stage.
        if self.accepts_hints() && (!self.shades || self.meshes.is_some()) {
            self.compiler.predict(profile, layered, self.vertex_shader);
        }
    }

    pub(crate) fn warm_mesh(
        &mut self,
        profile: &str,
        layered: bool,
        load: impl FnOnce() -> Option<(ShaderUnit, [u32; SEMANTICS])>,
    ) {
        if !self.accepts_hints() || self.meshes.is_none() || !self.translates {
            return;
        }
        let keys = profile
            .lines()
            .filter(|line| line.starts_with('+'))
            .filter_map(|line| hint(line, layered))
            .take(LIMIT)
            .collect::<Vec<_>>();
        if keys.is_empty() {
            return;
        }
        let Some((unit, outputs)) = load() else {
            return;
        };
        let program = (unit.fingerprint(), unit.entry_point, outputs, None);
        if !self.translated.contains_key(&program) {
            self.warm
                .anticipate(program, &unit, keys, &mut self.compiler);
        }
    }
}

impl Compiler {
    fn predict(&mut self, profile: &str, layered: bool, module: vk::ShaderModule) {
        self.predict_keys(
            profile.lines().filter_map(|line| hint(line, layered)),
            module,
        );
    }

    pub(super) fn predict_keys(
        &mut self,
        keys: impl Iterator<Item = PipelineKey>,
        module: vk::ShaderModule,
    ) {
        let mut jobs = Vec::new();
        for key in keys.take(LIMIT) {
            if self.asked.insert(key) {
                self.predicted.insert(key);
                jobs.push(Job::Compile(key, module));
            }
        }
        if jobs.is_empty() {
            return;
        }
        self.outstanding += jobs.len();
        // Workers pop from the back. Place the profile behind live requests,
        // preserving its priority order, and wake the existing compiler pool.
        let (queue, ready) = &*self.queue;
        queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .compiles
            .splice(0..0, jobs.into_iter().rev());
        ready.notify_all();
    }

    // A first draw can arrive before the hints finish. Give its existing
    // job the same priority a new pipeline request would have received.
    pub(super) fn prioritize_fragment(&mut self, key: PipelineKey) {
        if self.predicted.is_empty() || !self.predicted.remove(&key) {
            return;
        }
        let mut queue = self.queue.0.lock().unwrap_or_else(PoisonError::into_inner);
        let jobs = &mut queue.compiles;
        if let Some(i) = jobs
            .iter()
            .position(|j| matches!(j, Job::Compile(k, _) if *k == key))
        {
            let job = jobs.remove(i);
            jobs.push(job);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_hints_only_change_the_attachment_selected_by_the_caller() {
        let mut key = PipelineKey {
            vertex: VertexStage::Placed,
            layered: false,
            blend: None,
            logic_op: None,
            depth: true,
            mask: 15,
            fragment: [0; FRAGMENT_CONSTANTS],
        };
        key.fragment[0] = 0xe030e03;
        key.fragment[25..29].copy_from_slice(&[0x2001, 1, 0x61, 5]);
        let line = Profile(&key).to_string();
        assert_eq!(hint(&line, false), Some(key));
        assert_eq!(hint(&format!("+{line}"), false), Some(key));
        assert_eq!(hint(&format!("++{line}"), false), None);
        assert_eq!(
            hint(&line, true),
            Some(PipelineKey {
                layered: true,
                ..key
            })
        );
        assert_eq!(hint(&format!("{line} 0"), false), None);
        assert_eq!(hint(&line[..line.len() - 1], false), None);
        assert_eq!(hint("# header", false), None);
        assert_eq!(hint(&line.replace("e030e03", "xyz"), false), None);
        for i in 0..FRAGMENT_CONSTANTS - 1 {
            let mut bad = key;
            bad.fragment[i] |= 1 << 31;
            assert_eq!(hint(&Profile(&bad).to_string(), false), None);
        }
        key.fragment[28] |= 2;
        assert_eq!(hint(&Profile(&key).to_string(), false), None);
    }

    #[test]
    fn live_requests_precede_predictions_and_do_not_duplicate_them() {
        let queue = Queue {
            translations: VecDeque::new(),
            generic: VecDeque::new(),
            compiles: vec![],
            stopped: false,
            compiled: 0,
            saved: std::time::Instant::now(),
        };
        let mut c = Compiler {
            queue: Arc::new((Mutex::new(queue), Condvar::new())),
            made: mpsc::channel().1,
            outstanding: 0,
            asked: QuickSet::default(),
            predicted: QuickSet::default(),
            threads: vec![],
        };
        let module = vk::ShaderModule::null();
        let row = |n| format!("{n:x}{}", " 0".repeat(FRAGMENT_CONSTANTS - 2));
        let low = hint(&format!("1 {}", row(2)), false).unwrap();
        let live = PipelineKey {
            layered: true,
            ..low
        };
        c.queue
            .0
            .lock()
            .unwrap()
            .compiles
            .push(Job::Compile(live, module));
        let profile = format!("# comment\n0 {}\n1 {}", row(1), row(2));
        c.predict(&profile, false, module);
        c.predict(&profile, false, module);
        assert_eq!(c.outstanding, 2);
        let pop = || {
            let Some(Job::Compile(k, _)) = c.queue.0.lock().unwrap().compiles.pop() else {
                panic!()
            };
            k
        };
        assert_eq!(pop(), live);
        c.prioritize_fragment(low);
        c.prioritize_fragment(low);
        let mut q = c.queue.0.lock().unwrap();
        assert!(matches!(q.compiles.pop(), Some(Job::Compile(k, _)) if k == low));
        assert_eq!(q.compiles.len(), 1);
    }
}
