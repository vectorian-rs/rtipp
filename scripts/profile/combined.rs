// Included in the diagnostic sampler. Prepare invented kernel records outside the timed span.
pub struct Replay {
    sampler: Sampler,
    infos: Vec<Kinfo>,
    tasks: Vec<Task>,
    names: Vec<String>,
}

impl Replay {
    pub fn new() -> Self {
        let (infos, tasks, names) = fixture(false);
        let mut sampler = Sampler::new();
        sampler.timebase = Some((1, 1));
        Self {
            sampler,
            infos,
            tasks,
            names,
        }
    }

    pub fn capture(&mut self, step: usize, case: &str) -> Capture {
        let ticking = matches!(case, "tick" | "mixed" | "scroll");
        let now = 121 + if ticking { step as u64 * 3 } else { 0 };
        for (i, task) in self.tasks.iter_mut().enumerate() {
            let active = match case {
                "one" => i == 0,
                "offscreen" => i == 849,
                "mixed" | "scroll" => (i + step) % 10 == 0,
                _ => false,
            };
            if active {
                task.ptinfo.pti_total_user += 30_000_000 + i as u64 * 1000;
            }
            task.ptinfo.pti_threadnum = 2;
            task.ptinfo.pti_resident_size = (60 + i as u64) << 20;
        }
        let rows = self.sampler.process_rows(
            &self.infos,
            now * 1_000_000,
            3_000_000_000,
            3.,
            Some(&self.tasks),
        );
        assert_eq!(rows.len(), 850);
        assert!(self.sampler.candidates.is_empty());
        Capture {
            pool: std::mem::take(&mut self.sampler.pool),
            at: std::time::UNIX_EPOCH + std::time::Duration::from_secs(now),
            rows,
            cpu: Some(20.),
            used: 8 << 30,
            total: 32 << 30,
            overview: Overview {
                cores: vec![Some(20.); 10],
                ..Default::default()
            },
        }
    }

    pub fn check(&self, capture: &Capture) {
        for (i, r) in capture.rows.iter().enumerate() {
            assert_eq!(capture.name(r), self.names[i]);
            assert_eq!(r.pid as usize, i + 1);
            assert_eq!(r.cpu_time, Some(self.tasks[i].ptinfo.pti_total_user));
        }
    }
}
