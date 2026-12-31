//! A host sampler coordinates separate owners for optional device handles.
//! The UI receives immutable samples, never waits for a device and cannot
//! create an unbounded queue when the window is obscured.
mod application;
pub mod gpu;
pub mod host;
mod io;
mod nettop;
mod processes;
pub(crate) use processes::process_path;
mod probe;
use probe::Sampler;
pub mod power;

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use crate::{history::History, insights::Journal, patterns};
use egui;
use gpu::Gpu;
use host::HostSample;
use power::PowerSample;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Hash)]
pub enum Rail {
    #[default]
    Unavailable,
    System,
    Components,
    Package,
    Graphics,
}

impl Rail {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Components => "CPU + GPU",
            Self::Package => "CPU only",
            Self::Graphics => "GPU only",
            Self::Unavailable => "No meter",
        }
    }
}

#[derive(Default, Debug, Clone)]
pub struct Sample {
    pub host: HostSample,
    /// Absent before the first sample.
    pub gpu: Option<Gpu>,
    pub power: PowerSample,
    pub collection_ms: f32,
}

impl Sample {
    /// Apple's GPU has a separate energy counter, despite sharing RAM.
    pub fn gpu_watts(&self) -> Option<f32> {
        self.gpu.as_ref()?.power_w
    }

    pub fn power_reading(&self) -> (Rail, Option<f32>) {
        let (kind, watts) = match (
            self.power.total_watts,
            self.power.cpu_watts,
            self.gpu_watts(),
        ) {
            (Some(w), _, _) => (Rail::System, w),
            (_, Some(c), Some(g)) => (Rail::Components, c + g),
            (_, Some(c), _) => (Rail::Package, c),
            (_, _, Some(g)) => (Rail::Graphics, g),
            _ => return (Rail::Unavailable, None),
        };
        (kind, Some(watts))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Schedule {
    pub paused: bool,
    pub millis: u64,
    pub gpu_sensors: bool,
}

pub struct Update {
    pub data: Sample,
    pub at: Instant,
    pub time: SystemTime,
    pub ready: bool,
}

#[derive(Default)]
pub struct Inbox {
    pub latest: Option<Update>,
    pub history: History,
    pub swarm: VecDeque<(Instant, Option<crate::swarm::Reading>)>,
    baseline: Option<Instant>,
}

impl Inbox {
    fn publish(&mut self, stamp: Instant, update: Update) {
        // Only the short window required to align a rolling Swarm frame.
        // Keep the actual reading times while AppKit coalesces repaints.
        if self.swarm.len() >= 40 {
            self.swarm.pop_front();
        }
        self.swarm.push_back((
            stamp,
            update
                .ready
                .then(|| crate::swarm::Reading::from(&update.data.host)),
        ));
        if update.ready {
            if let Some(at) = self.baseline.take() {
                // Publish both ends of the new interval together. While
                // waiting, hold the graph at the last measured value.
                self.history.push(at, &Sample::default());
            }
            self.history.push(stamp, &update.data);
        } else {
            self.baseline = Some(stamp);
        }
        self.latest = Some(update);
    }
}

/// Use a sleep-inclusive timeline for charts and Byte. The UI's repaint and
/// animation times remain on the same Instant clock as eframe.
#[derive(Clone, Copy)]
pub(crate) struct Clock {
    at: Instant,
    continuous: Duration,
}

impl Clock {
    pub(crate) fn origin() -> Self {
        static ORIGIN: OnceLock<Clock> = OnceLock::new();
        *ORIGIN.get_or_init(Clock::now)
    }
    pub(crate) fn now() -> Self {
        unsafe extern "C" {
            fn mr_continuous_ns() -> u64;
        }
        // SAFETY: the Mach clock read takes no arguments and returns a scalar.
        let continuous = Duration::from_nanos(unsafe { mr_continuous_ns() });
        Self {
            at: Instant::now(),
            continuous,
        }
    }

    pub(crate) fn stamp(self, origin: Self) -> Instant {
        origin.at + self.continuous.saturating_sub(origin.continuous)
    }

    pub(crate) fn slept_since(self, prior: Self) -> bool {
        self.continuous.saturating_sub(prior.continuous)
            > self.at.saturating_duration_since(prior.at) + Duration::from_millis(300)
    }

    pub(crate) fn interrupted_since(self, prior: Self) -> bool {
        self.continuous
            .saturating_sub(prior.continuous)
            .as_secs_f32()
            > crate::history::MAX_INTERVAL
            || self.slept_since(prior)
    }
}

#[derive(Default)]
pub struct Advice {
    pub journal: Journal,
    pub patterns: Option<patterns::Reports>,
}

// Each opt-in gets a fresh mailbox. An in-flight sample from a previous
// session can never repopulate the advisor after a quick off/on change.
type AdviceSlot = Arc<Mutex<Advice>>;

enum Command {
    Schedule(Schedule),
    Advisor(Option<AdviceSlot>),
    Stop,
}

struct Advisor {
    tracker: patterns::Tracker,
    output: AdviceSlot,
}

impl Advisor {
    fn publish(&mut self, stamp: Instant, update: &Update) {
        // Rank at a reading pace outside the UI's critical section.
        let reports = self.tracker.update(stamp, &update.data, update.ready);
        let mut advice = self.output.lock().unwrap();
        if reports.is_some() {
            advice.patterns = reports;
        }
        advice.journal.push(stamp, &update.data, update.ready);
    }
}

pub struct Monitor {
    inbox: Arc<Mutex<Inbox>>,
    advice: Option<AdviceSlot>,
    commands: Sender<Command>,
    finished: Receiver<()>,
    worker: Option<thread::JoinHandle<()>>,
}

fn autoreleasepool<F: FnOnce() -> R, R>(f: F) -> R {
    unsafe extern "C" {
        fn mr_autoreleasepool(
            callback: extern "C" fn(*mut std::ffi::c_void),
            ctx: *mut std::ffi::c_void,
        );
    }
    extern "C" fn invoke<F: FnOnce() -> R, R>(ctx: *mut std::ffi::c_void) {
        // SAFETY: ctx points to our stack tuple for the duration of mr_autoreleasepool.
        let state = unsafe { &mut *ctx.cast::<(Option<F>, Option<R>)>() };
        if let Some(f) = state.0.take() {
            state.1 = Some(f());
        }
    }
    let mut state = (Some(f), None);
    // SAFETY: mr_autoreleasepool invokes our callback synchronously inside @autoreleasepool.
    unsafe { mr_autoreleasepool(invoke::<F, R>, (&raw mut state).cast()) };
    state.1.expect("autoreleasepool callback ran")
}

fn next_sample(start: Instant, end: Instant, ready: bool, schedule: Schedule) -> Instant {
    let cadence = if ready { schedule.millis } else { 500 };
    (start + Duration::from_millis(cadence)).max(end + Duration::from_millis(250))
}

impl Monitor {
    #[cfg(test)]
    pub fn detached() -> Self {
        Self {
            inbox: Arc::new(Mutex::new(Inbox::default())),
            advice: None,
            commands: mpsc::channel().0,
            finished: mpsc::channel().1,
            worker: None,
        }
    }

    pub fn start(
        ctx: egui::Context,
        schedule: Schedule,
        archive: crate::archive::Sink,
    ) -> std::io::Result<Self> {
        let inbox = Arc::new(Mutex::new(Inbox::default()));
        let (commands, rx) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let slot = inbox.clone();
        let worker = thread::Builder::new()
            .name("MacRes sensors".into())
            .spawn(move || {
                struct WakeOnDrop(egui::Context);
                impl Drop for WakeOnDrop {
                    fn drop(&mut self) {
                        self.0.request_repaint();
                    }
                }
                let _wake = WakeOnDrop(ctx.clone());
                Self::run(ctx, slot, rx, schedule, archive);
                let _ = done.send(());
            })?;
        Ok(Self {
            inbox,
            advice: None,
            commands,
            finished,
            worker: Some(worker),
        })
    }

    fn run(
        ctx: egui::Context,
        inbox: Arc<Mutex<Inbox>>,
        rx: Receiver<Command>,
        mut schedule: Schedule,
        archive: crate::archive::Sink,
    ) {
        let mut recording = archive.local();
        let mut sampler = Sampler::new();
        let mut advisor: Option<Advisor> = None;
        let mut primed = false;
        let origin = Clock::origin();
        let mut prior = Clock::now();
        loop {
            let tick = Clock::now();
            let start = tick.at;
            if primed && tick.interrupted_since(prior) {
                sampler.pause();
                primed = false;
            }
            let mut ready = primed;
            if !schedule.paused {
                let data = autoreleasepool(|| sampler.sample(schedule.gpu_sensors));
                let end = Clock::now();
                // A laptop can close its lid during a collection, too.
                let interrupted = end.interrupted_since(tick);
                ready &= !interrupted;
                let update = Update {
                    data,
                    at: end.at,
                    time: SystemTime::now(),
                    ready,
                };
                let stamp = end.stamp(origin);
                recording.local(&update.data.host, schedule.millis, ready);
                if let Some(advisor) = &mut advisor {
                    advisor.publish(stamp, &update);
                }
                inbox.lock().unwrap().publish(stamp, update);
                ctx.request_repaint();
                if interrupted {
                    sampler.pause();
                }
                prior = end;
                primed = !interrupted;
            }
            let end = Instant::now();
            loop {
                let next = if schedule.paused {
                    rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
                } else {
                    let deadline = next_sample(start, end, ready, schedule);
                    rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                };
                let message = match next {
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Ok(m) => m,
                };
                let new = match message {
                    Command::Stop => return,
                    Command::Advisor(output) => {
                        // Drop all per-process bins even if sampling is paused.
                        advisor = output.map(|output| Advisor {
                            tracker: Default::default(),
                            output,
                        });
                        continue;
                    }
                    Command::Schedule(new) => new,
                };
                let resume = schedule.paused && !new.paused;
                if !schedule.paused && new.paused {
                    recording.pause("paused");
                    sampler.pause();
                }
                schedule = new;
                // Re-prime all delta counters without publishing the paused
                // interval. Speed changes alone only recalculate the deadline.
                if resume {
                    primed = false;
                    break;
                }
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn send_test_sample(&self, stamp: Instant, update: Update) {
        self.inbox.lock().unwrap().publish(stamp, update);
    }
    #[cfg(test)]
    pub(crate) fn send_test_advice(&self, advice: Advice) {
        *self.advice.as_ref().unwrap().lock().unwrap() = advice;
    }
    pub fn take(&self) -> Inbox {
        // Only the most recent process table is needed. Preserve the complete
        // rolling chart window even when the UI hasn't painted for minutes.
        let mut inbox = self.inbox.lock().unwrap();
        let mut updates = std::mem::take(&mut *inbox);
        inbox.baseline = updates.baseline.take();
        updates
    }
    pub fn change(&self, schedule: Schedule) {
        let _ = self.commands.send(Command::Schedule(schedule));
    }
    pub fn advising(&self) -> bool {
        self.advice.is_some()
    }
    pub fn set_advisor(&mut self, on: bool) {
        if self.advising() != on {
            self.advice = on.then(AdviceSlot::default);
            let _ = self.commands.send(Command::Advisor(self.advice.clone()));
        }
    }
    pub fn take_advice(&self) -> Option<Advice> {
        self.advice
            .as_ref()
            .map(|slot| std::mem::take(&mut *slot.lock().unwrap()))
    }
    pub fn stopped(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(thread::JoinHandle::is_finished)
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
        // Let drivers shut down on the owner thread. Never block the window
        // indefinitely on an unresponsive native provider at process exit.
        if self
            .finished
            .recv_timeout(Duration::from_millis(200))
            .is_ok()
            && let Some(worker) = self.worker.take()
        {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_advice_cannot_reach_a_new_session() {
        let mut monitor = Monitor::detached();
        assert!(monitor.take_advice().is_none());
        monitor.set_advisor(true);
        let mut old = Advisor {
            tracker: Default::default(),
            output: monitor.advice.clone().unwrap(),
        };
        let at = Instant::now();
        let sample = Update {
            data: Sample::default(),
            at,
            time: SystemTime::now(),
            ready: true,
        };
        old.publish(at, &sample);
        monitor.set_advisor(true);
        assert_eq!(monitor.take_advice().unwrap().journal.latest(), Some(at));
        monitor.set_advisor(false);
        assert!(monitor.take_advice().is_none());
        monitor.set_advisor(true);
        old.publish(at + Duration::from_secs(1), &sample);
        let fresh = monitor.take_advice().unwrap();
        assert!(fresh.journal.latest().is_none() && fresh.patterns.is_none());
    }

    #[test]
    fn paused_worker_releases_advisor_without_another_sample() {
        let schedule = Schedule {
            paused: true,
            millis: 5000,
            gpu_sensors: false,
        };
        let mut monitor = Monitor::start(Default::default(), schedule, Default::default()).unwrap();
        monitor.set_advisor(true);
        let old = Arc::downgrade(monitor.advice.as_ref().unwrap());
        monitor.set_advisor(false);
        let deadline = Instant::now() + Duration::from_secs(2);
        while old.strong_count() > 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(old.strong_count(), 0);
        assert!(monitor.take().latest.is_none() && !monitor.stopped());
    }

    #[test]
    fn slower_collections_and_cadence_changes_cannot_create_micro_samples() {
        let t = Instant::now();
        let schedule = Schedule {
            paused: false,
            millis: 2000,
            gpu_sensors: true,
        };
        assert_eq!(
            next_sample(t, t, false, schedule),
            t + Duration::from_millis(500)
        );
        assert_eq!(
            next_sample(t, t, true, schedule),
            t + Duration::from_millis(2000)
        );
        let end = t + Duration::from_millis(2200);
        assert_eq!(
            next_sample(t, end, true, schedule),
            end + Duration::from_millis(250)
        );
    }

    #[test]
    fn sleep_advances_the_history_clock_and_breaks_only_affected_intervals() {
        let t = Instant::now();
        let clock = |awake, since_boot| Clock {
            at: t + Duration::from_secs(awake),
            continuous: Duration::from_secs(since_boot),
        };
        let origin = clock(0, 600);
        let last = clock(5, 605);
        let wake = clock(6, 4206);
        assert!(!last.interrupted_since(origin));
        assert!(wake.interrupted_since(last));
        assert!(wake.slept_since(last));
        assert!(!clock(15, 4215).slept_since(wake));
        assert_eq!(
            wake.stamp(origin) - last.stamp(origin),
            Duration::from_secs(3601)
        );
        assert!(!clock(7, 4207).interrupted_since(wake));
        assert!(clock(15, 4215).interrupted_since(wake));
    }

    #[test]
    fn inbox_preserves_history_but_only_keeps_the_latest_snapshot() {
        let mut inbox = Inbox::default();
        let t = Instant::now();
        for i in 0..10 {
            let mut data = Sample::default();
            data.host.cpu_pct = i as f32;
            data.host.cpu_valid = true;
            inbox.publish(
                t + Duration::from_secs(i),
                Update {
                    at: t + Duration::from_secs(i),
                    data,
                    time: SystemTime::now(),
                    ready: true,
                },
            );
        }
        assert_eq!(inbox.latest.unwrap().data.host.cpu_pct, 9.0);
        assert_eq!(
            inbox
                .history
                .series(crate::history::Metric::Cpu, 60)
                .stats
                .count,
            10
        );
    }

    #[test]
    fn resume_holds_the_graph_and_excludes_paused_time() {
        let monitor = Monitor::detached();
        let mut history = History::default();
        let t = Instant::now();
        for (offset, ready, cpu) in [
            (0, false, 0.0),
            (1, true, 25.0),
            (6, false, 55.0),
            (7, true, 75.0),
        ] {
            let mut data = Sample::default();
            data.host.cpu_valid = true;
            data.host.cpu_pct = cpu;
            monitor.inbox.lock().unwrap().publish(
                t + Duration::from_secs(offset),
                Update {
                    at: t + Duration::from_secs(offset),
                    data,
                    time: SystemTime::now(),
                    ready,
                },
            );
            history.append(monitor.take().history);
            if offset == 6 {
                let frozen = history.series(crate::history::Metric::Cpu, 60);
                assert_eq!(frozen.points.last(), Some(&(0., Some(25.))));
            }
        }
        let series = history.series(crate::history::Metric::Cpu, 60);
        assert_eq!(series.points[2].1, None);
        assert_eq!(series.stats.avg, 50.0);
    }

    #[test]
    fn subtotal_needs_both_rails_and_never_overrides_the_system_meter() {
        let mut data = Sample::default();
        data.power.cpu_watts = Some(85.0);
        let gpu = |power_w| {
            Some(Gpu {
                power_w,
                ..Default::default()
            })
        };
        data.gpu = gpu(Some(50.0));
        assert_eq!(data.power_reading(), (Rail::Components, Some(135.0)));
        data.gpu = gpu(None);
        assert_eq!(data.power_reading(), (Rail::Package, Some(85.0)));
        data.power.total_watts = Some(221.0);
        assert_eq!(data.power_reading(), (Rail::System, Some(221.0)));
    }
}
