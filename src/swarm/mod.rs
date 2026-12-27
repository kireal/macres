//! On-demand Mac-to-Mac monitoring. Processes, arguments, hostnames,
//! usernames and hardware identifiers are absent from the measurement type.
pub mod config;
mod protocol;
mod ssh;

use crate::telemetry::{Clock, host::HostSample};
use config::Host;
use eframe::egui;
use ssh::Session;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

/// Whole-machine utilization, physical RAM (used, total), disk (read, write)
/// and network (in, out). Sizes in bytes and rates in bytes per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub cpu: Option<f32>,
    pub memory: Option<[u64; 2]>,
    pub disk: Option<[u64; 2]>,
    pub network: Option<[u64; 2]>,
}

impl From<&HostSample> for Reading {
    fn from(h: &HostSample) -> Self {
        Self {
            cpu: h.cpu_valid.then_some(h.cpu_pct),
            memory: (h.memory.total > 0).then_some([h.memory.used, h.memory.total]),
            disk: h.disk.valid.then_some([h.disk.read_bps, h.disk.write_bps]),
            network: h
                .network
                .valid
                .then_some([h.network.down_bps, h.network.up_bps]),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Agent,
    ChangedKey,
    CheckKey,
    Client,
    Config,
    Format,
    Login,
    Offline,
    Refused,
    Resolve,
    Slow,
    Timeout,
    Unsupported,
}
impl Failure {
    pub fn title(self) -> &'static str {
        match self {
            Self::Agent => "Key locked",
            Self::ChangedKey => "Key changed",
            Self::CheckKey => "Verify key",
            Self::Client => "SSH error",
            Self::Config => "SSH config",
            Self::Format => "Unreadable",
            Self::Login => "Login failed",
            Self::Offline => "Offline",
            Self::Refused => "SSH refused",
            Self::Resolve => "No address",
            Self::Slow => "Slow link",
            Self::Timeout => "No response",
            Self::Unsupported => "Unsupported",
        }
    }
    pub fn advice(self) -> &'static str {
        match self {
            Self::Agent => "The SSH agent declined. Unlock or approve the key, then retry.",
            Self::ChangedKey => {
                "The host key changed. Verify the Mac’s identity before reconnecting."
            }
            Self::CheckKey => "Verify the Mac’s SSH fingerprint in Terminal first, then retry.",
            Self::Client => "Could not start or communicate with the system SSH client.",
            Self::Config => "Check the SSH configuration and its permissions in Terminal.",
            Self::Format => "Unexpected sampler output. Check that SSH opens a standard Mac shell.",
            Self::Login => "Check the login name, SSH key and Remote Login permissions.",
            Self::Offline => {
                "Check sleep, network or VPN, and Local Network permission for MacRes."
            }
            Self::Refused => "Check Remote Login in System Settings → General → Sharing.",
            Self::Resolve => "Check the SSH alias, DNS name or VPN connection.",
            Self::Slow => "No consecutive readings. Check the network or VPN, then retry.",
            Self::Timeout => "The Mac did not start sampling. Check the SSH agent and try again.",
            Self::Unsupported => {
                "This host needs macOS with the standard zsh, top and vm_stat tools."
            }
        }
    }
    fn automatic(self) -> bool {
        matches!(self, Self::Offline | Self::Refused | Self::Resolve)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Status {
    #[default]
    Connecting,
    Measuring,
    Live(Instant, Reading),
    Trouble(Failure, Option<Instant>),
}

/// One origin for the Swarm worker and all its UI events. Like the local
/// history, the timestamp includes sleep even when Instant stops advancing.
pub(crate) fn history_time() -> Instant {
    static ORIGIN: OnceLock<Clock> = OnceLock::new();
    let origin = *ORIGIN.get_or_init(Clock::now);
    Clock::now().stamp(origin)
}

#[derive(Default)]
struct Inbox {
    latest: Status,
    pending: VecDeque<(Instant, Status)>,
}

impl Inbox {
    fn push(&mut self, at: Instant, status: Status) -> bool {
        if status == self.latest {
            return false;
        }
        self.latest = status;
        // A covered window can go without UI frames for minutes. Keep at
        // most an hour and cap state transitions as well as the history.
        const SPAN: Duration = Duration::from_secs(crate::history::MAX_SECONDS);
        const MAX_EVENTS: usize = crate::history::MAX_SECONDS as usize + 2;
        while self
            .pending
            .front()
            .is_some_and(|(t, _)| at.saturating_duration_since(*t) > SPAN)
            || self.pending.len() >= MAX_EVENTS
        {
            self.pending.pop_front();
        }
        self.pending.push_back((at, status));
        true
    }
}

#[derive(Clone)]
pub struct Watch {
    pub host: Host,
    state: Arc<Mutex<Inbox>>,
}
impl Watch {
    pub fn new(host: Host) -> Self {
        Self {
            host,
            state: Arc::default(),
        }
    }
    fn inbox(&self) -> std::sync::MutexGuard<'_, Inbox> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn status(&self) -> Status {
        self.inbox().latest
    }
    pub(crate) fn take(&self) -> VecDeque<(Instant, Status)> {
        std::mem::take(&mut self.inbox().pending)
    }
    fn publish(&self, status: Status, ctx: &egui::Context) {
        let changed = self.inbox().push(history_time(), status);
        if changed {
            ctx.request_repaint();
        }
    }
    #[cfg(test)]
    pub(crate) fn send_test_status(&self, status: Status) {
        self.publish(status, &egui::Context::default());
    }
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.state, &other.state)
    }
}

fn reconnect_delay(attempt: u8) -> Duration {
    Duration::from_secs((5_u64 << attempt.min(4)).min(60))
}

struct Slot {
    watch: Watch,
    session: Option<Session>,
    retries: u8,
}
impl Slot {
    fn new(watch: Watch) -> Self {
        Self {
            watch,
            session: None,
            retries: 0,
        }
    }
    fn fail(&mut self, now: Instant, failure: Failure, ctx: &egui::Context) {
        self.session = None;
        let next = failure
            .automatic()
            .then(|| now + reconnect_delay(self.retries));
        self.retries = self.retries.saturating_add(1);
        self.watch.publish(Status::Trouble(failure, next), ctx);
    }
    fn poll(&mut self, now: Instant, ctx: &egui::Context) {
        if self.session.is_none() {
            if let Status::Trouble(_, next) = self.watch.status()
                && next.is_none_or(|at| now < at)
            {
                return;
            }
            self.watch.publish(Status::Connecting, ctx);
            match Session::connect(&self.watch.host) {
                Ok(session) => self.session = Some(session),
                Err(e) => {
                    self.fail(now, e, ctx);
                    return;
                }
            }
        }
        let session = self.session.as_mut().unwrap();
        let last_frame = session.last_frame();
        match session.poll(now) {
            Err(e) => self.fail(now, e, ctx),
            Ok(Some(sample)) => {
                self.retries = 0;
                self.watch.publish(Status::Live(now, sample), ctx);
            }
            Ok(None) if last_frame != session.last_frame() => {
                self.watch.publish(Status::Measuring, ctx)
            }
            _ => (),
        }
    }
}

fn sync_slots(slots: &mut Vec<Slot>, desired: Vec<Watch>) {
    slots.retain(|s| desired.iter().any(|w| w.same(&s.watch)));
    for w in desired {
        if !slots.iter().any(|s| s.watch.same(&w)) {
            slots.push(Slot::new(w));
        }
    }
}

fn run(rx: mpsc::Receiver<Vec<Watch>>, ctx: egui::Context) {
    let mut slots = Vec::new();
    let mut clock = Clock::now();
    loop {
        let msg = if slots.is_empty() {
            rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
        } else {
            rx.recv_timeout(Duration::from_millis(120))
        };
        match msg {
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(mut requested) => {
                // Only the latest selection matters after rapid tab changes.
                while let Ok(next) = rx.try_recv() {
                    requested = next;
                }
                sync_slots(&mut slots, requested);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
        let checked = Clock::now();
        let slept = checked.interrupted_since(clock);
        clock = checked;
        for slot in &mut slots {
            if slept && slot.session.take().is_some() {
                slot.watch.publish(Status::Connecting, &ctx);
            }
            slot.poll(Instant::now(), &ctx);
        }
    }
}

#[derive(Default)]
pub struct Monitor {
    worker: Option<thread::JoinHandle<()>>,
    tx: Option<mpsc::Sender<Vec<Watch>>>,
    current: Vec<Watch>,
}

impl Monitor {
    pub fn set(&mut self, ctx: &egui::Context, watches: Vec<Watch>) {
        if self.current.len() == watches.len()
            && self.current.iter().zip(&watches).all(|(a, b)| a.same(b))
            && self.worker.as_ref().is_none_or(|w| !w.is_finished())
        {
            return;
        }
        if self.tx.is_none() && !watches.is_empty() {
            let (tx, rx) = mpsc::channel();
            let context = ctx.clone();
            if let Ok(handle) = thread::Builder::new()
                .name("MacRes Swarm".into())
                .spawn(move || run(rx, context))
            {
                self.worker = Some(handle);
                self.tx = Some(tx);
            }
        }
        if !self
            .tx
            .as_ref()
            .is_some_and(|tx| tx.send(watches.clone()).is_ok())
        {
            for w in &watches {
                w.publish(Status::Trouble(Failure::Client, None), ctx);
            }
            self.stop();
        }
        self.current = watches;
    }
    pub fn stop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.current.clear();
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_network_issues_back_off_but_keys_never_retry_automatically() {
        let ctx = egui::Context::default();
        let mut slot = Slot::new(Watch::new(Host::new("studio.local", "").unwrap()));
        let now = Instant::now();
        for seconds in [5, 10, 20, 40, 60, 60] {
            slot.fail(now, Failure::Offline, &ctx);
            assert_eq!(
                slot.watch.status(),
                Status::Trouble(Failure::Offline, Some(now + Duration::from_secs(seconds)))
            );
        }
        for problem in [
            Failure::Agent,
            Failure::ChangedKey,
            Failure::CheckKey,
            Failure::Login,
            Failure::Format,
            Failure::Timeout,
            Failure::Slow,
        ] {
            slot.fail(now, problem, &ctx);
            assert_eq!(slot.watch.status(), Status::Trouble(problem, None));
        }
    }
    #[test]
    fn late_results_cannot_reach_a_new_host_or_retry() {
        let a = Watch::new(Host::new("studio.local", "").unwrap());
        let b = Watch::new(Host::new("laptop.local", "").unwrap());
        let retry = Watch::new(a.host.clone());
        let mut slots = Vec::new();
        sync_slots(&mut slots, vec![a.clone(), b.clone()]);
        slots[1].retries = 1;
        sync_slots(&mut slots, vec![retry.clone(), b.clone()]);
        assert_eq!(slots.len(), 2);
        assert_eq!(slots[0].retries, 1);
        a.publish(Status::Measuring, &egui::Context::default());
        assert_eq!(retry.status(), Status::Connecting);
        sync_slots(&mut slots, vec![]);
        assert!(slots.is_empty());
    }
    #[test]
    fn background_updates_are_limited_by_time_and_count() {
        let mut inbox = Inbox::default();
        let start = Instant::now();
        for i in 0..9000 {
            let at = start + Duration::from_millis(i);
            let status = Status::Live(at, Reading::default());
            assert!(inbox.push(at, status));
            assert!(!inbox.push(at, status));
        }
        assert!(inbox.pending.len() <= crate::history::MAX_SECONDS as usize + 2);
        inbox.push(start + Duration::from_secs(3700), Status::Connecting);
        assert_eq!(inbox.pending.len(), 1);
    }

    #[test]
    fn host_summary_preserves_unavailable_fields() {
        let mut h = HostSample::default();
        assert_eq!(Reading::from(&h), Reading::default());
        h.cpu_valid = true;
        h.network.valid = true;
        assert_eq!(Reading::from(&h).network, Some([0, 0]));
        assert_eq!(Reading::from(&h).cpu, Some(0.));
    }
}
