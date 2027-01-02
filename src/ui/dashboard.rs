use super::{
    chart::{AXIS_HEIGHT, Trace, graph, inspect_pointer},
    format as fmt, glide,
    glyph::Glyph,
    style::*,
};
use crate::{
    history::{History, Metric, percent},
    telemetry::{Rail, Sample},
};
use egui::*;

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
        let mac = pal.id.light();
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
    pub data: &'a Sample,
    pub history: &'a History,
    pub seconds: u64,
    /// Position of charts and of readouts between the last two readings.
    pub glide: f32,
    pub tween: f32,
    pub previous_cores: &'a [f32],
}

impl Dashboard<'_> {
    pub fn trace(&self, name: &'static str, metric: Metric, color: Color32) -> Trace {
        Trace::new(self.history, self.seconds, name, metric, color, self.glide)
    }

    // Only a visible, moving fill needs frames after the chart settles.
    pub(super) fn core_tween(&self, ctx: &Context) -> f32 {
        if self.tween < 1.
            && !self.previous_cores.is_empty()
            && self.previous_cores != self.data.host.cores
        {
            ctx.request_repaint_after(glide::FRAME);
        }
        self.tween
    }

    fn meter(&self, ctx: &Context, metric: Metric, value: Option<f32>) -> f32 {
        let Some(end) = value else { return 0. };
        if self.tween < 1.
            && let Some(start) = self.history.previous_meter(metric)
            && start != end
        {
            ctx.request_repaint_after(glide::FRAME);
            return lerp(start..=end, self.tween);
        }
        end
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

    pub(super) fn instrument(&self, ui: &Ui, kind: Instrument, response: Response) -> bool {
        let pal = palette(ui.ctx());
        let (title, glyph, accent) = kind.style(&pal);
        let r = response.rect;
        let p = ui.painter().with_clip_rect(r.expand(2.0));
        let hovered = !response.dragged() && (response.hovered() || response.has_focus());
        panel(
            &p,
            r,
            if response.dragged() {
                accent
            } else if hovered {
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
        let top = r.top() + remap_clamp(r.height(), 130.0..=145., 20.0..=25.).round();
        let header = if pal.id == Skin::Studio {
            let mark = if hovered { Glyph::Expand } else { glyph };
            mark.paint(&p, pos2(x + 9., top), 18., accent);
            left(
                &p,
                x + 25.,
                top,
                title,
                sans(if small { 13.5 } else { 14.5 }),
                pal.muted,
            )
        } else {
            let mark = if hovered { Glyph::Expand } else { glyph };
            mark.paint(
                &p,
                pos2(x + 11., top),
                if hovered { 15. } else { 24. },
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
                pos2(header.right() + if small { 5. } else { 10. }, top - 17.),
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
        let title_hovered = hovered && ui.rect_contains_pointer(r.with_max_y(body.top()));
        let color = if pal.id == Skin::Studio {
            pal.bright
        } else {
            accent
        };
        let compact = r.height() < 180.;
        let start = header.right() + 14.;
        let widest = if compact {
            0.
        } else {
            max_percent_width(&p, &pal)
        };
        let room = inner.right() - widest - 10. - start;
        let facts = if title_hovered || (!compact && room > 0.) {
            self.facts(kind, &pal)
        } else {
            Vec::new()
        };
        // A percentage tile can move into the shorter row. Give its
        // reading the subtitle slot so the history still has room.
        if compact {
            let text = fmt::percent(value);
            let font = mono(15.);
            let slot = rect(
                header.right() + 5.,
                top - 14.,
                inner.right() - header.right() - 5.,
                28.,
            );
            fit(&p, slot, &text, font, color, true);
            percentage_graph(ui, body, self.trace(title, metric, accent));
        } else {
            // Put the current percentage above the newest end of the chart.
            // Facts start at the title and give way from the left, so
            // the reading stays whole in a narrow tile.
            let size = 36. * ((inner.right() - start) / widest).min(1.);
            percentage(&p, inner.right(), top, value, color, size);
            let mut kept = Vec::with_capacity(facts.len());
            let mut used = 0.;
            for fact in facts.iter().rev() {
                let text = p.layout_no_wrap(fact.text.clone(), fact.font.clone(), fact.color);
                let mut width = text.size().x;
                if !fact.widest.is_empty() {
                    let max = p.layout_no_wrap(fact.widest.clone(), fact.font.clone(), fact.color);
                    width = width.max(max.size().x);
                }
                used += width + 16.;
                if used > room {
                    break;
                }
                kept.push((text, width, fact.color));
            }
            let mut x = start;
            for (text, width, color) in kept.into_iter().rev() {
                p.galley(pos2(x, top + 1. - text.size().y * 0.5), text, color);
                x += width + 16.;
            }
            match kind {
                Instrument::Cpu => self.cpu(ui, body),
                Instrument::Gpu => self.gpu(ui, body),
                _ => self.memory(ui, body),
            }
        }
        let clicked = response.clicked();
        if title_hovered && !facts.is_empty() {
            let facts: Vec<_> = facts.into_iter().map(|fact| fact.text).collect();
            response.on_hover_text(facts.join("   ·   "));
        }
        clicked
    }

    /// Details for a percentage tile's title line, least important first.
    fn facts(&self, kind: Instrument, pal: &Palette) -> Vec<Fact> {
        let h = &self.data.host;
        let fact = |text, widest, color| Fact {
            text,
            widest,
            font: mono(13.),
            color,
        };
        let name = |text| Fact {
            text,
            widest: String::new(),
            font: sans(13.5),
            color: pal.muted,
        };
        let mut facts = vec![name(self.subtitle(kind))];
        let (clock, temp, heat) = match kind {
            Instrument::Cpu => {
                if !h.topology.is_empty() {
                    facts.push(name(h.topology.clone()));
                } else if !h.cores.is_empty() {
                    facts.push(name(format!("{} cores", h.cores.len())));
                }
                let clock = Some(h.freq_mhz).filter(|&mhz| mhz > 0);
                (clock, self.data.power.cpu_temp_c, pal.warning)
            }
            Instrument::Gpu => {
                let gpu = self.data.gpu.as_ref();
                (
                    gpu.and_then(|g| g.clock_mhz),
                    gpu.and_then(|g| g.temp_c),
                    pal.text,
                )
            }
            _ => {
                if h.memory.total > 0 {
                    let used = |bytes| format!("{} used", fmt::gb(bytes));
                    facts.push(fact(used(h.memory.used), used(h.memory.total), pal.text));
                }
                (None, None, pal.text)
            }
        };
        // Reserve the widest value so later facts hold still as digits change.
        facts.extend(clock.map(|mhz| fact(fmt::clock(mhz), fmt::clock(9990), pal.text)));
        facts.extend(temp.map(|t| fact(fmt::temp(Some(t)), fmt::temp(Some(100.)), heat)));
        facts.retain(|fact| !fact.text.is_empty());
        facts
    }

    fn cpu(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let data = &self.data.host;
        let p = ui.painter();
        let compact = r.height() < 160.;
        let count = data.cores.len();
        // Match the two neighbouring plots. The strip below is a snapshot
        // of the individual cores, separate from the CPU history.
        let trace = self.trace("CPU", Metric::Cpu, pal.accent);
        let stats = trace.stats();
        let footer = r.bottom() - if compact { 23. } else { 32. };
        percentage_graph(ui, r, trace);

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
        let tween = self.core_tween(ui.ctx());
        let hovered = core_meters(ui, area, data, self.previous_cores, tween);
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
                core_color(&pal, data.cores[i]),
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
        let y_mem = r.bottom() - if compact { 23.0 } else { 32.0 };
        percentage_graph(ui, r, self.trace("GPU", Metric::Gpu, pal.secondary));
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
            self.meter(ui.ctx(), Metric::Vram, used.and_then(|v| percent(v, total))),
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
        let pct = percent(m.used, m.total);
        let gauge_h = if compact { 8.0 } else { 13.0 };
        let line_y = r.bottom() - if compact { 23.0 } else { 32.0 };
        percentage_graph(ui, r, self.trace("Memory", Metric::Memory, pal.memory));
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
            self.meter(ui.ctx(), Metric::Memory, pct),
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
        let end = if let Some(w) = watts {
            let ink = if pal.id == Skin::Studio {
                pal.bright
            } else {
                pal.warning
            };
            let label = left(p, row.left(), y, amount(w), pal.display(size), ink);
            left(
                p,
                label.right() + 3.,
                y + size * 0.095,
                "W",
                pal.display(size * 0.65),
                ink,
            )
        } else {
            left(p, row.left(), y, fmt::DASH, sans(size * 0.65), pal.muted)
        }
        .right();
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
        meter_graph(
            ui,
            plot,
            &[self.trace(scope.label(), Metric::Power(scope), pal.warning)],
            false,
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
        // Labels, numbers and units keep their own slots. Only the digits
        // change with a reading, never the position of the text around them.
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
            let width = |text: &str, font: &FontId| {
                p.layout_no_wrap(text.into(), font.clone(), pal.text)
                    .size()
                    .x
            };
            let unit_w = if stacked {
                0.
            } else {
                width("KiB/s", &unit_font) + 4.
            };
            let left_width = if wide { 37. } else { 16. };
            let font = pal.display(if stacked {
                22.
            } else if pitch >= 128. {
                28.
            } else {
                25.
            });
            // The largest value before the next unit is 1023.
            let widest = width("0000", &font);
            let space = (end - x - unit_w - left_width).max(12.);
            let scale = (space / widest.max(1.)).min(1.);
            let number_left = end - unit_w - widest * scale;
            right(
                p,
                end - unit_w,
                val_y,
                value,
                FontId::new(font_step(font.size * scale), font.family),
                color,
            );
            if wide {
                right(
                    p,
                    number_left - 5.,
                    val_y,
                    label,
                    sans(12.),
                    if valid { pal.text } else { pal.muted },
                );
            } else if network {
                let arrow = if i == 0 { Glyph::Down } else { Glyph::Up };
                arrow.paint(p, pos2(number_left - 9., val_y), 12., color);
            } else {
                right(
                    p,
                    number_left - 5.,
                    val_y,
                    if i == 0 { "R" } else { "W" },
                    mono(12.),
                    color,
                );
            }
            if stacked {
                right(p, end, y + 9., units, unit_font, pal.text);
            } else {
                left(p, end - unit_w + 4., y + 1., units, unit_font, pal.text);
            }
        }
        meter_graph(ui, plot, &plots, true);
    }
}

// Grow the space for labels as the tile grows. Taking their full height
// at once would make the graph shrink while dragging the divider down.
fn percentage_graph(ui: &Ui, body: Rect, trace: Trace) {
    let mut plot = body.with_min_y(body.top() + 3.);
    // Keep at least 72 points of history. Until the meters and time axis
    // fit, give them four of every five additional points.
    const FOOTER: f32 = 48. + AXIS_HEIGHT;
    let spare = ((plot.height() - 72.) * 0.8).round().clamp(0., FOOTER);
    let axis = spare == FOOTER;
    plot.set_bottom(plot.bottom() - spare + if axis { AXIS_HEIGHT } else { 0. });
    graph(ui, plot, &[trace], false, axis);
}

fn meter_graph(ui: &Ui, mut plot: Rect, traces: &[Trace], mirrored: bool) {
    // Power and transfer charts need only the time axis.
    let spare = ((plot.height() - 84.) * 0.5).round().clamp(0., AXIS_HEIGHT);
    let axis = spare == AXIS_HEIGHT;
    if !axis {
        plot.set_bottom(plot.bottom() - spare);
    }
    graph(ui, plot, traces, mirrored, axis);
}

/// One detail beside a tile's title. `widest` reserves room for its value.
struct Fact {
    text: String,
    widest: String,
    font: FontId,
    color: Color32,
}

fn amount(n: f32) -> String {
    if n > 999.95 {
        format!("{n:.0}")
    } else {
        format!("{n:.1}")
    }
}

/// Reserve the same space whatever the current percentage.
fn max_percent_width(p: &Painter, pal: &Palette) -> f32 {
    if pal.id == Skin::Winamp {
        return super::analyzer::digits_width("100.0", 36.);
    }
    let width = |text: &str, size| {
        p.layout_no_wrap(text.into(), pal.display(size), Color32::PLACEHOLDER)
            .size()
            .x
    };
    width("100.0", 36.) + 3. + width("%", 36. * 0.65)
}

fn percentage(p: &Painter, x: f32, y: f32, value: Option<f32>, color: Color32, size: f32) {
    let pal = palette(p.ctx());
    let Some(n) = value else {
        right(p, x, y, fmt::DASH, sans(size * 0.65), pal.muted);
        return;
    };
    let value = amount(n);
    if pal.id == Skin::Winamp && n.is_finite() && n.is_sign_positive() {
        super::analyzer::digits(p, pos2(x, y), &value, size, color);
        return;
    }
    let unit = right(p, x, y + size * 0.095, "%", pal.display(size * 0.65), color);
    right(p, unit.left() - 3., y, value, pal.display(size), color);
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
        let color = core_color(&pal, level);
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
    if load >= 90.0 {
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
        let color = core_color(&pal, level);
        let off = if active { pal.readout_edge } else { pal.line };
        let bottom = y + height;
        if pal.id.light() && right - left >= 6. && height >= 5. {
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
