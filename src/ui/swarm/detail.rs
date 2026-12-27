use super::*;
use chart::{Trace, draw_graph};

// Use the same timestamped reading as the row. A chart gap must not
// blank a still-fresh value, or borrow a missing counter from an older one.
fn readout(data: Reading, metric: Metric) -> Option<f32> {
    match metric {
        Metric::Cpu => data.cpu,
        Metric::Memory => data.memory.and_then(|[used, total]| percent(used, total)),
        Metric::Read => data.disk.map(|v| v[0] as f32),
        Metric::Write => data.disk.map(|v| v[1] as f32),
        Metric::Download => data.network.map(|v| v[0] as f32),
        Metric::Upload => data.network.map(|v| v[1] as f32),
        _ => None,
    }
}

fn card(ui: &Ui, area: Rect, icon: Glyph, name: &str, traces: &[Trace], current: Option<Reading>) {
    let p = ui.painter();
    let color = traces[0].color;
    panel(p, area, EDGE, INSET);
    let r = area.shrink(14.);
    let y = r.top() + 10.;
    icon.paint(p, pos2(r.left() + 10., y), 19., color);
    let title = left(p, r.left() + 28., y, name, pixel(21.), BRIGHT);
    let plot = r.with_min_y(y + 43.);
    let selected = draw_graph(ui, plot, traces, traces.len() > 1, true);
    let stamp = selected.map(|s| s.label()).unwrap_or_else(|| {
        if current.is_some() {
            "Latest"
        } else {
            "Waiting"
        }
        .to_owned()
    });
    fit(
        p,
        rect(
            title.right() + 8.,
            y - 10.,
            r.right() - title.right() - 8.,
            20.,
        ),
        &stamp,
        mono(12.),
        MUTED,
        true,
    );
    let width = r.width() / traces.len() as f32;
    for (i, t) in traces.iter().enumerate() {
        let x = r.left() + i as f32 * width;
        let v = match selected {
            Some(s) => s.value(t),
            None => current.and_then(|v| readout(v, t.metric)),
        };
        let label = if traces.len() > 1 { t.name } else { "Use" };
        let txt = left(p, x, y + 24., label, sans(12.5), MUTED);
        fit(
            p,
            rect(
                txt.right() + 8.,
                y + 14.,
                x + width - txt.right() - 10.,
                20.,
            ),
            &fmt::metric(t.metric, v),
            mono(13.),
            t.color,
            false,
        );
    }
}

impl View {
    pub(in crate::ui) fn details(
        &mut self,
        ui: &Ui,
        r: Rect,
        idx: usize,
        history: &History,
        window: u64,
        local: (Color32, &str),
    ) -> Action {
        let p = ui.painter();
        let x = r.left();
        let y = r.top() + 20.;
        let peer = idx.checked_sub(1).and_then(|i| self.peers.get(i));
        let name = peer.map_or("This Mac", |p| p.watch.host.name());
        let hint = peer.map_or(
            "The dashboard and Byte use this Mac’s local readings.".into(),
            |p| p.hint(self.paused),
        );
        let now = Instant::now();
        let state = peer.map(|p| p.state(now, self.paused));
        let current = peer.map_or_else(|| self.local_data(local.1), |p| p.data(now, self.paused));
        let color = state.map_or(local.0, |s| s.1);
        fill(p, rect(x, y - 4., 8., 8.), color);
        fit(
            p,
            rect(x + 17., y - 12., r.width() - 318., 24.),
            name,
            sans(17.),
            BRIGHT,
            false,
        );
        fit(
            p,
            rect(x, y + 11., r.width(), 23.),
            &hint,
            sans(13.),
            MUTED,
            false,
        );
        if let Some(peer) = peer {
            let edit = rect(r.right() - 90., y - 15., 90., 30.);
            if pill(
                ui,
                edit,
                "Edit",
                Glyph::Edit,
                VIOLET,
                "Edit this saved SSH host",
            ) {
                self.edit(Some(idx - 1));
                return Action::Manage;
            }
            if !self.paused {
                let retry = peer.held || matches!(peer.status, Status::Trouble(..));
                let (label, glyph, hover) = if retry {
                    ("Connect", Glyph::Play, "Retry now")
                } else {
                    (
                        "Disconnect",
                        Glyph::Pause,
                        "Disconnect this Mac until you reconnect or restart MacRes",
                    )
                };
                if pill(
                    ui,
                    rect(edit.left() - 135., y - 15., 126., 30.),
                    label,
                    glyph,
                    if retry { MINT } else { GOLD },
                    hover,
                ) {
                    if retry {
                        self.retry(idx - 1);
                    } else {
                        self.disconnect(idx - 1);
                    }
                    return Action::None;
                }
            }
        }
        let h = peer.map_or(history, |p| &p.history);
        let area = r.with_min_y(y + 45.);
        let width = (area.width() - 12.) / 2.;
        let height = (area.height() - 12.) / 2.;
        let trace = |name, metric, color| Trace::new(h, window, name, metric, color, 1.);
        let cell = |col: f32, row: f32| {
            rect(
                area.left() + col * (width + 12.),
                area.top() + row * (height + 12.),
                width,
                height,
            )
        };
        card(
            ui,
            cell(0., 0.),
            Glyph::Cpu,
            "CPU",
            &[trace("CPU", Metric::Cpu, MINT)],
            current,
        );
        card(
            ui,
            cell(1., 0.),
            Glyph::Ram,
            "MEMORY",
            &[trace("Memory", Metric::Memory, BLUE)],
            current,
        );
        card(
            ui,
            cell(0., 1.),
            Glyph::Drive,
            "DISK I/O",
            &[
                trace("Read", Metric::Read, CORAL),
                trace("Write", Metric::Write, GOLD),
            ],
            current,
        );
        card(
            ui,
            cell(1., 1.),
            Glyph::Network,
            "NETWORK",
            &[
                trace("Down", Metric::Download, CYAN),
                trace("Up", Metric::Upload, PINK),
            ],
            current,
        );
        Action::None
    }
}
