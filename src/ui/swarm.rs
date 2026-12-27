//! Swarm stays below the local dashboard. Only this pane owns remote history.
//! Nothing from an SSH connection can feed the process list or Byte.
mod detail;
mod editor;
mod list;
#[cfg(test)]
mod tests;

use super::{Pane, chart, format as fmt, glyph::Glyph, style::*};
use crate::{
    history::{History, Metric, percent},
    swarm::{
        Failure, Monitor, Reading, Status, Watch,
        config::{self, Host},
        history_time,
    },
    telemetry::{Sample, host::HostSample},
};
use eframe::egui::*;
use std::time::{Duration, Instant};

const STALE: Duration = Duration::from_secs(7);

pub(super) enum Action {
    None,
    Manage,
    Inspect(usize),
    Pane(Pane),
}

fn search_id() -> Id {
    Id::unique("swarm-filter")
}
fn address_id() -> Id {
    Id::unique("swarm-address")
}
fn name_id() -> Id {
    Id::unique("swarm-name")
}

pub(super) fn typing(m: &Memory) -> bool {
    [search_id(), address_id(), name_id()]
        .into_iter()
        .any(|id| m.has_focus(id) || m.had_focus_last_frame(id))
}
pub(super) fn surrender(m: &mut Memory) {
    for id in [search_id(), address_id(), name_id()] {
        m.surrender_focus(id);
    }
}

fn pill(ui: &Ui, r: Rect, label: &str, glyph: Glyph, color: Color32, hint: &str) -> bool {
    let res = click(ui, r, ("swarm-action", label));
    let hot = res.has_focus() || res.hovered();
    let p = ui.painter();
    field(
        p,
        r,
        if hot { color } else { EDGE },
        if hot {
            blend(PANEL, color, 0.15)
        } else {
            RAISED
        },
    );
    glyph.paint(p, pos2(r.left() + 18., r.center().y), 17., color);
    left(
        p,
        r.left() + 34.,
        r.center().y,
        label,
        sans(13.),
        if hot { BRIGHT } else { INK },
    );
    res.on_hover_text(hint).clicked()
}

pub(super) fn tab(ui: &Ui, r: Rect) -> bool {
    pill(
        ui,
        r,
        "Swarm",
        Glyph::Swarm,
        VIOLET,
        "Compare this Mac with your saved SSH hosts  [M or ⌘K]",
    )
}

fn sample(data: Reading) -> Sample {
    let mut out = Sample::default();
    let host = &mut out.host;
    if let Some(cpu) = data.cpu {
        host.cpu_valid = true;
        host.cpu_pct = cpu;
    }
    if let Some([used, total]) = data.memory {
        host.memory.used = used;
        host.memory.total = total;
    }
    if let Some([down, up]) = data.network {
        host.network.valid = true;
        host.network.down_bps = down;
        host.network.up_bps = up;
    }
    if let Some([read, write]) = data.disk {
        host.disk.valid = true;
        host.disk.read_bps = read;
        host.disk.write_bps = write;
    }
    out
}

struct Peer {
    watch: Watch,
    status: Status,
    history: History,
    held: bool,
}
impl Peer {
    fn new(host: Host) -> Self {
        Self {
            watch: Watch::new(host),
            status: Status::Connecting,
            history: History::default(),
            held: false,
        }
    }
    fn restart(&mut self) {
        self.watch = Watch::new(self.watch.host.clone());
        self.status = Status::Connecting;
        self.held = false;
    }
    fn activate(&mut self, stamp: Instant) {
        // Authentication and trust failures require a deliberate retry.
        if !self.held && !matches!(self.status, Status::Trouble(_, None)) {
            if matches!(self.status, Status::Live(..)) {
                // Break the trace on resume. A paused chart keeps its last value.
                self.history.push(stamp, &Sample::default());
            }
            self.restart();
        }
    }
    fn receive(&mut self) {
        for (stamp, status) in self.watch.take() {
            self.record(stamp, status);
        }
    }
    fn record(&mut self, stamp: Instant, incoming: Status) {
        if incoming == self.status {
            return;
        }
        match incoming {
            Status::Live(_, reading) => self.history.push(stamp, &sample(reading)),
            _ if matches!(self.status, Status::Live(..)) => {
                self.history.push(stamp, &Sample::default());
                if matches!(incoming, Status::Measuring) {
                    // A single late acknowledgement is a hole in the chart.
                    // Keep the timestamped row in place until its stale limit.
                    return;
                }
            }
            _ => (),
        }
        self.status = incoming;
    }
    fn data(&self, now: Instant, paused: bool) -> Option<Reading> {
        if let Status::Live(at, data) = self.status
            && !self.held
            && (paused || now.saturating_duration_since(at) < STALE)
        {
            Some(data)
        } else {
            None
        }
    }
    fn state(&self, now: Instant, paused: bool) -> (&'static str, Color32) {
        if self.held {
            return ("Disconnected", MUTED);
        }
        if paused && !matches!(self.status, Status::Trouble(..)) {
            return ("Paused", GOLD);
        }
        match self.status {
            Status::Connecting => ("Connecting", MUTED),
            Status::Measuring => ("Sampling", CYAN),
            Status::Live(at, _) if now.saturating_duration_since(at) >= STALE => ("Delayed", GOLD),
            Status::Live(..) => ("Live", MINT),
            Status::Trouble(e, _) => (
                e.title(),
                if matches!(
                    e,
                    Failure::ChangedKey | Failure::CheckKey | Failure::Agent | Failure::Login
                ) {
                    CORAL
                } else {
                    GOLD
                },
            ),
        }
    }
    fn hint(&self, paused: bool) -> String {
        if self.held {
            return "Disconnected for this session. Choose Connect to resume.".into();
        }
        if paused {
            return if let Status::Trouble(error, _) = self.status {
                format!("Paused. {}", error.advice())
            } else if matches!(self.status, Status::Live(..)) {
                "SSH stopped. Values are frozen until sampling resumes.".into()
            } else {
                "SSH stopped. Resume to connect.".into()
            };
        }
        match self.status {
            Status::Connecting => "Waiting for SSH. Your key manager may ask for approval.".into(),
            Status::Measuring => "Waiting for two consecutive readings.".into(),
            Status::Live(at, _) => format!(
                "Last sample {}s ago. Disk and network rates are approximate.",
                at.elapsed().as_secs()
            ),
            Status::Trouble(e, Some(next)) => format!(
                "{} Retrying in {}s.",
                e.advice(),
                next.saturating_duration_since(Instant::now()).as_secs() + 1
            ),
            Status::Trouble(e, None) => e.advice().into(),
        }
    }
}

pub(super) struct View {
    persist: bool,
    monitor: Monitor,
    peers: Vec<Peer>,
    local: Reading,
    chip: String,
    error: Option<&'static str>,
    form: editor::Form,
    filter: String,
    focus_search: bool,
    selected: Option<usize>,
    scroll_to: bool,
    order: Vec<usize>,
    column: list::Column,
    descending: bool,
    active: bool,
    paused: bool,
    visible: bool,
    changed: bool,
}

impl View {
    pub fn new(interactive: bool) -> Self {
        // Captures and in-memory fixtures never load names, save changes or
        // start SSH. This includes exports that omit the --private flag.
        let result = if interactive {
            config::load()
        } else {
            Ok(Vec::new())
        };
        let error = result.as_ref().err().copied();
        let peers = result
            .unwrap_or_default()
            .into_iter()
            .map(Peer::new)
            .collect();
        Self {
            persist: interactive,
            monitor: Monitor::default(),
            peers,
            local: Reading::default(),
            chip: String::new(),
            error,
            form: editor::Form::default(),
            filter: String::new(),
            focus_search: false,
            selected: None,
            scroll_to: false,
            order: vec![],
            column: list::Column::default(),
            descending: false,
            active: false,
            paused: false,
            visible: false,
            changed: false,
        }
    }

    pub fn stop(&mut self) {
        self.monitor.stop();
    }

    pub fn record_local(&mut self, host: &HostSample, ready: bool) {
        self.local = Reading::from(host);
        if !ready {
            self.local.cpu = None;
            self.local.disk = None;
            self.local.network = None;
        }
        if self.chip != host.cpu_name {
            self.chip.clone_from(&host.cpu_name);
        }
    }

    fn local_data(&self, status: &str) -> Option<Reading> {
        matches!(status, "LIVE" | "PAUSED").then_some(self.local)
    }

    pub fn sync(&mut self, ctx: &Context, visible: bool, paused: bool) {
        // The selected pane continues monitoring while the window is covered,
        // just like the dashboard. Use the same sleep-inclusive history clock.
        let active = visible && !paused;
        if !visible && self.visible {
            for peer in &mut self.peers {
                peer.history = History::default();
                if !matches!(peer.status, Status::Trouble(_, None)) {
                    peer.watch = Watch::new(peer.watch.host.clone());
                    peer.status = Status::Connecting;
                }
            }
        }
        if active != self.active {
            if active {
                for peer in &mut self.peers {
                    peer.activate(history_time());
                }
            } else if visible {
                // Pausing cannot resurrect readings already marked delayed.
                for peer in &mut self.peers {
                    if matches!(peer.status, Status::Live(at, _) if at.elapsed() >= STALE) {
                        peer.history.push(history_time(), &Sample::default());
                        peer.status = Status::Measuring;
                    }
                }
            }
            self.active = active;
            self.changed = true;
        }
        self.visible = visible;
        self.paused = paused;
        if std::mem::take(&mut self.changed) && self.persist {
            let desired = if active {
                self.peers
                    .iter()
                    .filter(|p| !p.held)
                    .map(|p| p.watch.clone())
                    .collect()
            } else {
                Vec::new()
            };
            self.monitor.set(ctx, desired);
        }
        if active && !self.peers.is_empty() {
            for peer in &mut self.peers {
                if !peer.held {
                    peer.receive();
                }
            }
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn retry(&mut self, index: usize) {
        self.peers[index].restart();
        self.changed = true;
    }
    fn disconnect(&mut self, index: usize) {
        let peer = &mut self.peers[index];
        peer.restart();
        peer.held = true;
        peer.history = History::default();
        self.changed = true;
    }
    pub fn focus(&mut self) {
        self.focus_search = true;
    }
    pub fn clear_filter(&mut self) -> bool {
        let was = !self.filter.is_empty();
        self.filter.clear();
        self.selected = None;
        was
    }
    pub fn navigate(&mut self, delta: isize) {
        let current = self
            .selected
            .and_then(|i| self.order.iter().position(|&v| v == i));
        let next = current
            .map(|i| i.saturating_add_signed(delta))
            .unwrap_or(0)
            .min(self.order.len().saturating_sub(1));
        self.selected = self.order.get(next).copied();
        self.scroll_to = true;
    }
    pub fn selection(&self) -> Option<usize> {
        self.selected.filter(|i| self.order.contains(i))
    }
    fn hosts(&self) -> Vec<Host> {
        self.peers.iter().map(|p| p.watch.host.clone()).collect()
    }
    fn save(&self, proposed: &[Host]) -> Result<(), &'static str> {
        if let Some(e) = self.error {
            return Err(e);
        }
        if self.persist {
            config::save(&self.hosts(), proposed)
        } else {
            Ok(())
        }
    }
}
