use super::chart::draw_graph;
use super::dashboard::core_grid;
use super::format as fmt;
use super::table::{cell_text, column_color};
use super::*;
use crate::{
    history::{Metric, percent},
    process::Column,
    telemetry::Rail,
};

const NOTICES: &str = concat!(
    include_str!("../../LICENSE"),
    "\n",
    include_str!("../../THIRD-PARTY.txt")
);

fn licenses(ui: &mut Ui, r: Rect) {
    // Thousands of lines, so lay out only the subset that is on screen.
    static LINES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let lines = LINES.get_or_init(|| NOTICES.lines().collect());
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("license-text")
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(r);
    child.spacing_mut().item_spacing.y = 0.;
    let font = mono(12.5);
    let height = child.fonts_mut(|fonts| fonts.row_height(&font));
    ScrollArea::both().auto_shrink([false, false]).show_rows(
        &mut child,
        height,
        lines.len(),
        |ui, range| {
            for &line in &lines[range] {
                ui.add(
                    Label::new(
                        RichText::new(if line.is_empty() { " " } else { line })
                            .font(font.clone())
                            .color(INK),
                    )
                    .extend()
                    .selectable(true),
                );
            }
        },
    );
}

impl App {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let dims = ctx.content_rect().size() - vec2(42.0, 42.0);
        if dialog == Dialog::Guide {
            let modal = Modal::new(Id::unique("byte-popup"))
                .frame(Frame::NONE)
                .backdrop_color(Color32::from_rgba_unmultiplied(3, 7, 15, 180))
                .show(ctx, |ui| {
                    let (r, _) =
                        ui.allocate_exact_size(vec2(340.0, dims.y.min(835.)), Sense::hover());
                    if self.draw_byte(ui, r) {
                        ui.close();
                    }
                });
            if modal.should_close() {
                self.dialog = None;
            }
            return;
        }
        let (size, name, icon, color) = match &dialog {
            Dialog::Guide => unreachable!(),
            Dialog::Instrument(kind) => {
                let (name, g, c) = kind.style();
                (vec2(876.0, 646.0).min(dims), name, g, c)
            }
            Dialog::Settings => (
                vec2(722.0, 583.0).min(dims),
                "SETTINGS",
                Glyph::Settings,
                MINT,
            ),
            Dialog::Mac(idx) => (
                vec2(900., if *idx == 0 { 645. } else { 765. }).min(dims),
                "MACHINE",
                Glyph::Computer,
                VIOLET,
            ),
            Dialog::Swarm => (vec2(700., 530.).min(dims), "SWARM", Glyph::Swarm, VIOLET),
            Dialog::Tree => (
                vec2(1220., 748.).min(dims),
                if self.tree.as_ref().is_some_and(|t| t.is_usage()) {
                    "USAGE"
                } else if self.tree.as_ref().is_some_and(|t| t.is_tasks()) {
                    "TASKS"
                } else {
                    "PROCESS TREES"
                },
                if self.tree.as_ref().is_some_and(|t| t.is_tasks()) {
                    Glyph::Group
                } else {
                    Glyph::Tree
                },
                MINT,
            ),
            Dialog::Fleets => (vec2(1220., 748.).min(dims), "FLEETS", Glyph::Swarm, VIOLET),
            Dialog::Agents => (
                vec2(1040., 636.).min(dims),
                "AGENT BOARD",
                Glyph::Group,
                CYAN,
            ),
            Dialog::Report => (
                vec2(1136., 724.).min(dims),
                if self.report.is_tasks() && self.table.pane != super::Pane::Swarm {
                    "TASK REPORT"
                } else {
                    "SWARM REPORT"
                },
                Glyph::Time,
                MINT,
            ),
            Dialog::Recording => (vec2(688., 538.).min(dims), "HISTORY", Glyph::Time, MINT),
            Dialog::Viewer => (
                vec2(676., 478.).min(dims),
                "WEB VIEWER",
                Glyph::Network,
                CYAN,
            ),
            Dialog::Licenses => (vec2(830., 620.).min(dims), "LICENSES", Glyph::List, MINT),
            Dialog::Process(id) => (
                if matches!(id, Identity::Group(_)) {
                    vec2(900., 650.)
                } else {
                    vec2(710., 478.)
                }
                .min(dims),
                if matches!(id, Identity::Group(_)) {
                    "GROUP DETAILS"
                } else {
                    "PROCESS DETAILS"
                },
                Glyph::Task,
                MINT,
            ),
        };
        let modal = Modal::new(Id::unique(("detail", &dialog)))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_rgba_unmultiplied(3, 7, 15, 198))
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                panel(&p, r, blend(EDGE, color, 0.43), PANEL);
                let inner = r.shrink(22.0);
                let y = r.top() + 32.0;
                icon.paint(&p, pos2(inner.left() + 12.0, y), 24.0, color);
                let title = left(&p, inner.left() + 35.0, y, name, pixel(28.0), BRIGHT);
                if button(
                    ui,
                    rect(inner.right() - 29.0, y - 14.0, 29.0, 29.0),
                    "back",
                    Glyph::Close,
                    false,
                    "Close  [Esc]",
                ) {
                    ui.close();
                }
                let mut content = inner.with_min_y(r.top() + 61.0);
                hline(&p, inner.left(), r.top() + 56.0, inner.width(), EDGE);
                match &dialog {
                    Dialog::Guide => unreachable!(),
                    Dialog::Licenses => {
                        if action(
                            ui,
                            rect(inner.right() - 207., y - 14., 158., 29.),
                            "Copy notices",
                            Glyph::Check,
                        ) {
                            ctx.copy_text(NOTICES.to_owned());
                        }
                        licenses(ui, content.with_min_y(content.top() + 5.));
                    }
                    Dialog::Mac(idx) => {
                        if let Some(source) = self.swarm.tree_id(*idx)
                            && action(
                                ui,
                                rect(inner.right() - RANGE_WIDTH - 201., y - 14., 140., 28.),
                                "Process tree",
                                Glyph::Tree,
                            )
                        {
                            self.tree = Some(tree::Panel::focused(source, None));
                            self.dialog = Some(Dialog::Tree);
                        }
                        self.history_picker(
                            ui,
                            rect(inner.right() - RANGE_WIDTH - 50., y - 14., RANGE_WIDTH, 28.),
                            "swarm-history",
                        );
                        let local = self.status(ctx);
                        if matches!(
                            self.swarm.details(
                                ui,
                                content,
                                *idx,
                                &self.history,
                                self.window,
                                local
                            ),
                            swarm::Action::Manage
                        ) {
                            self.dialog = Some(Dialog::Swarm);
                        }
                    }
                    Dialog::Swarm => {
                        if self.swarm.editor(ui, content, self.schedule.paused) {
                            self.table.pane = Pane::Swarm;
                            ui.close();
                        }
                    }
                    Dialog::Tree => self.show_tree(ui, content, title.right(), y),
                    Dialog::Fleets => {
                        if self
                            .fleets
                            .get_or_insert_default()
                            .show(ui, content, y, self.private)
                        {
                            self.set_dashboard(true);
                            ui.close();
                        }
                    }
                    Dialog::Agents => {
                        self.agents.get_or_insert_with(Default::default).show(
                            ui,
                            content,
                            y,
                            self.private,
                            self.logo.id(),
                        );
                    }
                    Dialog::Report => {
                        if matches!(
                            self.recorder.clear_status(),
                            Some(crate::archive::ClearStatus::Clearing)
                        ) {
                            center(
                                &p,
                                content.center().x,
                                content.center().y,
                                "Clearing saved history…",
                                sans(15.),
                                MINT,
                            );
                            ctx.request_repaint_after(Duration::from_millis(150));
                        } else {
                            self.show_report(ui, content, y);
                        }
                    }
                    Dialog::Recording => self.recording(ui, content),
                    Dialog::Viewer => self.viewer.settings(ui, content),
                    Dialog::Settings => {
                        if action(
                            ui,
                            rect(title.right() + 18., y - 14., 104., 29.),
                            "Swarm",
                            Glyph::Swarm,
                        ) {
                            self.swarm.edit(None);
                            self.dialog = Some(Dialog::Swarm);
                        }
                        if action(
                            ui,
                            rect(title.right() + 130., y - 14., 106., 29.),
                            "History",
                            Glyph::Time,
                        ) {
                            self.confirm_clear = false;
                            self.recorder.dismiss_clear_status();
                            self.dialog = Some(Dialog::Recording);
                        }
                        if action(
                            ui,
                            rect(title.right() + 244., y - 14., 105., 29.),
                            "Viewer",
                            Glyph::Network,
                        ) {
                            self.dialog = Some(Dialog::Viewer);
                        }
                        if action(
                            ui,
                            rect(title.right() + 357., y - 14., 112., 29.),
                            "Licenses",
                            Glyph::List,
                        ) {
                            self.dialog = Some(Dialog::Licenses);
                        }
                        self.settings(ui, content);
                    }
                    Dialog::Process(key) => {
                        if let Identity::Process(pid, start) = key
                            && action(
                                ui,
                                rect(inner.right() - 181., y - 14., 135., 29.),
                                "Show tree",
                                Glyph::Tree,
                            )
                        {
                            self.tree = Some(tree::Panel::focused(
                                tree::Source::Local,
                                Some((*pid, *start)),
                            ));
                            self.dialog = Some(Dialog::Tree);
                        }
                        self.process_detail(ui, content, key)
                    }
                    Dialog::Instrument(kind) => {
                        let kind = *kind;
                        let x = inner.right() - RANGE_WIDTH - 50.0;
                        self.history_picker(
                            ui,
                            rect(x, y - 13., RANGE_WIDTH, 26.),
                            "detail-window",
                        );
                        let h = &self.sample.host;
                        let n = self.sample.gpu.adapters.len();
                        let subtitle = match kind {
                            Instrument::Cpu => h.cpu_name.clone(),
                            Instrument::Gpu => self
                                .sample
                                .adapter(self.selected_adapter)
                                .map_or_else(|| "No GPU detected".into(), |g| g.name.clone()),
                            Instrument::Memory => format!("{} physical", fmt::gb(h.memory.total)),
                            Instrument::Power => {
                                if self.sample.power.total_watts.is_none() {
                                    "System meter unavailable".into()
                                } else {
                                    self.dashboard().subtitle(kind)
                                }
                            }
                            Instrument::Network => format!(
                                "{} received   /   {} sent",
                                fmt::sized(h.network.received),
                                fmt::sized(h.network.sent)
                            ),
                            Instrument::Disk if h.disk.total == 0 => "Capacity unavailable".into(),
                            Instrument::Disk => format!(
                                "{} free of {}",
                                fmt::sized(h.disk.total.saturating_sub(h.disk.used)),
                                fmt::sized(h.disk.total)
                            ),
                        };
                        let switch = kind == Instrument::Gpu && n > 1;
                        let end = if switch { x - 92.0 } else { x - 14.0 };
                        fit(
                            &p,
                            rect(
                                title.right() + 16.0,
                                y - 13.0,
                                end - title.right() - 16.0,
                                26.0,
                            ),
                            &subtitle,
                            sans(14.0),
                            INK,
                            false,
                        );
                        if switch {
                            let current = self
                                .sample
                                .gpu
                                .adapters
                                .iter()
                                .position(|g| {
                                    Some((g.luid, g.physical_index)) == self.selected_adapter
                                })
                                .unwrap_or(0);
                            right(
                                &p,
                                x - 45.0,
                                y,
                                format!("{}/{n}", current + 1),
                                mono(12.5),
                                VIOLET,
                            );
                            if button(
                                ui,
                                rect(x - 38.0, y - 13.0, 27.0, 27.0),
                                "adapter",
                                Glyph::ArrowRight,
                                false,
                                "Select next GPU",
                            ) {
                                let next = &self.sample.gpu.adapters[(current + 1) % n];
                                self.selected_adapter = Some((next.luid, next.physical_index));
                            }
                        }
                        content.set_top(content.top() + 11.0);
                        self.dashboard().detail(ui, content, kind);
                    }
                }
            });
        if modal.should_close() {
            self.dialog = matches!(
                dialog,
                Dialog::Licenses | Dialog::Recording | Dialog::Viewer
            )
            .then_some(Dialog::Settings);
        }
    }

    fn recording(&mut self, ui: &Ui, r: Rect) {
        use crate::archive::Mode;
        let p = ui.painter();
        let x = r.left();
        let y = r.top() + 22.;
        let previous = (self.recorder.mode, self.swarm.background);
        let mut picked = false;
        left(p, x, y, "Record on this Mac", sans(16.), BRIGHT);
        for (start, width, label, mode) in [
            (245., 63., "Off", Mode::Off),
            (315., 113., "Load only", Mode::Load),
            (435., 185., "Load + processes", Mode::Processes),
        ] {
            if choice(
                ui,
                rect(x + start, y - 15., width, 30.),
                "recording-mode",
                label,
                self.recorder.mode == mode,
            ) {
                picked = true;
                self.recorder.set(mode);
                self.confirm_clear = false;
            }
        }
        let detail = match self.recorder.mode {
            Mode::Off => {
                "Recording is off. Saved sessions remain available until you clear history."
            }
            Mode::Load => "Keep resource measurements without adding process names to history.",
            Mode::Processes => {
                "Sample the five busiest processes per host about every five seconds."
            }
        };
        left(p, x, y + 38., detail, sans(14.), INK);
        left(p, x, y + 73., "Monitor saved hosts", sans(15.), BRIGHT);
        for (start, width, label, always) in [
            (245., 166., "Only in Swarm", false),
            (418., 202., "While MacRes is open", true),
        ] {
            if choice(
                ui,
                rect(x + start, y + 58., width, 30.),
                "monitor-hosts",
                label,
                self.swarm.background == always,
            ) {
                picked = true;
                self.swarm.background = always;
            }
        }
        if picked {
            let mode = self.recorder.mode;
            self.monitoring_save
                .apply(previous, (mode, self.swarm.background), |baseline| {
                    self.swarm.save_monitoring(baseline, mode)
                });
        }
        left(
            p,
            x,
            y + 105.,
            if self.swarm.background {
                "SSH starts when MacRes opens and stays active in all views. Pause stops all sampling."
            } else {
                "SSH starts in Swarm and stops when you leave. Pause stops all sampling."
            },
            sans(12.5),
            MUTED,
        );
        hline(p, x, y + 125., r.width(), LINE);
        let y = y + 39.;
        left(p, x, y + 115., "LOCAL SQLITE HISTORY", pixel(21.), BRIGHT);
        for (i, (name, value)) in [
            (
                "CPU, RAM, disk and network",
                "Minute totals for 30 days, then hourly",
            ),
            ("Busiest processes", "Top five names per minute for 7 days"),
            ("Storage", "~/Library/Application Support/MacRes/History"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = y + 146. + i as f32 * 27.;
            left(p, x, y, name, sans(13.5), MUTED);
            right(
                p,
                r.right(),
                y,
                value,
                if i == 2 { mono(12.) } else { sans(13.5) },
                INK,
            );
        }
        left(
            p,
            x,
            y + 228.,
            "Apps running as your user can read the database. Command lines and SSH keys are excluded.",
            sans(12.5),
            MUTED,
        );
        hline(p, x, y + 251., r.width(), LINE);
        left(p, x, y + 278., "AGENT CLI", pixel(21.), BRIGHT);
        let cmd = "macres swarm load --since 15m --json";
        let bar = rect(x, y + 300., r.width() - 118., 34.);
        field(p, bar, EDGE, INSET);
        left(p, x + 10., bar.center().y, cmd, mono(13.), MINT);
        if action(
            ui,
            rect(r.right() - 108., y + 300., 108., 34.),
            "Copy",
            Glyph::Check,
        ) {
            ui.ctx().copy_text(cmd.into());
        }
        if let Some(message) = self.monitoring_save.error() {
            left(p, x, y + 356., message, sans(13.), CORAL);
        } else if let Some(status) = self.recorder.clear_status() {
            use crate::archive::ClearStatus;
            let (message, color) = match status {
                ClearStatus::Clearing => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150));
                    ("Clearing saved history…", MINT)
                }
                ClearStatus::Cleared => ("Saved history cleared.", MINT),
                ClearStatus::Failed => (
                    "Could not confirm deletion. Check the history folder or other open windows.",
                    CORAL,
                ),
            };
            left(p, x, y + 356., message, sans(13.), color);
        } else if let Some(problem) = self.recorder.problem() {
            left(p, x, y + 356., problem, sans(13.), CORAL);
        } else {
            left(
                p,
                x,
                y + 356.,
                "Reads saved measurements without opening SSH connections.",
                sans(13.),
                MUTED,
            );
        }
        let bottom = r.bottom() - 19.;
        if self.confirm_clear {
            left(
                p,
                x,
                bottom,
                "Delete all saved sessions for every host?",
                sans(13.5),
                CORAL,
            );
            if action(
                ui,
                rect(r.right() - 246., bottom - 15., 102., 30.),
                "Cancel",
                Glyph::Close,
            ) {
                self.confirm_clear = false;
            }
            if action(
                ui,
                rect(r.right() - 134., bottom - 15., 134., 30.),
                "Delete all",
                Glyph::Check,
            ) {
                self.report.dismiss();
                self.byte.forget_archive();
                self.recorder.clear();
                self.confirm_clear = false;
            }
        } else if action(
            ui,
            rect(r.right() - 161., bottom - 15., 161., 30.),
            "Clear history",
            Glyph::Close,
        ) {
            self.confirm_clear = true;
        }
    }

    fn settings(&mut self, ui: &Ui, r: Rect) {
        let x = r.left();
        let painter = ui.painter().clone();
        let p = &painter;
        let y = r.top() + 28.0;
        let row = |name: &str, line: f32| {
            left(p, x, line, name, sans(15.0), INK);
        };
        row("Refresh all hosts", y);
        row("History window", y + 45.0);
        for (i, ms) in CADENCES.into_iter().enumerate() {
            let item = rect(r.right() - 288.0 + i as f32 * 73.0, y - 15.0, 68.0, 30.0);
            if choice(
                ui,
                item,
                "interval",
                &fmt::refresh(ms),
                self.schedule.millis == ms,
            ) {
                self.schedule.millis = ms;
                self.monitor.change(self.schedule);
            }
        }
        self.history_picker(ui, rect(r.right() - 288., y + 30., 291., 30.), "view-span");
        hline(p, x, y + 71.0, r.width(), LINE);
        if toggle(
            ui,
            r,
            y + 99.0,
            "Always on top",
            "Keep the monitor above other windows.",
            self.topmost,
        ) {
            self.pin(ui.ctx());
        }
        if toggle(
            ui,
            r,
            y + 158.0,
            "Apple silicon sensors",
            "Use macmon for CPU and GPU clocks, power, temperatures and fan speeds.",
            self.schedule.gpu_sensors,
        ) {
            self.schedule.gpu_sensors = !self.schedule.gpu_sensors;
            self.monitor.change(self.schedule);
        }
        for (line, name, setting, enabled) in [
            (
                y + 207.,
                "Smooth updates",
                &mut self.motion_override,
                &mut self.motion,
            ),
            (
                y + 247.,
                "Byte reactions",
                &mut self.reactions_override,
                &mut self.byte_reactions,
            ),
        ] {
            row(name, line);
            for (i, (label, value)) in [("System", None), ("On", Some(true)), ("Off", Some(false))]
                .into_iter()
                .enumerate()
            {
                let item = rect(r.right() - 215. + i as f32 * 73., line - 15., 68., 30.);
                if choice(ui, item, name, label, *setting == value) {
                    *setting = value;
                    *enabled = value.unwrap_or_else(super::preferences::system_motion);
                }
            }
        }
        left(
            p,
            x,
            y + 275.,
            "System follows Reduce Motion in macOS.",
            sans(12.7),
            MUTED,
        );
        hline(p, x, y + 292., r.width(), LINE);
        let y = y + 94.;
        let connected = self.sample.power.sensors;
        let status = if connected {
            "macmon  •  Metal"
        } else if self.schedule.gpu_sensors {
            "System counters  •  Metal"
        } else {
            "Counters only  •  Metal"
        };
        left(p, x, y + 218.0, "Monitoring", sans(15.0), BRIGHT);
        right(
            p,
            r.right(),
            y + 218.0,
            status,
            mono(13.0),
            if connected { MINT } else { MUTED },
        );
        hline(p, x, y + 240., r.width(), LINE);
        left(p, x, y + 262., "SHORTCUTS", pixel(21.), BRIGHT);
        right(
            p,
            r.right(),
            y + 262.,
            format!("MacRes   v{}", env!("CARGO_PKG_VERSION")),
            mono(12.5),
            MUTED,
        );
        for (i, (key, action)) in [
            ("Space", "Pause or resume"),
            ("1–6", "Open a panel"),
            ("B", "Show or hide Byte"),
            ("Cmd F", "Filter list"),
            ("G", "Group by app"),
            ("F", "Full list"),
            ("S / R", "Sort / reverse"),
            ("C / M", "Containers / Swarm"),
            ("Enter", "Details"),
            ("P", "Always on top"),
            ("Ctrl Cmd F", "Full screen"),
            ("W", "Power column"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = x + (i % 3) as f32 * (r.width() / 3.0);
            let y = y + 287.0 + (i / 3) as f32 * 26.0;
            left(p, x, y, key, mono(12.0), MINT);
            let indent = if key.len() > 8 { 82.0 } else { 57.0 };
            left(p, x + indent, y, action, sans(12.8), INK);
        }
    }

    fn process_detail(&mut self, ui: &Ui, r: Rect, key: &Identity) {
        let painter = ui.painter().clone();
        let p = &painter;
        let grouped = matches!(key, Identity::Group(_));
        let Some(row) = self.table.find(key) else {
            center(
                p,
                r.center().x,
                r.center().y,
                if grouped {
                    "No processes remain in this group."
                } else {
                    "This process has ended."
                },
                sans(16.0),
                MUTED,
            );
            return;
        };
        let x = r.left();
        let y = r.top() + 27.0;
        let id = if row.count > 1 {
            format!("{} processes", row.count)
        } else {
            format!("PID {}", row.pid)
        };
        let id_rect = right(p, r.right(), y, id, mono(14.0), MUTED);
        if let Some(texture) = self.icons.get(row.pid, row.started, &row.name) {
            p.image(
                texture,
                rect(x, y - 14.0, 28.0, 28.0),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            Glyph::App.paint(p, pos2(x + 14.0, y), 24.0, BLUE);
        }
        fit(
            p,
            rect(x + 39.0, y - 17.0, id_rect.left() - x - 50.0, 34.0),
            &row.name,
            sans(20.0),
            BRIGHT,
            false,
        );
        let summary = if grouped {
            let mut names: Vec<_> = row
                .members
                .iter()
                .map(|&i| self.table.rows[i].name.as_str())
                .collect();
            names.sort_unstable();
            names.dedup();
            let more = names.len().saturating_sub(4);
            names.truncate(4);
            let suffix = if more == 0 {
                String::new()
            } else {
                format!(" +{more} more")
            };
            format!(
                "{} threads     •     {}{suffix}",
                cell_text(row, Column::Threads),
                names.join(", ")
            )
        } else {
            let created = (row.started != 0)
                .then(|| std::time::UNIX_EPOCH.checked_add(Duration::from_micros(row.started)))
                .flatten();
            let age = created
                .and_then(|when| self.sampled_at.duration_since(when).ok())
                .map(|age| fmt::duration(age.as_secs()))
                .unwrap_or_else(|| fmt::DASH.into());
            let parent = self
                .table
                .rows
                .iter()
                .find(|other| other.pid == row.parent_pid && other.started <= row.started)
                .map(|other| format!("{} ({})", other.name, other.pid))
                .unwrap_or_else(|| row.parent_pid.to_string());
            format!(
                "{} threads     •     Running {}     •     Parent  {parent}",
                cell_text(row, Column::Threads),
                age
            )
        };
        fit(
            p,
            rect(x, y + 20.0, r.width(), 23.0),
            &summary,
            sans(13.5),
            MUTED,
            false,
        );
        let y = if grouped {
            let detail = self
                .table
                .group_charts(ui, r.with_min_y(r.top() + 73.), key, row);
            detail.top() - 57.
        } else {
            y
        };
        for (i, col) in [
            Column::Cpu,
            Column::Ram,
            Column::Gpu,
            Column::CpuTime,
            Column::Power,
            Column::Net,
            Column::Read,
            Column::Write,
        ]
        .into_iter()
        .enumerate()
        {
            let cell = rect(
                x + (i % 4) as f32 * ((r.width() + 8.0) / 4.0),
                y + 57.0 + (i / 4) as f32 * 78.0,
                (r.width() + 8.0) / 4.0 - 8.0,
                70.0,
            );
            field(p, cell, LINE, INSET);
            let label = match col {
                Column::Net => "Network I/O",
                Column::Read => "Disk read",
                Column::Write => "Disk write",
                Column::Power => "Est. power",
                _ => col.label(),
            };
            left(
                p,
                cell.left() + 11.0,
                cell.top() + 18.0,
                label,
                sans(13.0),
                MUTED,
            );
            left(
                p,
                cell.left() + 11.0,
                cell.top() + 45.0,
                cell_text(row, col),
                mono(16.0),
                column_color(col),
            );
            ui.interact(cell, ui.scope_id().with(("info", col)), Sense::hover())
                .on_hover_text(col.hint());
        }
        let extras = if row.disk_specific {
            "Memory shows physical footprint."
        } else {
            "Some counters may be restricted by macOS."
        };
        let rails = format!(
            "CPU ~ {}    GPU ~ {}",
            cell_text(row, Column::CpuPower),
            cell_text(row, Column::GpuPower)
        );
        let rail_rect = right(p, r.right(), y + 230.0, rails, mono(12.5), GOLD);
        fit(
            p,
            rect(x, y + 218.0, rail_rect.left() - x - 12., 24.),
            extras,
            sans(13.5),
            INK,
            false,
        );
        left(
            p,
            x,
            y + 255.0,
            if grouped {
                "CPU shows the share of this Mac. The graph shows the equivalent number of cores."
            } else {
                "Power estimates use CPU and GPU activity. The process has no individual wattmeter."
            },
            sans(13.0),
            MUTED,
        );
        let network = if row.network.is_none() {
            "Waiting for per-process traffic from macOS nettop."
        } else {
            "Network combines incoming and outgoing traffic on external links."
        };
        if y + 287. < r.bottom() - 50. {
            left(p, x, y + 277.0, network, sans(13.0), MUTED);
        }
        if y + 314. < r.bottom() - 50.
            && row.count == 1
            && let Some(note) = self.byte.process_note(row.pid, row.started)
        {
            Glyph::Talk.paint(p, pos2(x + 8., y + 303.), 16., VIOLET);
            left(p, x + 23., y + 303., "Byte", sans(13.), VIOLET);
            left(p, x + 62., y + 303., note, mono(12.5), INK);
        }
        hline(p, x, r.bottom() - 50.0, r.width(), LINE);
        let b = rect(r.right() - 154.0, r.bottom() - 35.0, 154.0, 34.0);
        let search = if grouped {
            action(ui, b, "Show processes", Glyph::List)
        } else {
            action(ui, b, "Filter by name", Glyph::Search)
        };
        if row.count == 1
            && action(
                ui,
                b.translate(vec2(-141.0, 0.0)).with_max_x(b.left() - 9.0),
                "Copy PID",
                Glyph::Check,
            )
        {
            ui.ctx().copy_text(row.pid.to_string());
        }
        if search {
            let name = if grouped {
                crate::process::Query::for_app(&row.name)
            } else {
                row.name.clone()
            };
            self.table.grouped = false;
            self.table.search(name);
            ui.close();
        }
    }
}

pub(super) fn action(ui: &Ui, r: Rect, name: &str, glyph: Glyph) -> bool {
    let response = click(ui, r, name);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    let p = &painter;
    field(
        p,
        r,
        if hot { MINT } else { EDGE },
        if hot { rgb(0x173539) } else { RAISED },
    );
    glyph.paint(p, pos2(r.left() + 20.0, r.center().y), 15.0, MINT);
    left(p, r.left() + 37.0, r.center().y, name, sans(14.0), BRIGHT);
    response.clicked()
}

fn toggle(ui: &Ui, r: Rect, y: f32, name: &str, hint: &str, on: bool) -> bool {
    let response = click(ui, rect(r.left(), y - 23.0, r.width(), 51.0), name);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    let p = &painter;
    left(
        p,
        r.left(),
        y - 7.0,
        name,
        sans(15.0),
        if hot { BRIGHT } else { INK },
    );
    left(p, r.left(), y + 13.0, hint, sans(12.7), MUTED);
    switch(p, r.right(), y, on);
    response.clicked()
}

pub(super) fn switch(p: &Painter, edge: f32, y: f32, on: bool) {
    let field_r = rect(edge - 48.0, y - 10.0, 48.0, 23.0);
    field(
        p,
        field_r,
        if on { MINT } else { DIM },
        if on { rgb(0x153735) } else { INSET },
    );
    let knob = rect(
        if on {
            field_r.right() - 20.0
        } else {
            field_r.left() + 4.0
        },
        field_r.top() + 4.0,
        16.0,
        15.0,
    );
    fill(p, knob, if on { MINT } else { MUTED });
    if on {
        Glyph::Check.paint(p, knob.center(), 11.0, INSET);
    }
}

impl Dashboard<'_> {
    fn detail(&self, ui: &mut Ui, r: Rect, kind: Instrument) {
        let selected = self
            .data
            .adapter(self.selected)
            .map(|g| (g.luid, g.physical_index))
            .unwrap_or_default();
        let rail = self.data.power_reading().0;
        let mut temperature_source = None;
        let lines = match kind {
            Instrument::Cpu => {
                let mut lines = vec![self.trace("CPU load", Metric::Cpu, MINT)];
                temperature_source = self.history.recent_temperature_source();
                if temperature_source.is_some() {
                    lines.push(self.trace("CPU temperature", Metric::CpuTemp, GOLD));
                }
                lines
            }
            Instrument::Gpu => vec![
                self.trace("GPU load", Metric::Gpu(selected), VIOLET),
                self.trace("GPU memory", Metric::Vram(selected), BLUE),
            ],
            Instrument::Memory => vec![
                self.trace("Physical", Metric::Memory, BLUE),
                self.trace("Pressure", Metric::Pressure, VIOLET),
            ],
            Instrument::Power => {
                let mut traces = Vec::new();
                if matches!(rail, Rail::Components | Rail::System) {
                    traces.push(self.trace(rail.label(), Metric::Power(rail), GOLD));
                }
                traces.extend([
                    self.trace("CPU", Metric::CpuPower, MINT),
                    self.trace("GPU", Metric::GpuPower, VIOLET),
                ]);
                traces
            }
            Instrument::Network => vec![
                self.trace("Download", Metric::Download, CYAN),
                self.trace("Upload", Metric::Upload, PINK),
            ],
            Instrument::Disk => vec![
                self.trace("Read", Metric::Read, CORAL),
                self.trace("Write", Metric::Write, GOLD),
            ],
        };
        let mirrored = matches!(kind, Instrument::Network | Instrument::Disk);
        let plot_h = (r.height()
            * if kind == Instrument::Power {
                0.32
            } else {
                0.392
            })
        .round();
        let plot = r.with_max_y(r.top() + plot_h);
        let selected = if temperature_source.is_some() {
            // Percent and degrees have independent scales.
            let split = plot.center().x.round();
            let load = draw_graph(ui, plot.with_max_x(split - 6.), &lines[..1], false, true);
            let temp = draw_graph(ui, plot.with_min_x(split + 6.), &lines[1..], false, true);
            load.map(|v| v.with_sibling(&lines[0], &lines[1]))
                .or_else(|| temp.map(|v| v.with_sibling(&lines[1], &lines[0])))
        } else {
            draw_graph(ui, plot, &lines, mirrored, true)
        };
        let mut y = r.top() + plot_h + 22.0;
        let painter = ui.painter().clone();
        let p = &painter;
        let x = r.left();
        // Reserve the same space with and without a selection. The cursor
        // readings sit next to Current so neither the plot nor controls move.
        let pitch = r.width() * 0.157;
        let col = |i: usize| r.right() - 10.0 - (3 - i) as f32 * pitch;
        let hover_x = col(0) - pitch;
        let header_y = y;
        left(p, x, y, "Sensor", sans(13.0), MUTED);
        for (i, name) in ["Current", "Minimum", "Average", "Peak"]
            .into_iter()
            .enumerate()
        {
            right(p, col(i), y, name, sans(13.0), MUTED);
        }
        y += 15.0;
        for (i, t) in lines.iter().enumerate() {
            if i % 2 == 0 {
                fill(p, rect(x, y, r.width(), 32.0), RAISED);
            }
            fill(p, rect(x + 8.0, y + 12.0, 7.0, 7.0), t.color);
            left(p, x + 24.0, y + 16.0, t.name, sans(14.0), BRIGHT);
            let s = t.stats();
            let last = t.data.points.last().and_then(|v| v.1);
            for (j, v) in [last, Some(s.min), Some(s.avg), Some(s.max)]
                .into_iter()
                .enumerate()
            {
                right(
                    p,
                    col(j),
                    y + 16.0,
                    fmt::metric(t.metric, v.filter(|_| s.count > 0)),
                    mono(13.5),
                    if j == 0 { t.color } else { INK },
                );
            }
            y += 32.0;
        }
        if let Some(sample) = selected {
            let slot = rect(
                hover_x - pitch + 5.,
                header_y - 13.,
                pitch + 3.,
                y - header_y + 14.,
            );
            field(p, slot, READOUT_EDGE, rgb(0x17283e));
            Glyph::Time.paint(p, pos2(slot.left() + 14., header_y), 13., MUTED);
            right(p, hover_x, header_y, sample.label(), mono(12.), BRIGHT);
            for (i, t) in lines.iter().enumerate() {
                let value = sample.value(t);
                let line_y = header_y + 31. + i as f32 * 32.;
                fit(
                    p,
                    rect(slot.left() + 6., line_y - 11., pitch - 11., 22.),
                    &fmt::metric(t.metric, value),
                    mono(13.5),
                    if value.is_some() { t.color } else { MUTED },
                    true,
                );
            }
        }
        y += 11.0;
        hline(p, x, y, r.width(), EDGE);
        let lower = r.with_min_y(y + 9.0);
        match kind {
            Instrument::Cpu => self.processor_info(ui, lower, temperature_source),
            Instrument::Power => self.power_info(ui, lower),
            Instrument::Gpu => self.gpu_info(ui, lower),
            Instrument::Memory => self.memory_info(ui, lower),
            Instrument::Network | Instrument::Disk => self.io_info(ui, lower, kind),
        }
    }

    fn processor_info(&self, ui: &mut Ui, r: Rect, temperature_source: Option<&str>) {
        let painter = ui.painter().clone();
        let p = &painter;
        let h = &self.data.host;
        let y = r.top() + 14.0;
        let subtitle = if h.topology.is_empty() {
            format!("{} CPU cores", h.physical_cores)
        } else {
            format!("{} CPU cores    /    {}", h.physical_cores, h.topology)
        };
        let clock = right(p, r.right(), y, fmt::clock(h.freq_mhz), mono(13.), INK);
        fit(
            p,
            rect(r.left(), y - 11., clock.left() - r.left() - 8., 22.),
            &subtitle,
            sans(14.),
            BRIGHT,
            false,
        );
        let core_r = if let Some(source) = temperature_source {
            fit(
                p,
                rect(r.left(), y + 9., r.width(), 22.),
                &format!("Temperature sensor   ·   {source}"),
                sans(13.),
                GOLD,
                false,
            );
            r.with_min_y(y + 45.)
        } else {
            r.with_min_y(y + 20.)
        };
        if h.cpu_valid {
            let columns = h.core_columns();
            let count = columns.iter().copied().max().unwrap_or(1);
            let height = (count as f32 * 20.0)
                .max(core_r.height())
                .min(count as f32 * 45.0);
            let mut hovered = None;
            scroll(ui, core_r, height, |ui, inner| {
                hovered = core_grid(ui, inner, h, &columns, self.previous_cores, self.tween);
            });
            if let Some(i) = hovered {
                let slot = rect(r.center().x - 110., y - 12., 220., 24.);
                let clock = h
                    .core_clocks
                    .get(i)
                    .filter(|&&v| v > 0)
                    .map_or_else(String::new, |&v| fmt::clock(v));
                field(p, slot, READOUT_EDGE, rgb(0x17283e));
                left(p, slot.left() + 9., y, h.core_label(i), sans(13.), BRIGHT);
                right(p, slot.left() + 140., y, clock, mono(12.), INK);
                right(
                    p,
                    slot.right() - 9.,
                    y,
                    fmt::percent(Some(h.cores[i])),
                    mono(13.),
                    MINT,
                );
            }
        } else {
            center(
                p,
                core_r.center().x,
                core_r.center().y,
                "Waiting for CPU counters",
                sans(14.0),
                MUTED,
            );
        }
    }

    fn power_info(&self, ui: &mut Ui, r: Rect) {
        let power = &self.data.power;
        let mut fields = vec![
            (
                "System meter",
                power.total_source.unwrap_or(fmt::DASH).to_owned(),
            ),
            ("Neural Engine", fmt::watts(power.ane)),
            ("DRAM", fmt::watts(power.dram)),
            ("Display", fmt::watts(power.display)),
        ];
        if let Some(charge) = power.battery {
            fields.push(("Battery", format!("{charge}%  ·  {}", power.battery_state)));
            if let Some(cycles) = power.cycles {
                fields.push(("Cycles", cycles.to_string()))
            }
        }
        if !power.fans.is_empty() {
            fields.push((
                "Fans",
                format!(
                    "{} rpm",
                    power
                        .fans
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(" / ")
                ),
            ));
        }
        pairs(ui, r.with_max_y(r.bottom() - 32.), &fields);
        let note = match self.data.power_reading().0 {
            Rail::System => {
                "System power includes the components above. CPU and GPU are shown separately."
            }
            Rail::Components => "CPU + GPU excludes memory, the display and other components.",
            _ => {
                "Available readings depend on the chip and macOS version. Check Apple silicon sensors in Settings."
            }
        };
        fit(
            ui.painter(),
            rect(r.left(), r.bottom() - 29., r.width(), 24.),
            note,
            sans(13.0),
            MUTED,
            false,
        );
    }
    fn gpu_info(&self, ui: &Ui, r: Rect) {
        let Some(g) = self.data.adapter(self.selected) else {
            return;
        };
        let bytes = |v: Option<u64>| v.map_or_else(|| fmt::DASH.into(), fmt::sized);
        let fields = [
            ("In use", bytes(g.vram_used)),
            ("Allocated", bytes(g.allocated)),
            ("Renderer", fmt::percent(g.renderer)),
            ("Tiler", fmt::percent(g.tiler)),
            ("Device load", fmt::percent(g.device_pct)),
            ("Active state", fmt::percent(g.residency_pct)),
            ("Clock", fmt::clock(g.clock_mhz.unwrap_or_default())),
            ("Temperature", fmt::temp(g.temp_c)),
            ("GPU power", fmt::watts(g.power_w)),
            ("Unified RAM", fmt::gb(g.vram_total)),
        ];
        pairs(ui, r.with_max_y(r.bottom() - 34.), &fields);
        left(
            ui.painter(),
            r.left(),
            r.bottom() - 13.,
            "GPU load uses the device counter when available. Active state includes time awake between jobs.",
            sans(13.),
            MUTED,
        );
    }
    fn memory_info(&self, ui: &Ui, r: Rect) {
        let m = &self.data.host.memory;
        let bytes = |v: Option<u64>| v.map_or_else(|| fmt::DASH.into(), fmt::sized);
        let fields = [
            ("Unified RAM", fmt::gb(m.total)),
            ("In use", fmt::gb(m.used)),
            ("Available", fmt::gb(m.total.saturating_sub(m.used))),
            (
                "Pressure",
                match m.pressure {
                    Some(0) => "Normal",
                    Some(1) => "Warning",
                    Some(2) => "Critical",
                    _ => fmt::DASH,
                }
                .into(),
            ),
            ("Wired", bytes(m.wired)),
            ("Compressed", bytes(m.compressed)),
            ("Swap used", fmt::sized(m.swap_used)),
            ("Swap total", fmt::sized(m.swap_total)),
        ];
        pairs(ui, r, &fields);
    }
    fn io_info(&self, ui: &mut Ui, r: Rect, kind: Instrument) {
        let h = &self.data.host;
        let disk = kind == Instrument::Disk;
        let headers = if disk {
            ["Drive", "Used", "Free", "Read", "Write"]
        } else {
            ["Interface", "Received", "Sent", "Down", "Up"]
        };
        let count = if disk {
            h.disk.drives.len()
        } else {
            h.network.interfaces.len()
        };
        let x = r.left();
        let right_col = |i: usize| r.right() - 17.0 - (4 - i) as f32 * 134.0;
        let y = r.top() + 14.0;
        left(ui.painter(), x, y, headers[0], sans(13.5), MUTED);
        for (i, name) in headers.into_iter().enumerate().skip(1) {
            right(ui.painter(), right_col(i), y, name, sans(13.5), MUTED);
        }
        let area = r.with_min_y(r.top() + 31.0);
        if count == 0 {
            center(
                ui.painter(),
                area.center().x,
                area.center().y,
                "No active devices",
                sans(14.0),
                MUTED,
            );
            return;
        }
        scroll(ui, area, count as f32 * 58.0, |ui, body| {
            let painter = ui.painter().clone();
            let p = &painter;
            let device_width = right_col(1) - x - 137.0;
            for i in 0..count {
                let y = body.top() + 58.0 * i as f32;
                hline(p, x, y, body.width(), LINE);
                let rate = |v, valid: bool| {
                    if valid {
                        fmt::rate(v)
                    } else {
                        fmt::DASH.into()
                    }
                };
                let (values, colors) = if disk {
                    let d = &h.disk.drives[i];
                    let title = format!("{}    {}", d.name, fmt::sized(d.size));
                    fit(
                        p,
                        rect(x, y + 6., device_width, 22.),
                        &title,
                        mono(13.),
                        BRIGHT,
                        false,
                    );
                    fit(
                        p,
                        rect(x, y + 26., device_width, 19.),
                        &d.model,
                        sans(12.),
                        MUTED,
                        false,
                    );
                    if let Some(pct) = percent(d.used, d.total) {
                        segmented(p, rect(x, y + 47., device_width, 5.), pct, CORAL, 7.);
                    }
                    let capacity = |v| {
                        if d.total > 0 {
                            fmt::sized(v)
                        } else {
                            fmt::DASH.into()
                        }
                    };
                    (
                        [
                            capacity(d.used),
                            capacity(d.total.saturating_sub(d.used)),
                            rate(d.read_bps, d.valid),
                            rate(d.write_bps, d.valid),
                        ],
                        [INK, INK, CORAL, GOLD],
                    )
                } else {
                    let n = &h.network.interfaces[i];
                    fit(
                        p,
                        rect(x, y + 7.0, device_width, 22.0),
                        &n.name,
                        sans(14.0),
                        BRIGHT,
                        false,
                    );
                    fit(
                        p,
                        rect(x, y + 27.0, device_width, 21.0),
                        &n.description,
                        sans(12.5),
                        MUTED,
                        false,
                    );
                    (
                        [
                            fmt::sized(n.received),
                            fmt::sized(n.sent),
                            rate(n.down_bps, n.valid),
                            rate(n.up_bps, n.valid),
                        ],
                        [INK, INK, CYAN, PINK],
                    )
                };
                for (j, text) in values.iter().enumerate() {
                    right(p, right_col(j + 1), y + 28.0, text, mono(13.0), colors[j]);
                }
            }
        });
    }
}

fn pairs(ui: &Ui, r: Rect, fields: &[(&str, String)]) {
    let painter = ui.painter().clone();
    let p = &painter;
    let rows = fields.len().div_ceil(2);
    let h = (r.height() / rows as f32).min(53.0);
    let pitch = (r.width() + 36.0) / 2.0;
    for (i, (name, text)) in fields.iter().enumerate() {
        let x = r.left() + (i % 2) as f32 * pitch;
        let y = r.top() + h * (i / 2) as f32;
        left(p, x, y + h / 2.0, name, sans(14.0), MUTED);
        fit(
            p,
            rect(x + 110.0, y, pitch - 146.0, h),
            text,
            mono(14.0),
            INK,
            true,
        );
        if i / 2 + 1 < rows {
            hline(p, x, y + h, pitch - 36.0, LINE);
        }
    }
}

fn scroll(ui: &mut Ui, r: Rect, h: f32, render: impl FnOnce(&Ui, Rect)) {
    let mut scroll_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("sensor-scroll")
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    scroll_ui.set_clip_rect(r);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut scroll_ui, |ui| {
            let (_, inner) = ui.allocate_space(vec2((r.width() - 8.0).max(1.0), h));
            render(ui, inner);
        });
}
