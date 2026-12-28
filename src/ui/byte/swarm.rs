//! Current Swarm evidence, separate from the local activity journal.
//! Keep only a baseline and the latest summary; no remote work or identities
//! survive a mode change. All totals come from the dashboard's aligned frame.
use super::*;
use crate::swarm::{Reading, aggregate::Totals};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Question {
    Recap,
    Cpu,
    Memory,
    Io,
    Apps,
    Change,
    Coverage,
    Help,
}
impl Question {
    pub(super) fn parse(text: &str) -> Self {
        let words: Vec<_> = text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect();
        let has = |items: &[&str]| words.iter().any(|w| items.contains(&w.as_str()));
        if has(&["change", "changed", "trend", "rising", "falling"]) {
            Self::Change
        } else if has(&["app", "apps", "process", "processes", "who"]) {
            Self::Apps
        } else if has(&["memory", "ram", "pressure"]) {
            Self::Memory
        } else if has(&["cpu", "core", "cores", "headroom", "load", "busy"]) {
            Self::Cpu
        } else if has(&["disk", "network", "traffic", "io", "burst", "bursts"]) {
            Self::Io
        } else if has(&["hosts", "contributors", "missing", "coverage", "connected"]) {
            Self::Coverage
        } else if has(&["recap", "summary", "swarm", "status"]) {
            Self::Recap
        } else {
            Self::Help
        }
    }
}

pub(in crate::ui) struct Host {
    pub name: String,
    pub reading: Reading,
}
pub(in crate::ui) struct Snapshot {
    pub revision: (u64, bool, bool, u16),
    pub at: Option<Instant>,
    pub continuity: u64,
    pub totals: Totals,
    pub expected: usize,
    pub excluded: usize,
    pub contributors: String,
    pub hosts: Vec<Host>,
    pub process: Option<String>,
    pub process_hosts: u32,
}
pub(super) struct State {
    pub snapshot: Snapshot,
    pub scene: Report,
    baseline: Option<(Instant, Totals)>,
    change: String,
    pub saved: (Conversation, usize, f64),
}
impl State {
    pub(super) fn new(snapshot: Snapshot, saved: (Conversation, usize, f64)) -> Self {
        let baseline = snapshot.at.map(|at| (at, snapshot.totals));
        let mut scene = Report::default();
        scene.cpu = snapshot.totals.reading.cpu.map(f64::from);
        Self {
            snapshot,
            scene,
            baseline,
            change: "I need more consecutive Swarm readings to compare changes.".into(),
            saved,
        }
    }
    pub(super) fn update(&mut self, snapshot: Snapshot) -> f64 {
        let sample_gap = snapshot
            .at
            .zip(self.snapshot.at)
            .map_or(0., |(at, before)| {
                at.saturating_duration_since(before).as_secs_f64()
            });
        let comparable = snapshot.continuity == self.snapshot.continuity
            && snapshot.totals.coverage == self.snapshot.totals.coverage
            && snapshot.totals.capacities == self.snapshot.totals.capacities
            && snapshot.totals.reading.memory.map(|v| v[1])
                == self.snapshot.totals.reading.memory.map(|v| v[1])
            && snapshot.expected == self.snapshot.expected
            && snapshot.excluded == self.snapshot.excluded
            && snapshot.contributors == self.snapshot.contributors
            && sample_gap <= 7.5
            && !snapshot.revision.1
            && !self.snapshot.revision.1;
        if !comparable {
            self.change = if snapshot.totals.coverage != self.snapshot.totals.coverage {
                format!(
                    "Swarm resource coverage changed: {} reporting hosts, CPU {}, RAM {}. I’m starting a fresh comparison.",
                    snapshot.totals.coverage.active.count_ones(),
                    snapshot.totals.coverage.cpu.count_ones(),
                    snapshot.totals.coverage.memory.count_ones()
                )
            } else {
                "Swarm sampling or capacity changed. I’m starting a fresh comparison.".into()
            };
            self.baseline = snapshot.at.map(|at| (at, snapshot.totals));
        } else if sample_gap > 0.
            && let Some(current) = snapshot.at
        {
            let (start, base) = self.baseline.get_or_insert((current, snapshot.totals));
            let seconds = current.saturating_duration_since(*start).as_secs_f64();
            if seconds >= 10. {
                self.change = match base.reading.cpu.zip(snapshot.totals.reading.cpu) {
                    Some((before, now)) if (now - before).abs() >= 5. => format!(
                        "Swarm CPU {} {:.0} points over {} with the same contributors.",
                        if now > before { "rose" } else { "fell" },
                        (now - before).abs(),
                        elapsed(seconds)
                    ),
                    Some(_) => format!(
                        "Swarm CPU is within 5 points of its reading {} earlier, with the same contributors.",
                        elapsed(seconds)
                    ),
                    None => "CPU comparisons need consecutive readings with known capacity.".into(),
                };
                if seconds >= 60. {
                    self.baseline = Some((current, snapshot.totals));
                }
            }
        }
        self.scene.cpu = snapshot.totals.reading.cpu.map(f64::from);
        self.snapshot = snapshot;
        if comparable { sample_gap } else { 0. }
    }
    fn coverage(&self) -> String {
        let s = &self.snapshot;
        let c = s.totals.coverage;
        let mut text = format!(
            "{}/{} Swarm hosts reporting. CPU: {}; RAM: {}; disk: {}; network: {}.",
            c.active.count_ones(),
            s.expected,
            c.cpu.count_ones(),
            c.memory.count_ones(),
            c.disk.count_ones(),
            c.network.count_ones()
        );
        if s.excluded > 0 {
            text.push_str(&format!(" {} overlapping guest(s) excluded.", s.excluded));
        }
        if c.active.count_ones() < s.expected as u32 {
            text.push_str(" Missing hosts are not idle.");
        }
        text
    }
    fn cpu(&self) -> String {
        let s = &self.snapshot;
        let Some((cpu, capacity)) = s.totals.reading.cpu.zip(s.totals.reading.capacity) else {
            return "Swarm CPU needs fresh readings with known logical CPU capacity. Missing hosts are not idle.".into();
        };
        let mut text = format!(
            "Swarm CPU is {cpu:.0}% across {} reporting hosts; about {:.1} logical CPUs spare of {capacity:.1}.",
            s.totals.coverage.cpu.count_ones(),
            capacity * (1. - cpu / 100.)
        );
        if let Some(host) = s
            .hosts
            .iter()
            .filter(|h| h.reading.cpu.is_some())
            .max_by(|a, b| a.reading.cpu.unwrap().total_cmp(&b.reading.cpu.unwrap()))
            && let Some(load) = host.reading.cpu
            && load >= 80.
        {
            text.push_str(&format!(
                " {} is busy at {load:.0}% in its latest sample.",
                host.name
            ));
        }
        text
    }
    fn memory(&self) -> String {
        let s = &self.snapshot;
        let Some([used, total]) = s.totals.reading.memory.filter(|v| v[1] > 0) else {
            return "I have no fresh Swarm RAM totals yet.".into();
        };
        let mut text = format!(
            "Swarm RAM: {} used of {}, with {} available across {} reporting hosts.",
            amount(used),
            amount(total),
            amount(total.saturating_sub(used)),
            s.totals.coverage.memory.count_ones()
        );
        if let Some((host, pct)) = s
            .hosts
            .iter()
            .filter_map(|h| {
                h.reading
                    .memory
                    .filter(|v| v[1] > 0)
                    .map(|v| (h, v[0] as f64 / v[1] as f64 * 100.))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            && pct >= 85.
        {
            text.push_str(&format!(
                " {} has {pct:.0}% in use; occupancy alone does not measure memory pressure.",
                host.name
            ));
        }
        text
    }
    fn io(&self) -> String {
        let s = &self.snapshot;
        let rates = |pair: Option<[u64; 2]>, a: &str, b: &str| {
            pair.map_or_else(
                || "unavailable".into(),
                |v| format!("{a} {}/s, {b} {}/s", amount(v[0]), amount(v[1])),
            )
        };
        format!(
            "Swarm disk ({} hosts): {}. Network ({} hosts): {}. Internal transfers count at each end.",
            s.totals.coverage.disk.count_ones(),
            rates(s.totals.reading.disk, "read", "write"),
            s.totals.coverage.network.count_ones(),
            rates(s.totals.reading.network, "down", "up")
        )
    }
    // The dock has room for two lines per resource. Keep rates and units
    // together here, reserving the conversation and hover for explanations.
    fn summary(&self, q: Question) -> String {
        let s = &self.snapshot;
        let r = s.totals.reading;
        match q {
            Question::Cpu => match r.cpu.zip(r.capacity) {
                Some((cpu, capacity)) => format!(
                    "{cpu:.1}% used · {:.1} of {capacity:.1} logical CPUs free",
                    capacity * (1. - cpu / 100.)
                ),
                None => "Waiting for CPU capacity".into(),
            },
            Question::Memory => match r.memory {
                Some([used, total]) if total > 0 => format!(
                    "{} used · {} available",
                    amount(used),
                    amount(total.saturating_sub(used))
                ),
                _ => "Waiting for memory readings".into(),
            },
            Question::Io => {
                let pair = |v: Option<[u64; 2]>, a: &str, b: &str| match v {
                    Some([x, y]) => format!("{a} {}/s · {b} {}/s", amount(x), amount(y)),
                    None => format!("{a} — · {b} —"),
                };
                format!(
                    "{}\n{}",
                    pair(r.disk, "Read", "Write"),
                    pair(r.network, "Down", "Up")
                )
            }
            Question::Apps => s
                .process
                .clone()
                .unwrap_or_else(|| "No current process ranking".into()),
            _ => self.answer(q).text,
        }
    }
    pub(super) fn answer(&self, q: Question) -> Speech {
        let s = &self.snapshot;
        let text = match q {
            Question::Recap if s.totals.coverage.active == 0 => "Waiting for fresh Swarm readings. Unmeasured, disconnected and delayed hosts are not idle.".into(),
            Question::Recap => format!("{}/{} Swarm hosts reporting. {}", s.totals.coverage.active.count_ones(), s.expected, self.cpu()),
            Question::Cpu => self.cpu(),
            Question::Memory => self.memory(),
            Question::Io => self.io(),
            Question::Apps => match &s.process {
                Some(lead) => format!("Top sampled process · {lead}. Process samples cover {}/{} Swarm hosts. The ranking alone cannot establish the cause of a spike.", s.process_hosts, s.expected),
                None => "No current Swarm process ranking is available. Host load alone cannot identify an app.".into(),
            },
            Question::Change => self.change.clone(),
            Question::Coverage => self.coverage(),
            Question::Help => "Ask about Swarm CPU, headroom, RAM, I/O, processes, changes or contributors. These are current readings, not this Mac’s history.".into(),
        };
        Speech {
            text,
            focus: None,
            pose: usize::from(s.totals.reading.cpu.is_some_and(|v| v >= 80.)) * 2,
        }
    }
    pub(super) fn auto(&self, next: usize) -> Speech {
        self.answer(
            [
                Question::Recap,
                Question::Memory,
                Question::Coverage,
                Question::Io,
                Question::Change,
                Question::Apps,
            ][next % 6],
        )
    }
}

impl Byte {
    pub(in crate::ui) fn set_swarm(
        &mut self,
        view: Option<&super::super::swarm::View>,
        private: bool,
    ) {
        let Some(view) = view else {
            if let Some(state) = self.swarm.take() {
                (self.talk, self.next, self.turn) = state.saved;
                self.draft.clear();
                self.rebuild();
                self.update_patterns();
                self.speak(self.talk);
            }
            return;
        };
        let revision = view.byte_revision(private);
        if self
            .swarm
            .as_ref()
            .is_some_and(|state| state.snapshot.revision == revision)
        {
            return;
        }
        let snapshot = view.byte_snapshot(private);
        if let Some(state) = &mut self.swarm {
            self.turn += state.update(snapshot);
        } else {
            self.swarm = Some(State::new(snapshot, (self.talk, self.next, self.turn)));
            self.talk = Conversation::Auto;
            self.next = 0;
            self.turn = 0.;
            self.draft.clear();
        }
        if self.talk == Conversation::Auto && self.turn >= 18. {
            self.cycle();
        } else {
            self.speak(self.talk);
        }
    }

    pub(super) fn swarm_details(
        &mut self,
        ui: &mut Ui,
        p: &Painter,
        r: Rect,
        tight: bool,
        paused: bool,
    ) {
        let mut y = r.top();
        let width = (r.width() + 5.) / 3.;
        for (i, (label, q)) in [
            ("Recap", Question::Recap),
            ("Headroom", Question::Cpu),
            ("Changes", Question::Change),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = rect(r.left() + i as f32 * width, y, width - 5., 24.);
            if choice(
                ui,
                cell,
                "swarm-byte-prompt",
                label,
                self.talk == Conversation::Swarm(q),
            ) {
                self.speak(Conversation::Swarm(q));
            }
        }
        y += 39.;
        left(
            p,
            r.left(),
            y,
            if paused {
                "SWARM · AT PAUSE"
            } else {
                "SWARM · CURRENT READINGS"
            },
            pixel(19.),
            MINT,
        );
        y += 18.;
        let state = self.swarm.as_ref().unwrap();
        let counts = state.coverage();
        let text = p.layout(counts.clone(), sans(12.5), MUTED, r.width());
        p.galley(pos2(r.left(), y), text.clone(), MUTED);
        y += text.size().y + 10.;
        let mut picked = None;
        for (i, (title, q, color)) in [
            ("CPU & HEADROOM", Question::Cpu, MINT),
            ("RAM", Question::Memory, BLUE),
            ("DISK & NETWORK", Question::Io, CYAN),
            ("TOP PROCESS", Question::Apps, VIOLET),
        ]
        .into_iter()
        .enumerate()
        {
            let row_h = if tight { 54. } else { 67. };
            let row = rect(r.left(), y, r.width(), row_h);
            if row.bottom() > r.bottom() {
                break;
            }
            hline(p, row.left(), row.top(), row.width(), LINE);
            let response = click(ui, row, ("swarm-byte-resource", i));
            let clicked = response.clicked();
            if response.hovered() {
                fill(p, row, RAISED);
                response.on_hover_text(state.answer(q).text);
            }
            left(p, row.left(), row.top() + 13., title, pixel(17.), color);
            let mut job =
                epaint::text::LayoutJob::simple(state.summary(q), sans(12.), INK, row.width());
            job.wrap.max_rows = 2;
            p.galley(pos2(row.left(), row.top() + 25.), p.layout_job(job), INK);
            if clicked {
                picked = Some(q);
            }
            y += row_h;
        }
        if y + 32. < r.bottom() {
            let area = rect(r.left(), y + 6., r.width(), r.bottom() - y - 6.);
            let contributors = if state.snapshot.contributors.is_empty() {
                "No contributors yet".into()
            } else {
                format!("Reporting: {}", state.snapshot.contributors)
            };
            let response = ui.interact(
                area,
                ui.scope_id().with("byte-swarm-contributors"),
                Sense::hover(),
            );
            let mut job = epaint::text::LayoutJob::simple(
                contributors.clone(),
                sans(12.),
                MUTED,
                area.width(),
            );
            job.wrap.max_rows = 3;
            p.with_clip_rect(area)
                .galley(area.min, p.layout_job(job), MUTED);
            response.on_hover_text(format!("{contributors}\nCPU is capacity-weighted; RAM is summed. Headroom is measured, not reserved. Byte uses existing samples only and saves no extra data."));
        }
        if let Some(q) = picked {
            self.speak(Conversation::Swarm(q));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::swarm::aggregate::Coverage;

    fn snapshot(at: Instant, cpu: f32, revision: u64) -> Snapshot {
        let mut totals = Totals {
            reading: Reading {
                cpu: Some(cpu),
                capacity: Some(10.),
                memory: Some([4 << 30, 16 << 30]),
                ..Reading::default()
            },
            coverage: Coverage {
                active: 3,
                cpu: 3,
                memory: 1,
                ..Coverage::default()
            },
            ..Default::default()
        };
        totals.capacities[0] = 2.;
        totals.capacities[1] = 8.;
        Snapshot {
            revision: (revision, false, false, 3),
            at: Some(at),
            continuity: 0,
            totals,
            expected: 3,
            excluded: 1,
            contributors: "This Mac · Build".into(),
            hosts: vec![Host {
                name: "Build".into(),
                reading: Reading {
                    cpu: Some(90.),
                    memory: Some([9, 10]),
                    ..Reading::default()
                },
            }],
            process: None,
            process_hosts: 0,
        }
    }
    fn state(at: Instant) -> State {
        State::new(snapshot(at, 20., 1), (Conversation::Auto, 0, 0.))
    }

    #[test]
    fn cpu_uses_capacity_totals_and_reports_missing_hosts_without_calling_them_idle() {
        let state = state(Instant::now());
        let cpu = state.answer(Question::Cpu).text;
        assert!(cpu.contains("20%") && cpu.contains("8.0 logical CPUs spare of 10.0"));
        assert!(cpu.contains("Build is busy at 90%"));
        let coverage = state.answer(Question::Coverage).text;
        assert!(coverage.contains("2/3") && coverage.contains("CPU: 2; RAM: 1"));
        assert!(
            coverage.contains("1 overlapping") && coverage.contains("Missing hosts are not idle")
        );
        let memory = state.answer(Question::Memory).text;
        assert!(memory.contains("occupancy alone does not measure memory pressure"));
        assert!(
            state
                .answer(Question::Apps)
                .text
                .contains("cannot identify an app")
        );
    }

    #[test]
    fn dock_keeps_rates_and_capacity_visible_and_retains_detail_in_answers() {
        let mut state = state(Instant::now());
        assert_eq!(
            state.summary(Question::Cpu),
            "20.0% used · 8.0 of 10.0 logical CPUs free"
        );
        assert!(
            state
                .summary(Question::Memory)
                .contains("12.0 GiB available")
        );
        assert_eq!(
            state.summary(Question::Io),
            "Read — · Write —\nDown — · Up —"
        );
        state.snapshot.totals.reading.disk = Some([1 << 20, 3 << 20]);
        let io = state.summary(Question::Io);
        assert!(
            io.starts_with("Read 1.00 MiB/s · Write 3.00 MiB/s\n"),
            "{io}"
        );
        assert!(
            state
                .answer(Question::Io)
                .text
                .contains("Internal transfers")
        );
        let lead = "9.1% of Swarm CPU · Compile on Build";
        state.snapshot.process = Some(lead.into());
        state.snapshot.process_hosts = 1;
        assert_eq!(state.summary(Question::Apps), lead);
        assert!(
            state
                .answer(Question::Apps)
                .text
                .contains("1/3 Swarm hosts")
        );
        state.snapshot.totals.reading = Reading::default();
        assert!(state.summary(Question::Cpu).starts_with("Waiting"));
        assert!(state.summary(Question::Memory).starts_with("Waiting"));
    }

    #[test]
    fn changes_require_contiguous_same_capacity_and_contributors() {
        let start = Instant::now();
        let mut state = state(start);
        assert_eq!(
            state.update(snapshot(start + Duration::from_secs(5), 30., 2)),
            5.
        );
        assert_eq!(
            state.update(snapshot(start + Duration::from_secs(10), 40., 3)),
            5.
        );
        assert!(
            state
                .answer(Question::Change)
                .text
                .contains("rose 20 points over 10s")
        );
        let mut next = snapshot(start + Duration::from_secs(15), 70., 4);
        next.totals.capacities[1] = 16.;
        state.update(next);
        assert!(
            state
                .answer(Question::Change)
                .text
                .contains("fresh comparison")
        );
        let mut next = snapshot(start + Duration::from_secs(20), 70., 5);
        next.totals.coverage.cpu = 1;
        state.update(next);
        assert!(
            state
                .answer(Question::Change)
                .text
                .contains("coverage changed")
        );
        state.update(snapshot(start + Duration::from_secs(40), 10., 6));
        assert!(!state.answer(Question::Change).text.contains("fell"));
    }

    #[test]
    fn pauses_discontinuities_and_identity_changes_reset_comparisons() {
        let start = Instant::now();
        for kind in 0..3 {
            let mut state = state(start);
            let mut next = snapshot(start + Duration::from_secs(5), 80., 2);
            match kind {
                0 => next.revision.1 = true,
                1 => next.continuity += 1,
                _ => next.contributors = "This Mac · Other".into(),
            }
            assert_eq!(state.update(next), 0.);
            assert!(
                state
                    .answer(Question::Change)
                    .text
                    .contains("fresh comparison")
            );
        }
    }

    #[test]
    fn a_minute_of_samples_starts_a_new_cpu_comparison() {
        let start = Instant::now();
        let mut state = state(start);
        for step in 1..=14 {
            let cpu = if step <= 12 { 40. } else { 30. };
            state.update(snapshot(
                start + Duration::from_secs(step * 5),
                cpu,
                step + 1,
            ));
        }
        assert!(state.change.contains("fell 10 points over 10s"));
    }

    #[test]
    fn quiet_endpoint_comparison_does_not_claim_no_intermediate_spike() {
        let start = Instant::now();
        let mut state = state(start);
        state.update(snapshot(start + Duration::from_secs(5), 99., 2));
        state.update(snapshot(start + Duration::from_secs(10), 22., 3));
        assert!(
            state
                .answer(Question::Change)
                .text
                .contains("is within 5 points")
        );
        assert!(!state.answer(Question::Change).text.contains("stayed"));
    }

    #[test]
    fn questions_and_no_data_never_fall_back_to_local_journal() {
        let ctx = Context::default();
        let mut byte = Byte::new(&ctx, true, 900);
        let mut snapshot = snapshot(Instant::now(), 0., 1);
        snapshot.totals = Totals::default();
        byte.swarm = Some(State::new(
            snapshot,
            (Conversation::Question(Ask::Energy), 4, 7.),
        ));
        byte.draft = "RAM pressure".into();
        byte.ask();
        assert!(matches!(byte.talk, Conversation::Swarm(Question::Memory)));
        assert!(byte.speech.text.contains("no fresh Swarm RAM"));
        byte.draft = "temperature 30m".into();
        byte.ask();
        assert!(matches!(byte.talk, Conversation::Swarm(Question::Help)));
        assert_eq!(byte.window, 900);
        byte.set_swarm(None, false);
        assert!(byte.swarm.is_none());
        assert!(matches!(byte.talk, Conversation::Question(Ask::Energy)));
        assert_eq!((byte.next, byte.turn), (4, 7.));
        assert!(!byte.speech.text.contains("Swarm"));
    }
}
