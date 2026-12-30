//! Short, in-memory history of measured group costs. No process identifiers,
//! commands or raw samples in the ring. Expanded panels share old frames.
use super::*;
use crate::{
    history::MAX_INTERVAL,
    process::tree::Totals as Cost,
    ui::{chart, glide::Mode},
};
use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(300);
const MAX_SERIES: usize = 192;

#[derive(Clone, Copy, Default)]
struct Reading {
    values: [Option<f32>; 4],
    partial: [bool; 4],
}

impl Reading {
    fn new(t: Cost, partial: bool) -> Self {
        let known = [t.cpu_count, t.memory_count, t.disk_count, t.power_count];
        let values = [t.cpu, t.memory as f32, t.disk_bps as f32, t.watts];
        Self {
            values: std::array::from_fn(|i| (known[i] > 0).then_some(values[i])),
            partial: known.map(|n| partial || n < t.count),
        }
    }
}

pub(in crate::ui) struct Frame {
    at: Instant,
    start: Instant,
    points: HashMap<Id, Reading>,
}

impl Frame {
    pub fn add(&mut self, key: Id, t: Cost, partial: bool) {
        if self.points.len() < MAX_SERIES {
            self.points.insert(key, Reading::new(t, partial));
        }
    }
}

#[derive(Default, Clone)]
pub(in crate::ui) struct History {
    frames: VecDeque<Arc<Frame>>,
}

impl History {
    #[cfg(test)]
    pub(super) fn samples(&self, key: Id) -> usize {
        self.frames
            .iter()
            .filter(|f| f.points.contains_key(&key))
            .count()
    }

    pub(super) fn record(&mut self, machines: &[Machine], add: impl FnOnce(&mut Frame)) {
        let Some(at) = machines.iter().filter_map(|m| m.observed).max() else {
            return;
        };
        self.record_at(at, add);
    }

    pub(in crate::ui) fn record_at(&mut self, at: Instant, add: impl FnOnce(&mut Frame)) {
        if self.frames.back().is_some_and(|f| at <= f.at) {
            return;
        }
        // Samplers on different machines can arrive milliseconds apart.
        // Keep the last combined reading per second. Sorts and paints add none.
        let start = if let Some(last) = self.frames.back()
            && at.duration_since(last.start) < Duration::from_secs(1)
        {
            self.frames.pop_back().unwrap().start
        } else {
            at
        };
        while self
            .frames
            .front()
            .is_some_and(|f| at.duration_since(f.at) > WINDOW)
        {
            self.frames.pop_front();
        }
        let mut f = Frame {
            at,
            start,
            points: HashMap::new(),
        };
        add(&mut f);
        self.frames.push_back(Arc::new(f));
    }

    /// How far the right edge trails the newest frame while charts glide.
    /// Frames arrive unevenly, so move at a steady pace one longest recent
    /// interval behind instead of playing each interval at its own speed.
    fn trail(&self, now: Instant) -> Option<Duration> {
        let newest = self.frames.back()?.at;
        let recent = self
            .frames
            .iter()
            .rev()
            .zip(self.frames.iter().rev().skip(1));
        let interval = recent
            .take(8)
            .map(|(b, a)| b.at.duration_since(a.at))
            .filter(|step| step.as_secs_f32() <= MAX_INTERVAL)
            .max()?;
        let delay = interval + Duration::from_millis(60);
        Some(delay.saturating_sub(now.saturating_duration_since(newest)))
    }

    // Leave the list header and at least two rows usable at small sizes.
    pub(in crate::ui) fn show(
        &self,
        ui: &Ui,
        area: Rect,
        key: Id,
        label: &str,
        cost: Cost,
        partial: bool,
    ) -> Rect {
        let height = (area.height() * 0.31)
            .clamp(82., 168.)
            .min(area.height() - 82.);
        if height < 62. {
            return area;
        }
        // Grow inward from the bottom, keeping the column controls and the
        // start of the list stationary when the selected task changes.
        let head = area.with_min_y(area.bottom() - height);
        self.draw(ui, head, key, label, cost, partial);
        area.with_max_y(head.top() - 7.)
    }

    pub(in crate::ui) fn draw(
        &self,
        ui: &Ui,
        head: Rect,
        key: Id,
        label: &str,
        cost: Cost,
        partial: bool,
    ) {
        let pal = palette(ui.ctx());
        let height = head.height();
        let p = ui.painter().with_clip_rect(head);
        let now = self.frames.back().map(|f| f.at);
        let mut samples = Vec::new();
        for f in &self.frames {
            let point = f.points.get(&key);
            if point.is_some() || !samples.is_empty() {
                samples.push((
                    now.unwrap().duration_since(f.at).as_secs_f32(),
                    point.copied().unwrap_or_default(),
                ));
            }
        }
        // A group opened from the tail may have no recent cached points.
        let latest = Reading::new(cost, partial);
        if let Some(last) = samples.last_mut() {
            last.1 = latest;
        } else {
            samples.push((0., latest));
        }
        let span = samples[0].0.max(1.);
        // Ages count from the newest frame, which may not have scrolled in.
        let trail = match Mode::get(ui.ctx()) {
            Mode::Glide if samples.len() > 1 => self.trail(Instant::now()),
            _ => None,
        };
        let shift = trail.unwrap_or_default().as_secs_f32();
        let seconds = if trail.is_some() {
            // Old frames leave beyond the left edge, not at it.
            let full = WINDOW.as_secs_f32() - 2. * MAX_INTERVAL;
            (samples[0].0 - shift).clamp(1., full)
        } else {
            span
        };
        if shift > 0. {
            ui.ctx()
                .request_repaint_after(Duration::from_secs_f32(seconds / 6000.));
        }
        let metrics: Vec<_> = (0..4)
            .filter(|&i| i < 2 || samples.iter().any(|(_, r)| r.values[i].is_some()))
            .collect();
        let gap = 10.;
        let width = (head.width() + gap) / metrics.len() as f32 - gap;
        let panel = |i: usize| {
            rect(
                head.left() + i as f32 * (width + gap),
                head.top() + 24.,
                width,
                height - 24.,
            )
        };
        let plot = |r: Rect| r.shrink2(vec2(11., 5.)).with_min_y(r.top() + 27.);
        let cursor = (0..metrics.len()).find_map(|i| {
            let r = plot(panel(i));
            let x = chart::inspect_pointer(ui, r)?.x;
            let age = ((r.right() - x) / r.width()).clamp(0., 1.) * seconds + shift;
            samples
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (a.0 - age).abs().total_cmp(&(b.0 - age).abs()))
                .map(|(index, s)| (index, (s.0 - age).abs(), age))
        });
        let caption = match cursor {
            Some((_, delta, _)) if delta > MAX_INTERVAL / 2. => "Gap in sampling".to_owned(),
            Some((i, _, _)) => format!("{:.1}s ago", samples[i].0),
            None if samples.len() == 1 => "Collecting history".to_owned(),
            None => format!(
                "Last {}  ·  Hover to compare",
                fmt::span(span.round() as u64)
            ),
        };
        let right_edge = right(
            &p,
            head.right() - 3.,
            head.top() + 10.,
            caption,
            mono(11.5),
            pal.muted,
        );
        Glyph::Time.paint(
            &p,
            pos2(head.left() + 10., head.top() + 10.),
            14.,
            pal.network,
        );
        fit(
            &p,
            rect(
                head.left() + 24.,
                head.top() - 1.,
                right_edge.left() - head.left() - 38.,
                22.,
            ),
            label,
            sans(13.),
            pal.bright,
            false,
        );
        for (col, &i) in metrics.iter().enumerate() {
            let r = panel(col);
            let g = plot(r);
            let (name, color, tip) = [
                (
                    "CPU",
                    pal.accent,
                    "Logical cores used across the selected processes",
                ),
                (
                    "RAM",
                    pal.memory,
                    "Summed process memory. Shared pages can count more than once.",
                ),
                (
                    "Mac I/O",
                    pal.warning,
                    "Read + write rate of measured processes on This Mac only",
                ),
                (
                    "Mac power ~",
                    pal.secondary,
                    "Estimated CPU and GPU power of measured processes on This Mac only",
                ),
            ][i];
            field(&p, r, pal.line, pal.inset);
            let t = cursor.map_or(Some(latest), |(j, d, _)| {
                (d <= MAX_INTERVAL / 2.).then_some(samples[j].1)
            });
            let reading = t
                .and_then(|t| t.values[i].map(|v| value(i, v, t.partial[i])))
                .unwrap_or_else(|| fmt::DASH.into());
            let number = right(
                &p,
                r.right() - 9.,
                r.top() + 14.,
                reading,
                mono(if width < 210. { 12. } else { 13. }),
                color,
            );
            fit(
                &p,
                rect(
                    r.left() + 9.,
                    r.top() + 3.,
                    number.left() - r.left() - 12.,
                    22.,
                ),
                name,
                sans(12.5),
                pal.text,
                false,
            );
            for j in 1..=5 {
                vline(
                    &p,
                    g.left() + g.width() * j as f32 / 6.,
                    g.top(),
                    g.height(),
                    pal.grid_x,
                );
            }
            hline(&p, g.left(), g.center().y, g.width(), pal.grid_y);
            let peak = samples
                .iter()
                .filter_map(|(_, t)| t.values[i])
                .reduce(f32::max);
            let mut scale = peak.unwrap_or(0.).max(0.001) * 1.1;
            if trail.is_some() {
                let id = ui.scope_id().with(("group-scale", key, i));
                scale = ui.ctx().animate_value_with_time(id, scale, 0.25);
            }
            let x = |age: f32| g.right() - g.width() * (age - shift) / seconds;
            let point = |age: f32, v: f32| {
                pos2(
                    x(age),
                    g.bottom() - 3. - (g.height() - 6.).max(0.) * v / scale,
                )
            };
            let mut path = Vec::with_capacity(samples.len());
            let mut previous = samples[0].0;
            for &(age, sample) in &samples {
                if previous - age > MAX_INTERVAL {
                    path.push(None)
                }
                path.push(sample.values[i].map(|v| point(age, v)));
                previous = age;
            }
            // A moving curve slides under a line that stays at the pointer.
            let column = x(cursor.map_or(shift, |(_, _, age)| age));
            let plot = p.with_clip_rect(g.expand(3.).intersect(p.clip_rect()));
            let curve = if trail.is_some() {
                p.with_clip_rect(g.intersect(p.clip_rect()))
            } else {
                p.clone()
            };
            let crossing = chart::group_curve(&curve, g, color, path.into_iter(), column);
            let at = cursor.map_or(0., |(j, d, age)| {
                if trail.is_none() && d <= MAX_INTERVAL / 2. {
                    samples[j].0
                } else {
                    age
                }
            });
            if cursor.is_some() {
                vline(&p, x(at), g.top(), g.height(), pal.muted);
            }
            if let Some(v) = t.and_then(|s| s.values[i]) {
                let dot = if trail.is_some() {
                    crossing
                } else {
                    Some(point(at, v))
                };
                if let Some(dot) = dot {
                    plot.circle_filled(dot, 2.6, color);
                }
            }
            if g.height() > 26. && (peak.is_none() || samples.len() == 1) {
                center(
                    &p,
                    g.center().x,
                    g.center().y,
                    if peak.is_some() {
                        "First reading"
                    } else {
                        "No readings"
                    },
                    sans(12.),
                    pal.muted,
                );
            }
            let peak = peak
                .map(|v| value(i, v, false))
                .unwrap_or_else(|| fmt::DASH.into());
            ui.interact(
                r,
                ui.scope_id().with(("group-curve", key, i)),
                Sense::hover(),
            )
            .on_hover_text(format!(
                "{tip}\nPeak {peak}  ·  ~ partial or estimated  ·  — unavailable"
            ));
        }
    }
}

fn value(i: usize, v: f32, partial: bool) -> String {
    let n = match i {
        0 if v > 0. && v < 0.01 => "<0.01 cores".into(),
        0 => format!("{v:.2} cores"),
        1 => fmt::sized(v as u64),
        2 => fmt::rate(v as u64),
        _ if v > 0. && v < 0.01 => "<0.01 W".into(),
        _ => format!("{v:.2} W"),
    };
    if partial { format!("~{n}") } else { n }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chart_history_is_bounded_and_never_counts_repaints_as_samples() {
        let key = Id::unique("selected");
        let mut h = History::default();
        let start = Instant::now();
        let capture = |h: &mut History, ms: u64, v: f32| {
            let mut m = Machine::new(Source::Local);
            m.observed = Some(start + Duration::from_millis(ms));
            h.record(&[m], |f| {
                let c = Cost {
                    count: 2,
                    cpu_count: 2,
                    cpu: v,
                    memory_count: 2,
                    memory: 500,
                    disk_bps: 17,
                    disk_count: 1,
                    ..Default::default()
                };
                if ms != 2000 {
                    f.add(key, c, false);
                }
                for i in 0..MAX_SERIES + 10 {
                    f.add(key.with(i), c, false);
                }
            });
        };
        capture(&mut h, 0, 1.);
        capture(&mut h, 210, 2.);
        capture(&mut h, 210, 9.);
        assert_eq!(h.frames.len(), 1);
        let frame = &h.frames[0];
        assert_eq!(frame.points.len(), MAX_SERIES);
        assert_eq!(
            frame.points[&key].values,
            [Some(2.), Some(500.), Some(17.), None]
        );
        assert_eq!(frame.points[&key].partial, [false, false, true, true]);
        let frozen = h.clone();
        capture(&mut h, 2000, 0.);
        assert!(!h.frames[1].points.contains_key(&key));
        for i in 3..=306 {
            capture(&mut h, i * 1000, 3.);
        }
        assert_eq!(h.frames.len(), 301);
        assert_eq!(h.frames[0].at.duration_since(start), Duration::from_secs(6));
        assert_eq!(frozen.frames.len(), 1);
        assert_eq!(frozen.frames[0].points[&key].values[0], Some(2.));
    }

    #[test]
    fn uneven_frames_scroll_at_a_steady_pace() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut h = History::default();
        let arrivals = [0, 1000, 2010, 3990, 5005, 6990, 8000, 9995, 11000, 12990];
        let mut next = 0;
        let mut previous = None;
        for now in (0..14_000).step_by(16) {
            while next < arrivals.len() && arrivals[next] <= now {
                h.record_at(start + ms(arrivals[next]), |_| {});
                next += 1;
            }
            // Begin once the longest interval has been seen.
            if now < 4100 {
                continue;
            }
            let newest = h.frames.back().unwrap().at.duration_since(start);
            let edge = newest - h.trail(start + ms(now)).unwrap();
            if let Some(old) = previous.replace(edge) {
                let step = (edge - old).as_millis();
                // One curve pixel covers hundreds of milliseconds.
                assert!((1..=31).contains(&step), "{step} ms at {now}");
            }
        }
    }

    #[test]
    fn hovering_one_chart_reads_the_same_instant_on_both_and_respects_gaps() {
        use crate::ui::tests::{fixture, labels};
        let (ctx, _app) = fixture();
        let key = Id::unique("task");
        let mut history = History::default();
        let start = Instant::now();
        let cost = |cores: u32| Cost {
            cpu: cores as f32,
            memory: u64::from(cores) << 30,
            count: 1,
            cpu_count: 1,
            memory_count: 1,
            ..Default::default()
        };
        for (seconds, n) in [(0, 1), (2, 2), (14, 3)] {
            history.record_at(start + Duration::from_secs(seconds), |f| {
                f.add(key, cost(n), false)
            });
        }
        let hover = |x| {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(rect(0., 0., 960., 630.)),
                    events: vec![Event::PointerMoved(pos2(x, 393.))],
                    ..Default::default()
                },
                |ui| {
                    history.show(ui, rect(50., 50., 810., 390.), key, "Test", cost(3), false);
                },
            );
            out.textures_delta.clear();
            out
        };
        let has = |out: &FullOutput, t: &str| labels(out).any(|(s, _)| s == t);
        let _ = hover(62.);
        let out = hover(62.);
        assert!(has(&out, "1.00 cores") && has(&out, "1.00 GiB") && has(&out, "14.0s ago"));
        let out = hover(525.);
        assert!(has(&out, "2.00 cores") && has(&out, "2.00 GiB") && has(&out, "12.0s ago"));
        let out = hover(260.);
        assert!(has(&out, "Gap in sampling"));
        assert_eq!(labels(&out).filter(|(s, _)| *s == fmt::DASH).count(), 2);
        let out = hover(930.);
        assert!(has(&out, "3.00 cores") && has(&out, "3.00 GiB"));
    }

    #[test]
    fn local_io_and_estimated_power_follow_the_same_members_and_stay_off_the_wire() {
        let task = Task::from(&crate::process::Row {
            pid: 1,
            started: 2,
            name: "worker".into(),
            disk_specific: true,
            read: 500,
            write: 400,
            cpu_watts: Some(2.),
            gpu_watts: Some(0.25),
            ..Default::default()
        });
        let encoded = serde_json::to_value(&task).unwrap();
        assert!(encoded.get("watts").is_none() && encoded.get("disk_bps").is_none());
        let mut bad = encoded.clone();
        bad["watts"] = 42.into();
        assert!(serde_json::from_value::<Task>(bad).is_err());
        let remote: Task = serde_json::from_value(encoded).unwrap();
        assert_eq!((remote.watts, remote.disk_bps), (None, None));
        let forest = Forest::new([task], false);
        let live = Cost::on_host(&forest.nodes[0], Some(0.1), true);
        assert_eq!((live.disk_bps, live.watts), (900, 2.25));
        let missing = Cost::on_host(&forest.nodes[0], Some(0.1), false);
        assert_eq!((missing.disk_count, missing.power_count), (0, 0));
    }
}
