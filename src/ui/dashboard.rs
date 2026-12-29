use super::{
    chart::{Trace, graph, inspect_pointer},
    format as fmt,
    glyph::Glyph,
    style::*,
    tiles::{Action, Tiles},
};
use crate::{
    history::{History, Metric, percent},
    telemetry::{Rail, Sample},
};
use eframe::egui::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Instrument {
    Cpu,
    Gpu,
    Memory,
    Power,
    Network,
    Disk,
}

impl Instrument {
    pub const ALL: [Self; 6] = [
        Self::Cpu,
        Self::Gpu,
        Self::Memory,
        Self::Power,
        Self::Network,
        Self::Disk,
    ];
    pub fn style(self, pal: &Palette) -> (&'static str, Glyph, Color32) {
        let mac = pal.id == Skin::MacOS;
        match self {
            Self::Cpu => ("CPU", Glyph::Cpu, pal.accent),
            Self::Gpu => ("GPU", Glyph::Gpu, pal.secondary),
            Self::Memory => (
                if mac { "Memory" } else { "MEMORY" },
                Glyph::Ram,
                pal.memory,
            ),
            Self::Power => (
                if mac { "Power" } else { "POWER" },
                Glyph::Bolt,
                pal.warning,
            ),
            Self::Network => (
                if mac { "Network" } else { "NETWORK" },
                Glyph::Network,
                pal.network,
            ),
            Self::Disk => (
                if mac { "Disk I/O" } else { "DISK I/O" },
                Glyph::Drive,
                pal.danger,
            ),
        }
    }
}

pub struct Dashboard<'a> {
    pub(super) tiles: Tiles,
    pub data: &'a Sample,
    pub history: &'a History,
    pub seconds: u64,
    pub tween: f32,
    pub previous_cores: &'a [f32],
}

impl Dashboard<'_> {
    pub fn trace(&self, name: &'static str, metric: Metric, color: Color32) -> Trace {
        Trace::new(self.history, self.seconds, name, metric, color, self.tween)
    }

    fn meter(&self, metric: Metric, value: Option<f32>) -> f32 {
        let Some(end) = value else { return 0.0 };
        if self.tween >= 1.0 {
            return end;
        }
        let trace = self.history.series(metric, self.seconds);
        let previous = trace
            .points
            .iter()
            .rev()
            .nth(1)
            .filter(|p| p.0 <= 7.5)
            .and_then(|p| p.1)
            .unwrap_or(end);
        lerp(previous..=end, self.tween)
    }

    pub fn subtitle(&self, kind: Instrument) -> String {
        let h = &self.data.host;
        match kind {
            Instrument::Cpu => compact_cpu(&h.cpu_name),
            Instrument::Gpu => self
                .data
                .gpu
                .as_ref()
                .map_or_else(|| "No adapter".into(), |g| compact_gpu(&g.name)),
            Instrument::Memory => {
                if h.memory.total > 0 {
                    format!("{} unified", fmt::gb(h.memory.total))
                } else {
                    String::new()
                }
            }
            Instrument::Power => match self.data.power_reading().0 {
                Rail::System => self
                    .data
                    .power
                    .total_source
                    .unwrap_or("System meter")
                    .into(),
                scope => scope.label().into(),
            },
            Instrument::Network => match h.network.interfaces.as_slice() {
                [] => "No active link".into(),
                [one] => one.name.clone(),
                many => format!("{} interfaces", many.len()),
            },
            Instrument::Disk => h
                .disk
                .drives
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>()
                .join("  ·  "),
        }
    }

    pub(super) fn show(&self, ui: &Ui, r: Rect, top_height: f32, gap: f32) -> Option<Action> {
        let mut panels = self.tiles.panels(r, top_height, gap).peekable();
        if panels.peek().is_none() {
            return super::detail::action(
                ui,
                r.with_max_x(r.left() + 136.),
                "Edit Layout",
                Glyph::Edit,
            )
            .then_some(Action::Edit);
        }
        let mut action = None;
        for (kind, panel) in panels {
            if self.instrument(ui, panel, kind) {
                action = Some(Action::Open(kind));
            }
        }
        ui.interact(r, ui.scope_id().with("dashboard-menu"), Sense::hover())
            .container_context_menu(|ui| {
                if ui.button("Edit Layout").clicked() {
                    action = Some(Action::Edit);
                    ui.close();
                }
            });
        action
    }

    fn instrument(&self, ui: &Ui, r: Rect, kind: Instrument) -> bool {
        let pal = palette(ui.ctx());
        let (title, glyph, accent) = kind.style(pal);
        let response = click(ui, r, ("panel", kind));
        let p = ui.painter().with_clip_rect(r.expand(2.0));
        let hovered = response.hovered() || response.has_focus();
        let terminal = pal.id == Skin::Terminal;
        let frame = if terminal {
            r.with_min_y(r.top() + 10.)
        } else {
            r
        };
        panel(
            &p,
            frame,
            if hovered {
                blend(pal.edge, accent, 0.72)
            } else {
                pal.edge
            },
            pal.panel,
        );
        let margin = if r.width() < 320.0 { 12.0 } else { 16.0 };
        let inner = r.shrink(margin);

        let x = inner.left();
        let bottom = matches!(
            kind,
            Instrument::Power | Instrument::Network | Instrument::Disk
        );
        let small = bottom && r.width() < 300.;
        let top = if terminal {
            if bottom {
                frame.top() + 24.
            } else {
                frame.top()
            }
        } else {
            r.top() + if r.height() < 145. { 20. } else { 25. }
        };
        let header = if terminal {
            // The shortcut belongs to the instrument even after a layout change.
            let key = Instrument::ALL
                .iter()
                .position(|&which| which == kind)
                .unwrap()
                + 1;
            let label = p.layout_no_wrap(title.to_owned(), mono(13.5), pal.bright);
            let strip = rect(x - 4., frame.top() - 9., label.size().x + 35., 18.);
            fill(&p, strip, pal.base);
            left(&p, x + 2., frame.top(), key, mono(13.), pal.network);
            left(&p, x + 18., frame.top(), title, mono(13.5), accent);
            strip
        } else {
            let mark = if bottom && hovered {
                Glyph::Expand
            } else {
                glyph
            };
            mark.paint(
                &p,
                pos2(x + 11., top),
                if bottom && hovered { 15. } else { 24. },
                accent,
            );
            left(
                &p,
                x + if small { 28. } else { 32. },
                top,
                title,
                pal.display(if small { 22. } else { 25. }),
                pal.bright,
            )
        };
        let body = Rect::from_min_max(
            pos2(inner.left(), top + 18.0),
            pos2(inner.right(), r.bottom() - 13.0),
        );
        if bottom {
            // Meter values occupy the title row. Keep the charts aligned at
            // both edges, independent of the current units or digit count.
            let row = Rect::from_min_max(
                pos2(
                    if terminal {
                        x
                    } else {
                        header.right() + if small { 5. } else { 10. }
                    },
                    top - 17.,
                ),
                pos2(inner.right(), top + 17.),
            );
            let plot = body.shrink2(vec2(0., 3.));
            if kind == Instrument::Power {
                self.power(ui, row, plot);
            } else {
                self.transfer(ui, row, plot, kind);
            }
            let clicked = response.clicked();
            if hovered && ui.rect_contains_pointer(r.with_max_y(body.top())) {
                let source = self.subtitle(kind);
                let subtitle = match kind {
                    Instrument::Network => "Download / upload",
                    Instrument::Disk => "Disk read / write",
                    _ => "Power sources",
                };
                response.on_hover_text(if source.is_empty() {
                    subtitle.into()
                } else {
                    format!("{subtitle}   ·   {source}")
                });
            }
            return clicked;
        }
        // A percentage tile can move into the shorter row. Give its
        // reading the subtitle slot so the history still has room.
        if r.height() < 180. {
            let h = &self.data.host;
            let (metric, value) = match kind {
                Instrument::Cpu => (Metric::Cpu, h.cpu_valid.then_some(h.cpu_pct)),
                Instrument::Gpu => (
                    Metric::Gpu,
                    self.data.gpu.as_ref().and_then(|g| g.usage_pct),
                ),
                Instrument::Memory => (Metric::Memory, percent(h.memory.used, h.memory.total)),
                _ => unreachable!(),
            };
            let text = fmt::percent(value);
            let font = mono(15.);
            let color = if terminal && matches!(metric, Metric::Cpu | Metric::Gpu) {
                value.map_or(pal.muted, |pct| pal.load_color(pct))
            } else {
                accent
            };
            let slot = rect(
                header.right() + 5.,
                top - 14.,
                inner.right() - header.right() - 5.,
                28.,
            );
            if terminal {
                // Break the top border behind the reading, as for the title.
                let w = p.layout_no_wrap(text.clone(), font.clone(), color).size().x;
                fill(
                    &p,
                    rect(slot.right() - w - 5., top - 9., w + 10., 18.),
                    pal.base,
                );
            }
            fit(&p, slot, &text, font, color, true);
            graph(
                ui,
                body,
                &[self.trace(title, metric, accent)],
                false,
                body.height() >= 88.,
            );
            return response.clicked();
        }
        let name = self.subtitle(kind);
        let end = inner.right() - if hovered { 20.0 } else { 0.0 };
        let font = sans(if r.width() < 330. { 12. } else { 13.5 });
        let subtitle = rect(
            header.right() + 9.,
            top - 13.,
            end - header.right() - 9.,
            26.,
        );
        if terminal && !name.is_empty() {
            let w = p
                .layout_no_wrap(name.clone(), font.clone(), pal.muted)
                .size()
                .x;
            let cover = subtitle
                .with_min_x((end - w).max(subtitle.left()))
                .shrink2(vec2(-5., 4.));
            fill(&p, cover, pal.base);
        }
        fit(&p, subtitle, &name, font, pal.muted, true);
        if hovered {
            Glyph::Expand.paint(&p, pos2(inner.right() - 6.0, top), 11.0, accent);
        }
        match kind {
            Instrument::Cpu => self.cpu(ui, body),
            Instrument::Gpu => self.gpu(ui, body),
            Instrument::Memory => self.memory(ui, body),
            _ => unreachable!(),
        }
        response.clicked()
    }

    fn cpu(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let data = &self.data.host;
        let p = ui.painter();
        let compact = r.height() < 160.;
        let mid = r.top() + if compact { 17. } else { 23. };
        let end = reading(
            p,
            r.left(),
            mid,
            data.cpu_valid.then_some(data.cpu_pct),
            "%",
            pal.accent,
            if compact { 36. } else { 46. },
        );
        // Keep the identity and clock in place when 9.9% becomes 100.0%
        // or the temperature gains a digit.
        let mut edge = r.right();
        if let Some(temp) = self.data.power.cpu_temp_c {
            right(
                p,
                edge,
                mid + 1.,
                fmt::temp(Some(temp)),
                mono(13.),
                pal.warning,
            );
            edge -= 55.;
        }
        if data.freq_mhz > 0 && edge - end >= 82. {
            right(
                p,
                edge,
                mid + 1.,
                fmt::clock(data.freq_mhz),
                mono(13.),
                pal.text,
            );
            edge -= 82.;
        }
        let count = data.cores.len();
        if count > 0 {
            let max_reading = if compact { 90. } else { 115. };
            let label = if data.topology.is_empty() {
                format!("{count} cores")
            } else if edge - r.left() - max_reading > 175. {
                format!("{count} cores  /  {}", data.topology)
            } else {
                data.topology.clone()
            };
            // On a resized tile, prefer a complete core count to half a topology.
            let room = edge - end - 8.;
            let font = sans(13.5);
            for text in [label, format!("{count} cores")] {
                let galley = p.layout_no_wrap(text, font.clone(), pal.text);
                if galley.size().x <= room {
                    let at = pos2(edge - galley.size().x, mid + 1. - galley.size().y / 2.);
                    p.galley(at, galley, pal.text);
                    break;
                }
            }
        }
        // Match the two neighbouring plots. The strip below is a snapshot
        // of the individual cores, separate from the CPU history.
        let trace = self.trace("CPU", Metric::Cpu, pal.accent);
        let stats = trace.stats();
        let graph_top = mid + if compact { 20. } else { 26. };
        let footer = r.bottom() - if compact { 23. } else { 32. };
        let plot = r.with_min_y(graph_top).with_max_y(footer - 16.);
        graph(ui, plot, &[trace], false, !compact);

        let y = footer - 3.;
        if stats.count > 0 && r.width() >= 330. && data.cpu_valid && count > 0 {
            let font = mono(if compact { 11.5 } else { 12.5 });
            right(
                p,
                r.right(),
                y,
                format!("Peak {:.1}%", stats.max),
                font.clone(),
                pal.text,
            );
            right(
                p,
                r.right() - 99.,
                y,
                format!("Avg {:.1}%", stats.avg),
                font,
                pal.text,
            );
        }
        if !data.cpu_valid || count == 0 {
            left(
                p,
                r.left(),
                y,
                "Waiting for CPU counters",
                sans(12.5),
                pal.muted,
            );
            return;
        }
        let area = r.with_min_y(y + 10.).with_max_y(r.bottom() + 3.);
        let hovered = core_meters(ui, area, data, self.previous_cores, self.tween);
        if let Some(i) = hovered {
            left(p, r.left(), y, data.core_label(i), mono(12.), pal.bright);
            if r.width() > 402.
                && let Some(&mhz) = data.core_clocks.get(i).filter(|&&mhz| mhz > 0)
            {
                right(p, r.left() + 211., y, fmt::clock(mhz), mono(12.), pal.text);
            }
            right(
                p,
                r.left() + 132.,
                y,
                fmt::percent(Some(data.cores[i])),
                mono(12.5),
                core_color(pal, data.cores[i]),
            );
        } else {
            left(p, r.left(), y, "Load per core", sans(13.), pal.text);
        }
    }

    fn gpu(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let Some(g) = &self.data.gpu else {
            center(
                p,
                r.center().x,
                r.center().y,
                "No hardware GPU detected",
                sans(13.0),
                pal.muted,
            );
            return;
        };
        let compact = r.height() < 160.0;
        let x = r.left();
        let y = r.top() + if compact { 17.0 } else { 23.0 };
        let end = reading(
            p,
            x,
            y,
            g.usage_pct,
            "%",
            pal.secondary,
            if compact { 36.0 } else { 46.0 },
        );
        let mut extra = Vec::new();
        if let Some(t) = g.temp_c {
            extra.push(fmt::temp(Some(t)));
        }
        if let Some(m) = g.clock_mhz {
            extra.push(fmt::clock(m));
        }
        if r.right() - end < 130.0 {
            extra.truncate(1);
        }
        fit(
            p,
            rect(end + 4.0, y - 10.0, r.right() - end - 4.0, 24.0),
            &extra.join("  ·  "),
            mono(13.0),
            pal.text,
            true,
        );
        let start = y + if compact { 20.0 } else { 26.0 };
        let y_mem = r.bottom() - if compact { 23.0 } else { 32.0 };
        graph(
            ui,
            rect(x, start, r.width(), y_mem - start - 16.0),
            &[self.trace("GPU", Metric::Gpu, pal.secondary)],
            false,
            !compact,
        );
        let (label, used, total) = ("Unified", g.vram_used, g.vram_total);
        left(p, x, y_mem, label, sans(13.5), pal.text);
        let desc = used.map_or_else(|| fmt::DASH.into(), |v| fmt::pair(v, total));
        right(
            p,
            r.right(),
            y_mem,
            desc,
            mono(if r.width() < 245.0 { 11.5 } else { 13.5 }),
            pal.bright,
        );
        let height = if compact { 8.0 } else { 13.0 };
        segmented(
            p,
            rect(x, r.bottom() - height, r.width(), height),
            self.meter(Metric::Vram, used.and_then(|v| percent(v, total))),
            pal.secondary,
            8.0,
        );
    }

    fn memory(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let m = &self.data.host.memory;
        let p = ui.painter();
        let x = r.left();
        let compact = r.height() < 160.0;
        let y = r.top() + if compact { 17.0 } else { 23.0 };
        let pct = percent(m.used, m.total);
        let end = reading(
            p,
            x,
            y,
            pct,
            "%",
            pal.memory,
            if compact { 36.0 } else { 46.0 },
        );
        let t = if m.total == 0 {
            fmt::DASH.into()
        } else if r.right() - end > 112.0 {
            format!("{} used", fmt::gb(m.used))
        } else {
            fmt::gb(m.used)
        };
        fit(
            p,
            rect(end + 2.0, y - 9.0, r.right() - end - 2.0, 22.0),
            &t,
            mono(13.0),
            pal.text,
            true,
        );
        let start = y + if compact { 20.0 } else { 26.0 };
        let gauge_h = if compact { 8.0 } else { 13.0 };
        let line_y = r.bottom() - if compact { 23.0 } else { 32.0 };
        let graph_end = line_y - 16.0;
        graph(
            ui,
            rect(x, start, r.width(), graph_end - start),
            &[self.trace("Memory", Metric::Memory, pal.memory)],
            false,
            !compact,
        );
        if m.total > 0 {
            let small = r.width() < 283.0;
            let label = sans(if small { 12.0 } else { 13.0 });
            let font = mono(if small { 11.5 } else { 13.0 });
            let free = fmt::gb(m.total.saturating_sub(m.used));
            if !compact && r.width() > 260.0 {
                let y = line_y;
                let cache = fmt::gb(m.swap_used);
                let name = if small { "Avail" } else { "Available" };
                let left_part = left(p, x, y, name, label.clone(), pal.muted);
                left(p, left_part.right() + 5.0, y, free, font.clone(), pal.text);
                let num = right(p, r.right(), y, cache, font.clone(), pal.text);
                right(p, num.left() - 5.0, y, "Swap", label.clone(), pal.muted);
            } else {
                left(p, x, line_y, "Available", label, pal.text);
                right(p, r.right(), line_y, free, font, pal.bright);
            }
        }
        segmented(
            p,
            rect(x, r.bottom() - gauge_h, r.width(), gauge_h),
            self.meter(Metric::Memory, pct),
            pal.memory,
            8.0,
        );
    }

    fn power(&self, ui: &Ui, row: Rect, plot: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let (scope, watts) = self.data.power_reading();
        let y = row.center().y;
        let stacked = row.width() < 385.;
        let size = if stacked { 27. } else { 32. };
        let end = reading(p, row.left(), y, watts, "W", pal.warning, size);
        // Keep the scope legible before allocating room for component watts.
        // A system total and CPU + GPU are different measurements.
        let font = sans(if stacked { 11.5 } else { 12.5 });
        let label = p.layout_no_wrap(scope.label().into(), font.clone(), pal.muted);
        let room = row.right() - end - 17.;
        let limit = (room - label.size().x) / 2.;
        let stacked = stacked || limit < 112.;
        let pitch = if stacked { limit.min(65.) } else { 112. };
        let components = pitch >= 54.;
        let split = if components {
            row.right() - pitch * 2.
        } else {
            row.right()
        };
        let source = p.layout_no_wrap(self.subtitle(Instrument::Power), font, pal.muted);
        let name = if source.size().x <= split - end - 17. {
            source
        } else {
            label
        };
        if name.size().x <= split - end - 7. {
            p.galley(pos2(end + 7., y - name.size().y / 2.), name, pal.muted);
        }
        if components {
            for (i, (name, w, color)) in [
                ("CPU", self.data.power.cpu_watts, pal.accent),
                ("GPU", self.data.gpu_watts(), pal.secondary),
            ]
            .into_iter()
            .enumerate()
            {
                let x = split + i as f32 * pitch;
                let title_y = y - if stacked { 7. } else { 0. };
                fill(p, rect(x + 5., title_y - 3., 6., 6.), color);
                left(
                    p,
                    x + 16.,
                    title_y,
                    name,
                    sans(12.),
                    if stacked { color } else { pal.muted },
                );
                let amount = fmt::watts(w);
                let width = if stacked { pitch - 3. } else { pitch - 46. };
                let font = mono(13_f32.min(width / (amount.len() as f32 * 0.61)));
                if stacked {
                    left(p, x + 5., y + 8., amount, font, pal.text);
                } else {
                    right(p, x + pitch - 8., y, amount, font, pal.text);
                }
            }
        }
        graph(
            ui,
            plot,
            &[self.trace(scope.label(), Metric::Power(scope), pal.warning)],
            false,
            plot.height() >= 88.,
        );
    }

    fn transfer(&self, ui: &Ui, row: Rect, plot: Rect, kind: Instrument) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let h = &self.data.host;
        let network = kind == Instrument::Network;
        let (values, valid) = if network {
            (
                [
                    ("Down", Metric::Download, h.network.down_bps, pal.network),
                    ("Up", Metric::Upload, h.network.up_bps, pal.upload),
                ],
                h.network.valid,
            )
        } else {
            (
                [
                    ("Read", Metric::Read, h.disk.read_bps, pal.danger),
                    ("Write", Metric::Write, h.disk.write_bps, pal.warning),
                ],
                h.disk.valid,
            )
        };
        let pitch = row.width() * 0.5;
        let stacked = pitch < 91.;
        let wide = pitch >= 115.;
        let y = row.center().y;
        // Center a stable pair of rate columns even as units change.
        let plots = values.map(|(name, id, _, c)| self.trace(name, id, c));
        for (i, (label, _, bytes, color)) in values.into_iter().enumerate() {
            let end = row.left() + (i + 1) as f32 * pitch - if i == 0 { 5. } else { 0. };
            let x = row.left() + i as f32 * pitch + if i == 0 { 0. } else { 5. };
            let (value, units) = if valid {
                fmt::rate_parts(bytes)
            } else {
                (fmt::DASH.into(), "")
            };
            let unit_font = mono(if stacked {
                10.5
            } else if pitch >= 128. {
                12.5
            } else {
                11.5
            });
            let val_y = if stacked { y - 5.5 } else { y };
            let unit_w = if stacked || units.is_empty() {
                0.
            } else {
                p.layout_no_wrap(units.into(), unit_font.clone(), pal.text)
                    .size()
                    .x
                    + 4.
            };
            let left_width = if wide { 37. } else { 16. };
            let font = pal.display(if stacked {
                22.
            } else if pitch >= 128. {
                28.
            } else {
                25.
            });
            let natural = p
                .layout_no_wrap(value.clone(), font.clone(), color)
                .size()
                .x;
            let space = (end - x - unit_w - left_width).max(12.);
            let scale = (space / natural.max(1.)).min(1.);
            let number = right(
                p,
                end - unit_w,
                val_y,
                value,
                FontId::new(font.size * scale, font.family),
                color,
            );
            if wide {
                right(
                    p,
                    number.left() - 5.,
                    val_y,
                    label,
                    sans(12.),
                    if valid { pal.text } else { pal.muted },
                );
            } else if network {
                let arrow = if i == 0 { Glyph::Down } else { Glyph::Up };
                arrow.paint(p, pos2(number.left() - 9., val_y), 12., color);
            } else {
                right(
                    p,
                    number.left() - 5.,
                    val_y,
                    if i == 0 { "R" } else { "W" },
                    mono(12.),
                    color,
                );
            }
            right(
                p,
                end,
                if stacked { y + 9. } else { y + 1. },
                units,
                unit_font,
                pal.text,
            );
        }
        graph(ui, plot, &plots, true, plot.height() >= 88.);
    }
}

pub fn reading(
    p: &Painter,
    x: f32,
    y: f32,
    value: Option<f32>,
    suffix: &str,
    accent: Color32,
    size: f32,
) -> f32 {
    let pal = palette(p.ctx());
    let Some(n) = value else {
        return left(p, x, y, fmt::DASH, sans(size * 0.65), pal.muted).right();
    };
    let value = if n > 999.95 {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    };
    if pal.id == Skin::Winamp && suffix == "%" && n.is_finite() && n.is_sign_positive() {
        return super::analyzer::digits(p, pos2(x, y), &value, size, accent);
    }
    let accent = if pal.id == Skin::Terminal
        && suffix == "%"
        && (accent == pal.accent || accent == pal.secondary)
    {
        pal.load_color(n)
    } else {
        accent
    };
    let a = left(p, x, y, value, pal.display(size), accent);
    left(
        p,
        a.right() + 3.0,
        y + size * 0.095,
        suffix,
        pal.display(size * 0.65),
        accent,
    )
    .right()
}

pub fn core_grid(
    ui: &Ui,
    area: Rect,
    host: &crate::telemetry::host::HostSample,
    columns: &[usize],
    previous: &[f32],
    tween: f32,
) -> Option<usize> {
    let pal = palette(ui.ctx());
    let cores = &host.cores;
    let p = ui.painter().with_clip_rect(area);
    let cursor = inspect_pointer(ui, area);
    let mut hovered = None;
    let cols = columns.len().max(1);
    let rows = columns.iter().copied().max().unwrap_or(1);
    let row_h = area.height() / rows as f32;
    let spacing = if area.width() / cols as f32 > 71.0 {
        12.0
    } else {
        7.0
    };
    let pitch = (area.width() + spacing) / cols as f32;
    let mut column = 0;
    let mut first = 0;
    for (i, &pct) in cores.iter().enumerate() {
        if i == first + columns[column] {
            first = i;
            column += 1;
        }
        let x = area.left() + pitch * column as f32;
        let y = area.top() + row_h * ((i - first) as f32 + 0.5);
        let w = pitch - spacing;
        let size = if pitch > 94.0 && row_h > 18.0 {
            12.5
        } else if pitch > 68. && row_h >= 16. {
            11.5
        } else {
            10.5
        };
        let level = previous.get(i).map_or(pct, |&v| lerp(v..=pct, tween));
        let color = core_color(pal, level);
        let number = left(
            &p,
            x,
            y,
            host.core_labels
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("{i:02}")),
            mono(size),
            pal.muted,
        );
        let end = x + w;
        let start = number.right() + 4.0;
        let tail = if w >= 60.0 {
            if size > 12. {
                35.0
            } else if size > 11. {
                31.0
            } else {
                28.0
            }
        } else {
            0.0
        };
        if tail > 0.0 {
            right(
                &p,
                end,
                y,
                format!("{pct:.0}%"),
                mono(size),
                if pct > 0.1 { pal.text } else { pal.dim },
            );
        }
        let h = (row_h * 0.48).clamp(5.0, 12.0);
        let range = end - tail - start;
        if range >= 14.0 {
            segmented(
                &p,
                rect(start, y - h / 2.0, range, h),
                level,
                color,
                if range > 64.0 { 5.0 } else { 3.0 },
            );
        } else {
            fill(
                &p,
                rect(start, y - h / 2.0, range, h),
                blend(pal.line, color, (level / 100.0).sqrt()),
            );
        }
        if cursor.is_some_and(|pos| rect(x, y - row_h / 2., w, row_h).contains(pos)) {
            hovered = Some(i);
        }
    }
    hovered
}
fn core_color(pal: &Palette, load: f32) -> Color32 {
    if pal.id == Skin::Terminal {
        pal.load_color(load)
    } else if load >= 90.0 {
        pal.danger
    } else if load >= 75.0 {
        pal.warning
    } else {
        pal.accent
    }
}

/// One vertical meter per core. Wrap dense machines into extra
/// rows and keep the whole cell (including its gutters) easy to hit.
fn core_meters(
    ui: &Ui,
    area: Rect,
    host: &crate::telemetry::host::HostSample,
    previous: &[f32],
    tween: f32,
) -> Option<usize> {
    let pal = palette(ui.ctx());
    let cores = &host.cores;
    let p = ui.painter();
    let per_row = (area.width() / 5.).floor().max(1.) as usize;
    let max_rows = (area.height() / 3.).floor().max(1.) as usize;
    let rows = cores.len().div_ceil(per_row).clamp(1, max_rows);
    let cols = cores.len().div_ceil(rows).max(1);
    let pitch = area.width() / cols as f32;
    let row_h = area.height() / rows as f32;
    let hovered = inspect_pointer(ui, area).and_then(|pos| {
        let col = (((pos.x - area.left()) / pitch) as usize).min(cols - 1);
        let row = (((pos.y - area.top()) / row_h) as usize).min(rows - 1);
        let i = row * cols + col;
        (i < cores.len()).then_some(i)
    });
    let height = if rows > 1 { row_h - 1. } else { row_h };
    let steps = (height / 4.).round().max(1.) as usize;
    let ppp = p.pixels_per_point();
    let snap = |v: f32| (v * ppp).round() / ppp;
    // Separate efficiency, performance and super cores where identified.
    let inset = |first: usize, boundary: usize| {
        if boundary == 0 || boundary == cols || pitch * ppp < 2. {
            0.
        } else if pitch >= 9.
            && (host.tier(first + boundary) != host.tier(first + boundary - 1)
                || (host.tier(first + boundary).is_none() && boundary.is_multiple_of(8)))
        {
            2.5
        } else if pitch >= 8. {
            1.
        } else {
            0.5 / ppp
        }
    };
    let mut mesh = Mesh::default();
    mesh.reserve_vertices((cores.len() * steps + 1) * 4);
    mesh.reserve_triangles((cores.len() * steps + 1) * 2);
    for (i, &value) in cores.iter().enumerate() {
        let col = i % cols;
        let x = area.left() + pitch * col as f32;
        let y = area.top() + row_h * (i / cols) as f32;
        let active = hovered == Some(i);
        let left = snap(x + inset(i - col, col));
        let right = snap(x + pitch - inset(i - col, col + 1));
        let level = previous.get(i).map_or(value, |&v| lerp(v..=value, tween));
        let color = core_color(pal, level);
        let off = if active { pal.readout_edge } else { pal.line };
        let bottom = y + height;
        if pal.id == Skin::MacOS && right - left >= 6. && height >= 5. {
            let track = Rect::from_min_max(pos2(left, y), pos2(right, bottom));
            let bar = track.with_min_y(bottom - height * (level / 100.).clamp(0., 1.));
            p.rect_filled(track, 3., off);
            if bar.is_positive() {
                p.rect_filled(bar, 3., color);
            }
            continue;
        }
        let step = height / steps as f32;
        for k in 0..steps {
            let lit = (level * 0.01 * steps as f32 - k as f32).clamp(0., 1.);
            let low = snap(bottom - step * k as f32);
            let high =
                snap(bottom - step * (k + 1) as f32) + if k + 1 < steps { 1. / ppp } else { 0. };
            let bar = Rect::from_min_max(pos2(left, high), pos2(right, low));
            if bar.is_positive() {
                mesh.add_colored_rect(bar, blend(off, color, lit));
            }
        }
        if active {
            // Remain visible even on a fully lit or idle meter.
            let y = snap(bottom);
            mesh.add_colored_rect(
                Rect::from_min_max(pos2(left, y - 1. / ppp), pos2(right, y)),
                pal.bright,
            );
        }
    }
    p.add(mesh);
    hovered
}

fn compact_cpu(name: &str) -> String {
    let s = name
        .replace("(TM)", "")
        .replace("(R)", "")
        .replace("Processor", "")
        .replace(" CPU", "")
        .trim()
        .to_owned();
    if let Some((model, n)) = s.rsplit_once(' ')
        && n.ends_with("-Core")
    {
        return model.into();
    }
    s
}
fn compact_gpu(name: &str) -> String {
    name.replace("NVIDIA GeForce", "GeForce")
        .replace("(TM)", "")
        .replace("(R)", "")
}
