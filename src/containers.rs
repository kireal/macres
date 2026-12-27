//! Read-only container snapshots. Work is scheduled only from the container view.
mod docker;
#[cfg(test)]
mod tests;

use crate::telemetry::Clock;
use eframe::egui;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

const INTERVAL: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Default)]
pub struct Engine {
    pub sampled_at: Option<Instant>,
    pub name: String,
    pub status: Option<String>,
    pub rows: Vec<Container>,
}

#[derive(Clone, Debug, Default)]
pub struct Container {
    pub sampled_at: Option<Instant>,
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub cpu_usec: Option<u64>,
    pub memory: Option<u64>,
    pub limit: Option<u64>,
    pub pids: Option<u64>,
    // Collected as cumulative byte counters, converted to bytes/s before display.
    pub read: Option<u64>,
    pub write: Option<u64>,
    pub cpu_pct: Option<f32>,
}

fn collect(cancelled: &AtomicBool) -> Vec<Engine> {
    let mut engines = docker::collect(cancelled);
    deduplicate(&mut engines);
    engines
}

fn deduplicate(engines: &mut Vec<Engine>) {
    let mut seen = HashSet::new();
    engines.retain_mut(|engine| {
        let empty = engine.rows.is_empty();
        engine.rows.retain(|r| seen.insert(r.id.clone()));
        empty || !engine.rows.is_empty()
    });
}

#[derive(Default, Copy, Clone)]
struct Counters {
    alias: u64,
    at: Option<Instant>,
    cpu: Option<u64>,
    read: Option<u64>,
    write: Option<u64>,
}

#[derive(Default)]
struct Baseline {
    next_alias: u64,
    engine_aliases: HashMap<String, usize>,
    warming: bool,
    at: Option<Instant>,
    previous: HashMap<(String, String), Counters>,
}

impl Baseline {
    fn update(&mut self, at: Instant, engines: &mut [Engine], private: bool) {
        self.warming = self.at.is_none()
            && engines
                .iter()
                .flat_map(|e| &e.rows)
                .any(|r| r.cpu_usec.is_some() || r.read.is_some() || r.write.is_some());
        self.at = Some(at);
        let mut next = HashMap::new();
        for engine in engines {
            for row in &mut engine.rows {
                let key = (engine.name.clone(), row.id.clone());
                let last = self.previous.get(&key).copied().unwrap_or_default();
                let when = row.sampled_at.or(engine.sampled_at).unwrap_or(at);
                let elapsed = last
                    .at
                    .and_then(|t| when.checked_duration_since(t))
                    .filter(|dt| *dt >= Duration::from_millis(100) && *dt <= INTERVAL * 3);
                let mut alias = last.alias;
                if private {
                    if alias == 0 {
                        self.next_alias += 1;
                        alias = self.next_alias;
                    }
                    row.name = format!("Container {alias:02}");
                    row.id = format!("{alias:012x}");
                    row.image = format!("image-{alias:02}");
                    row.status = "Running".into();
                }
                let current = Counters {
                    alias,
                    at: Some(when),
                    cpu: row.cpu_usec,
                    read: row.read,
                    write: row.write,
                };
                next.insert(key, current);
                let rate = |value: Option<u64>, before: Option<u64>| {
                    Some(value?.checked_sub(before?)? as f64 / elapsed?.as_secs_f64())
                };
                // One fully occupied virtual CPU is 1,000,000 microseconds/s.
                row.cpu_pct = row
                    .cpu_pct
                    .or_else(|| rate(current.cpu, last.cpu).map(|us| (us / 1e4) as f32));
                row.read = rate(current.read, last.read).map(|v| v.round() as u64);
                row.write = rate(current.write, last.write).map(|v| v.round() as u64);
            }
            if private {
                let next_engine = self.engine_aliases.len() + 1;
                let alias = self
                    .engine_aliases
                    .entry(std::mem::take(&mut engine.name))
                    .or_insert(next_engine);
                engine.name = format!("Environment {alias:02}");
                if engine.status.is_some() {
                    engine.status = Some(
                        if engine.rows.is_empty() {
                            "Unavailable"
                        } else {
                            "Partial snapshot"
                        }
                        .into(),
                    );
                }
            }
        }
        self.previous = next;
    }

    fn delay(&self) -> Duration {
        if self.warming {
            Duration::from_secs(1)
        } else {
            INTERVAL
        }
    }
}

fn worker_error() -> Vec<Engine> {
    vec![Engine {
        name: "Containers".into(),
        status: Some("Container check failed".into()),
        ..Default::default()
    }]
}

struct Snapshot {
    at: Instant,
    engines: Vec<Engine>,
}

#[derive(Default)]
pub struct Monitor {
    last_active: Option<Clock>,
    pending: Option<Receiver<Snapshot>>,
    discard: bool,
    cancel: Arc<AtomicBool>,
    baseline: Baseline,
}

impl Monitor {
    pub fn loading(&self) -> bool {
        self.baseline.at.is_none()
    }

    /// Single-flight background collector. A closed, minimized or paused
    /// view cannot start a check or apply a late result.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        active: bool,
        private: bool,
    ) -> Option<Vec<Engine>> {
        // The host clock used for rate intervals stops in some sleep states.
        // Invalidate even a queued result if the lid closed during a check.
        let now = active.then(Clock::now);
        let woke = now
            .zip(self.last_active)
            .is_some_and(|(now, prior)| now.slept_since(prior));
        self.last_active = now;
        if !active || woke {
            self.cancel.store(true, Ordering::Relaxed);
            if self.baseline.at.is_some() {
                self.baseline = Baseline::default();
            }
            if let Some(rx) = &self.pending
                && !matches!(rx.try_recv(), Err(TryRecvError::Empty))
            {
                self.pending = None;
            }
            self.discard = self.pending.is_some();
            if woke {
                ctx.request_repaint();
                return Some(Vec::new());
            }
            return None;
        }
        if let Some(rx) = &self.pending {
            // Do not move the row being clicked. The result stays queued
            // until pointer release, including on very slow samples.
            if ctx.input(|i| i.pointer.primary_down()) {
                return None;
            }
            let Snapshot {
                at: when,
                mut engines,
            } = match rx.try_recv() {
                Ok(update) => update,
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_secs(1));
                    return None;
                }
                Err(TryRecvError::Disconnected) => Snapshot {
                    at: Instant::now(),
                    engines: worker_error(),
                },
            };
            self.pending = None;
            if !std::mem::take(&mut self.discard) {
                self.baseline.update(when, &mut engines, private);
                ctx.request_repaint_after(self.baseline.delay());
                return Some(engines);
            }
        }
        if let Some(when) = self.baseline.at {
            let remaining = self.baseline.delay().saturating_sub(when.elapsed());
            if !remaining.is_zero() {
                ctx.request_repaint_after(remaining);
                return None;
            }
        }
        let (tx, rx) = mpsc::sync_channel(1);
        self.cancel = Arc::default();
        let cancel = Arc::clone(&self.cancel);
        let wake = ctx.clone();
        if thread::Builder::new()
            .name("macres-containers".into())
            .spawn(move || {
                let engines = collect(&cancel);
                if tx
                    .send(Snapshot {
                        at: Instant::now(),
                        engines,
                    })
                    .is_ok()
                {
                    wake.request_repaint();
                }
            })
            .is_err()
        {
            self.baseline = Baseline {
                at: Some(Instant::now()),
                ..Default::default()
            };
            ctx.request_repaint_after(INTERVAL);
            return Some(worker_error());
        }
        self.pending = Some(rx);
        ctx.request_repaint_after(Duration::from_secs(1));
        None
    }
}
