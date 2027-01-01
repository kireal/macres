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
    let pal = palette(ui.ctx());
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
                            .color(pal.text),
                    )
                    .extend()
                    .selectable(true),
                );
            }
        },
    );
}

/// The process whose window asks for confirmation, and the result once asked.
pub(super) struct Ending {
    process: (u32, u64),
    asked: Option<std::io::Result<()>>,
}

impl Ending {
    /// Draws the question over the window's buttons. False closes it.
    fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        name: &str,
        end: impl Fn(u32, u64, bool) -> std::io::Result<()>,
    ) -> bool {
        let pal = palette(ui.ctx());
        let (pid, start) = self.process;
        let (message, color) = match &self.asked {
            None => (format!("End {name}? Unsaved work may be lost."), pal.danger),
            Some(Ok(())) => (format!("Waiting for {name} to end."), pal.text),
            Some(Err(err)) => (
                match err.raw_os_error() {
                    Some(libc::EIO) => "Could not send the quit request.".into(),
                    Some(libc::EPERM) => "macOS does not let you end this process.".into(),
                    Some(libc::ESRCH) => "This process has already ended.".into(),
                    _ => format!("Could not end {name}."),
                },
                pal.danger,
            ),
        };
        let mut right = r.right();
        let mut button = |width: f32, label, glyph| {
            let slot = rect(right - width, r.top(), width, r.height());
            right = slot.left() - 9.0;
            action(ui, slot, label, glyph)
        };
        let close = if self.asked.is_none() {
            "Cancel"
        } else {
            "Back"
        };
        let keep = !button(96.0, close, Glyph::Close);
        // A refused app quit still allows an explicit force request. A gone
        // process or a permissions error does not.
        let force = self.can_force() && button(118.0, "Force end", Glyph::Bolt);
        if force || self.asked.is_none() && button(76.0, "End", Glyph::Check) {
            self.asked = Some(end(pid, start, force));
        }
        fit(
            ui.painter(),
            rect(r.left(), r.top() + 5.0, right - r.left() - 4.0, 24.0),
            &message,
            sans(13.5),
            color,
            false,
        );
        keep
    }

    fn can_force(&self) -> bool {
        match &self.asked {
            Some(Err(error)) => error.raw_os_error() == Some(libc::EIO),
            _ => true,
        }
    }
}

#[test]
fn only_a_failed_app_quit_allows_force_after_an_error() {
    for code in [libc::EIO, libc::ESRCH, libc::EPERM, libc::EINVAL] {
        let ending = Ending {
            process: (123, 456),
            asked: Some(Err(std::io::Error::from_raw_os_error(code))),
        };
        assert_eq!(ending.can_force(), code == libc::EIO);
    }
}

impl App {
    fn settings_height(&self) -> f32 {
        let reactions = if self.monitor.advising() { 44. } else { 0. };
        appearance::PICKER_HEIGHT + 2. * 64. + reactions + self.updates.height() + 48.
    }

    pub(super) fn open_history(&mut self) {
        self.confirm_clear = false;
        self.recorder.dismiss_clear_status();
        // Remember the route on the sheet itself. A theme change while the
        // sheet is open can add or remove the sidebar underneath it.
        self.dialog = Some(Dialog::Recording {
            from_settings: self.dialog == Some(Dialog::Settings),
        });
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context, now: Instant) {
        let pal = palette(ctx);
        if !matches!(self.dialog, Some(Dialog::Process(_))) {
            self.ending = None;
        }
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let dims = ctx.content_rect().size() - vec2(42.0, 42.0);
        if dialog == Dialog::Guide {
            let modal = Modal::new(Id::unique("byte-popup"))
                .frame(Frame::NONE)
                .backdrop_color(pal.backdrop(180))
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
                let (name, g, c) = kind.style(&pal);
                (vec2(876.0, 646.0).min(dims), name, g, c)
            }
            Dialog::Settings => (
                vec2(742., self.settings_height() + 83.).min(dims),
                if pal.id.light() {
                    "Settings"
                } else {
                    "SETTINGS"
                },
                Glyph::Settings,
                pal.accent,
            ),
            Dialog::Mac(idx) => (
                vec2(900., if *idx == 0 { 645. } else { 765. }).min(dims),
                "MACHINE",
                Glyph::Computer,
                pal.secondary,
            ),
            Dialog::Swarm => (
                vec2(700., 530.).min(dims),
                "SWARM",
                Glyph::Swarm,
                pal.secondary,
            ),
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
                pal.accent,
            ),
            Dialog::Fleets => (
                vec2(1220., 748.).min(dims),
                "FLEETS",
                Glyph::Swarm,
                pal.secondary,
            ),
            Dialog::Agents => (
                vec2(1040., 636.).min(dims),
                "AGENT BOARD",
                Glyph::Group,
                pal.network,
            ),
            Dialog::Report => (
                vec2(1136., 724.).min(dims),
                if self.report.is_tasks() && self.table.pane != super::Pane::Swarm {
                    "TASK REPORT"
                } else {
                    "SWARM REPORT"
                },
                Glyph::Time,
                pal.accent,
            ),
            Dialog::Recording { .. } => (
                vec2(688., 538.).min(dims),
                "HISTORY",
                Glyph::Time,
                pal.accent,
            ),
            Dialog::Viewer => (
                vec2(676., 478.).min(dims),
                "WEB VIEWER",
                Glyph::Network,
                pal.network,
            ),
            Dialog::Shortcuts => (
                vec2(648., 333.).min(dims),
                "Keyboard shortcuts",
                Glyph::List,
                pal.accent,
            ),
            Dialog::Licenses => (
                vec2(830., 620.).min(dims),
                "LICENSES",
                Glyph::List,
                pal.accent,
            ),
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
                pal.accent,
            ),
        };
        let modal = Modal::new(Id::unique(("detail", &dialog)))
            .frame(Frame::NONE)
            .backdrop_color(pal.backdrop(198))
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter().clone();
                panel(&p, r, blend(pal.edge, color, 0.43), pal.panel);
                let inner = r.shrink(22.0);
                let y = r.top() + 32.0;
                icon.paint(&p, pos2(inner.left() + 12.0, y), 24.0, color);
                let title = left(
                    &p,
                    inner.left() + 35.0,
                    y,
                    name,
                    pal.display(28.0),
                    pal.bright,
                );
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
                hline(&p, inner.left(), r.top() + 56.0, inner.width(), pal.edge);
                match &dialog {
                    Dialog::Guide => unreachable!(),
                    Dialog::Shortcuts => self.shortcuts(ui, content),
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
                                glide::Source {
                                    history: &self.history,
                                    changed: self.last_read
                                },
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
                            self.monitor.advising().then_some(&self.byte),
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
                                pal.accent,
                            );
                            ctx.request_repaint_after(Duration::from_millis(150));
                        } else {
                            self.show_report(ui, content, y);
                        }
                    }
                    Dialog::Recording { .. } => self.recording(ui, content),
                    Dialog::Viewer => self.viewer.settings(ui, content),
                    Dialog::Settings => {
                        left(
                            &p,
                            title.right() + 12.,
                            y + 1.,
                            concat!("v", env!("CARGO_PKG_VERSION")),
                            mono(12.5),
                            pal.muted,
                        );
                        if action(
                            ui,
                            rect(inner.right() - 172., y - 14., 128., 29.),
                            "Shortcuts",
                            Glyph::List,
                        ) {
                            self.dialog = Some(Dialog::Shortcuts);
                        }
                        let height = self.settings_height();
                        if content.height() < height {
                            scroll(ui, content, height, |ui, r| self.settings(ui, r));
                        } else {
                            self.settings(ui, content);
                        }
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
                        let mut x = inner.right() - RANGE_WIDTH - 50.0;
                        self.history_picker(
                            ui,
                            rect(x, y - 13., RANGE_WIDTH, 26.),
                            "detail-window",
                        );
                        x -= 153.;
                        if action(
                            ui,
                            rect(x, y - 14., 144., 28.),
                            "Top processes",
                            Glyph::List,
                        ) {
                            self.rank_processes(kind);
                        }
                        let h = &self.sample.host;
                        let subtitle = match kind {
                            Instrument::Cpu => h.cpu_name.clone(),
                            Instrument::Gpu => self
                                .sample
                                .gpu
                                .as_ref()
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
                                "↓ {}    ↑ {}",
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
                        fit(
                            &p,
                            rect(
                                title.right() + 16.0,
                                y - 13.0,
                                x - title.right() - 30.0,
                                26.0,
                            ),
                            &subtitle,
                            sans(14.0),
                            pal.text,
                            false,
                        );
                        content.set_top(content.top() + 11.0);
                        let mut dashboard = self.dashboard();
                        (dashboard.glide, dashboard.tween) = self.local_source().progress(
                            ctx,
                            self.window,
                            now,
                            Motion::for_frame(ctx),
                        );
                        dashboard.detail(ui, content, kind);
                    }
                }
            });
        if modal.should_close() {
            self.dialog = matches!(
                dialog,
                Dialog::Shortcuts
                    | Dialog::Licenses
                    | Dialog::Recording {
                        from_settings: true
                    }
                    | Dialog::Viewer
            )
            .then_some(Dialog::Settings);
        }
    }

    fn recording(&mut self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        use crate::archive::Mode;
        let p = ui.painter();
        let x = r.left();
        let y = r.top() + 22.;
        let previous = (self.recorder.mode, self.swarm.background);
        let mut picked = false;
        left(p, x, y, "Record on this Mac", sans(16.), pal.bright);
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
        left(p, x, y + 38., detail, sans(14.), pal.text);
        left(p, x, y + 73., "Monitor saved hosts", sans(15.), pal.bright);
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
            pal.muted,
        );
        hline(p, x, y + 125., r.width(), pal.line);
        let y = y + 39.;
        left(
            p,
            x,
            y + 115.,
            "LOCAL SQLITE HISTORY",
            pal.display(21.),
            pal.bright,
        );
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
            left(p, x, y, name, sans(13.5), pal.muted);
            right(
                p,
                r.right(),
                y,
                value,
                if i == 2 { mono(12.) } else { sans(13.5) },
                pal.text,
            );
        }
        left(
            p,
            x,
            y + 228.,
            "Apps running as your user can read the database. Command lines and SSH keys are excluded.",
            sans(12.5),
            pal.muted,
        );
        hline(p, x, y + 251., r.width(), pal.line);
        left(p, x, y + 278., "AGENT CLI", pal.display(21.), pal.bright);
        let cmd = "macres swarm load --since 15m --json";
        let bar = rect(x, y + 300., r.width() - 118., 34.);
        field(p, bar, pal.edge, pal.inset);
        left(p, x + 10., bar.center().y, cmd, mono(13.), pal.accent);
        if action(
            ui,
            rect(r.right() - 108., y + 300., 108., 34.),
            "Copy",
            Glyph::Check,
        ) {
            ui.ctx().copy_text(cmd.into());
        }
        if let Some(message) = self.monitoring_save.error() {
            left(p, x, y + 356., message, sans(13.), pal.danger);
        } else if let Some(status) = self.recorder.clear_status() {
            use crate::archive::ClearStatus;
            let (message, color) = match status {
                ClearStatus::Clearing => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150));
                    ("Clearing saved history…", pal.accent)
                }
                ClearStatus::Cleared => ("Saved history cleared.", pal.accent),
                ClearStatus::Failed => (
                    "Could not confirm deletion. Check the history folder or other open windows.",
                    pal.danger,
                ),
            };
            left(p, x, y + 356., message, sans(13.), color);
        } else if let Some(problem) = self.recorder.problem() {
            left(p, x, y + 356., problem, sans(13.), pal.danger);
        } else {
            left(
                p,
                x,
                y + 356.,
                "Reads saved measurements without opening SSH connections.",
                sans(13.),
                pal.muted,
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
                pal.danger,
            );
            if action(
                ui,
                rect(r.right() - 161., bottom - 15., 161., 30.),
                "Cancel",
                Glyph::Close,
            ) {
                self.confirm_clear = false;
            }
            if action(
                ui,
                rect(r.right() - 305., bottom - 15., 134., 30.),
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
        let top = r.top() + appearance::PICKER_HEIGHT;
        let picker = self
            .theme_picker
            .get_or_insert_with(|| appearance::Picker::new(&self.theme, self.capture.is_none()));
        if let Some(choice) = picker.show(
            ui,
            r.with_max_y(top),
            &self.theme,
            &self.byte,
            self.theme_error,
        ) {
            self.theme_error = choice
                .and_then(|design| {
                    if let Some(initial) = &mut self.preferences {
                        design.key.save()?;
                        initial.theme = design.key;
                    }
                    self.theme = design;
                    Ok(())
                })
                .err();
        }
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let x = r.left();
        let motion = self.motion_override;
        let hint = match motion {
            Motion::Off => "Update once per sample without animation.",
            _ if !self.motion => "Reduce Motion is on in macOS.",
            Motion::Smooth => "Move charts and bars briefly with each sample.",
            Motion::Glide => "Scroll charts continuously and smooth bar changes.",
        };
        left(p, x, top + 24., "Chart motion", sans(15.), pal.text);
        left(p, x, top + 44., hint, sans(12.7), pal.muted);
        let selector = |y| rect(r.right() - 255., y - 17., 255., 34.);
        if let Some(value) = preference(
            ui,
            selector(top + 32.),
            "Chart motion",
            Motion::ALL.map(|m| (m.label(), m)),
            motion,
        ) {
            self.motion_override = value;
            self.motion = value.enabled();
        }
        hline(p, x, top + 64., r.width(), pal.line);

        let advising = self.monitor.advising();
        if toggle(
            ui,
            r,
            top + 96.,
            "Advisor",
            if advising {
                "Turning this off clears advice and app patterns."
            } else {
                "Get local tips about app activity and resource use."
            },
            advising,
        ) {
            self.set_advisor(ui.ctx(), !advising);
            self.save_display();
        }
        let mut bottom = top + 128.;
        if advising {
            let title = format!("{} reactions", pal.guide.name());
            let y = bottom + 15.;
            left(p, x, y, &title, sans(15.), pal.text);
            if let Some(value) = preference(
                ui,
                selector(y),
                &title,
                [("System", None), ("On", Some(true)), ("Off", Some(false))],
                self.reactions_override,
            ) {
                self.reactions_override = value;
                self.byte_reactions = value.unwrap_or_else(preferences::system_motion);
            }
            bottom += 44.;
        }
        hline(p, x, bottom, r.width(), pal.line);
        self.updates.settings(ui, r.with_min_y(bottom));
        let y = bottom + self.updates.height() + 16.;
        let pitch = (r.width() + 10.) / 4.;
        let link = |i: usize, name, icon| {
            let item = rect(x + i as f32 * pitch, y, pitch - 10., 32.);
            let clicked = action(ui, item, name, icon);
            Glyph::ArrowRight.paint(p, pos2(item.right() - 17., item.center().y), 12., pal.muted);
            clicked
        };
        if link(0, "Swarm", Glyph::Swarm) {
            self.swarm.edit(None);
            self.dialog = Some(Dialog::Swarm);
        }
        if link(1, "History", Glyph::Time) {
            self.open_history();
        }
        if link(2, "Viewer", Glyph::Network) {
            self.dialog = Some(Dialog::Viewer);
        }
        if link(3, "Licenses", Glyph::List) {
            self.dialog = Some(Dialog::Licenses);
        }
    }

    fn shortcuts(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let guide = format!("Show or hide {}", pal.guide.name());
        for (i, (key, label)) in [
            ("Space", "Pause or resume"),
            ("Cmd F", "Filter list"),
            ("1–6", "Open a panel"),
            ("Enter", "Show details"),
            ("Cmd L", "Edit layout"),
            ("G", "Group by app"),
            ("P", "Always on top"),
            ("S / R", "Sort or reverse"),
            ("F", "Full list"),
            ("W", "Power column"),
            ("Ctrl Cmd F", "Full screen"),
            ("T", "Process tree"),
            ("C / M", "Containers / Swarm"),
            if self.monitor.advising() {
                ("B", guide.as_str())
            } else {
                ("F1", "Settings")
            },
        ]
        .into_iter()
        .enumerate()
        {
            let x = r.left() + (i % 2) as f32 * (r.width() * 0.5 + 8.);
            let y = r.top() + 21. + (i / 2) as f32 * 35.;
            left(p, x, y, key, mono(12.5), pal.accent);
            fit(
                p,
                rect(x + 92., y - 10., r.width() * 0.5 - 100., 20.),
                label,
                sans(14.),
                pal.text,
                false,
            );
        }
    }

    fn process_detail(&mut self, ui: &Ui, r: Rect, key: &Identity) {
        let pal = palette(ui.ctx());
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
                pal.muted,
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
        let id_rect = right(p, r.right(), y, id, mono(14.0), pal.muted);
        if let Some(texture) = self.icons.get(row.pid, row.started, &row.name) {
            p.image(
                texture,
                rect(x, y - 14.0, 28.0, 28.0),
                Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            Glyph::App.paint(p, pos2(x + 14.0, y), 24.0, pal.memory);
        }
        fit(
            p,
            rect(x + 39.0, y - 17.0, id_rect.left() - x - 50.0, 34.0),
            &row.name,
            sans(20.0),
            pal.bright,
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
            pal.muted,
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
            field(p, cell, pal.line, pal.inset);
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
                pal.muted,
            );
            left(
                p,
                cell.left() + 11.0,
                cell.top() + 45.0,
                cell_text(row, col),
                mono(16.0),
                column_color(&pal, col),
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
        let rail_rect = right(p, r.right(), y + 230.0, rails, mono(12.5), pal.warning);
        fit(
            p,
            rect(x, y + 218.0, rail_rect.left() - x - 12., 24.),
            extras,
            sans(13.5),
            pal.text,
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
            pal.muted,
        );
        let network = if row.network.is_none() {
            "Waiting for per-process traffic from macOS nettop."
        } else {
            "Network combines incoming and outgoing traffic on external links."
        };
        if y + 287. < r.bottom() - 50. {
            left(p, x, y + 277.0, network, sans(13.0), pal.muted);
        }
        if y + 314. < r.bottom() - 50.
            && row.count == 1
            && self.monitor.advising()
            && let Some(note) = self.byte.process_note(row.pid, row.started)
        {
            Glyph::Talk.paint(p, pos2(x + 8., y + 303.), 16., pal.secondary);
            let name = left(
                p,
                x + 23.,
                y + 303.,
                pal.guide.name(),
                sans(13.),
                pal.secondary,
            );
            let start = name.right() + 9.;
            fit(
                p,
                rect(start, y + 293., r.right() - start, 20.),
                &note,
                mono(12.5),
                pal.text,
                false,
            );
        }
        hline(p, x, r.bottom() - 50.0, r.width(), pal.line);
        let foot = r.with_min_y(r.bottom() - 35.0).with_max_y(r.bottom() - 1.0);
        // Ending a group could stop unrelated work, and MacRes has its own Quit.
        if row.count == 1 && row.pid > 1 && row.started != 0 && row.pid != std::process::id() {
            let process = (row.pid, row.started);
            if self.ending.as_ref().is_some_and(|e| e.process != process) {
                self.ending = None;
            }
            if let Some(ending) = &mut self.ending {
                if !ending.show(ui, foot, &row.name, crate::telemetry::end_process) {
                    self.ending = None;
                }
                return;
            }
            if action(
                ui,
                foot.with_max_x(foot.left() + 126.0),
                "End process",
                Glyph::Close,
            ) {
                self.ending = Some(Ending {
                    process,
                    asked: None,
                });
            }
        }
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
    let pal = palette(ui.ctx());
    let response = click(ui, r, name);
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    let p = &painter;
    field(
        p,
        r,
        if hot { pal.accent } else { pal.edge },
        if hot { pal.active_bg } else { pal.raised },
    );
    glyph.paint(p, pos2(r.left() + 20.0, r.center().y), 15.0, pal.accent);
    left(
        p,
        r.left() + 37.0,
        r.center().y,
        name,
        sans(14.0),
        pal.bright,
    );
    response.clicked()
}

pub(super) fn preference<T: Copy + Eq>(
    ui: &Ui,
    r: Rect,
    name: &str,
    options: [(&str, T); 3],
    current: T,
) -> Option<T> {
    let pal = palette(ui.ctx());
    let p = ui.painter();
    field(p, r, pal.edge, pal.inset);
    let pitch = (r.width() - 6.) / 3.;
    let mut picked = None;
    for (i, (label, value)) in options.into_iter().enumerate() {
        let cell = rect(
            r.left() + 3. + i as f32 * pitch,
            r.top() + 3.,
            pitch,
            r.height() - 6.,
        );
        let response = click(ui, cell, (name, label));
        let selected = value == current;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, label));
        let hot = response.hovered() || response.has_focus();
        if selected || hot {
            field(p, cell, if hot { pal.accent } else { pal.edge }, pal.panel);
        }
        center(
            p,
            cell.center().x,
            cell.center().y,
            label,
            sans(13.5),
            if selected { pal.accent } else { pal.text },
        );
        if response.clicked() {
            picked = Some(value);
        }
    }
    picked
}

fn toggle(ui: &Ui, r: Rect, y: f32, name: &str, hint: &str, on: bool) -> bool {
    let pal = palette(ui.ctx());
    let response = click(ui, rect(r.left(), y - 23.0, r.width(), 51.0), name);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, name));
    let hot = response.hovered() || response.has_focus();
    let painter = ui.painter().clone();
    let p = &painter;
    left(
        p,
        r.left(),
        y - 7.0,
        name,
        sans(15.0),
        if hot { pal.bright } else { pal.text },
    );
    fit(
        p,
        rect(r.left(), y + 4., r.width() - 52., 18.),
        hint,
        sans(12.7),
        pal.muted,
        false,
    );
    switch(p, r.right(), y, on);
    response.clicked()
}

pub(super) fn switch(p: &Painter, edge: f32, y: f32, on: bool) {
    let pal = palette(p.ctx());
    let field_r = rect(edge - 48.0, y - 10.0, 48.0, 23.0);
    if pal.id.light() {
        let track = field_r.with_min_x(edge - 40.);
        let knob = pos2(
            if on { edge - 11.5 } else { track.left() + 11.5 },
            track.center().y,
        );
        p.rect_filled(track, 12., if on { pal.accent } else { pal.readout_edge });
        p.circle_filled(knob + vec2(0., 0.7), 10., Color32::from_black_alpha(28));
        p.circle_filled(knob, 9.5, Color32::WHITE);
        return;
    }
    field(
        p,
        field_r,
        if on { pal.accent } else { pal.dim },
        if on { pal.active_bg } else { pal.inset },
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
    fill(p, knob, if on { pal.accent } else { pal.muted });
    if on {
        Glyph::Check.paint(p, knob.center(), 11.0, pal.inset);
    }
}

impl Dashboard<'_> {
    fn detail(&self, ui: &mut Ui, r: Rect, kind: Instrument) {
        let pal = palette(ui.ctx());
        let rail = self.data.power_reading().0;
        let mut temperature_source = None;
        let lines = match kind {
            Instrument::Cpu => {
                let mut lines = vec![self.trace("CPU load", Metric::Cpu, pal.accent)];
                temperature_source = self.history.recent_temperature_source();
                if temperature_source.is_some() {
                    lines.push(self.trace("CPU temperature", Metric::CpuTemp, pal.warning));
                }
                lines
            }
            Instrument::Gpu => vec![
                self.trace("GPU load", Metric::Gpu, pal.secondary),
                self.trace("GPU memory", Metric::Vram, pal.memory),
            ],
            Instrument::Memory => vec![
                self.trace("Physical", Metric::Memory, pal.memory),
                self.trace("Pressure", Metric::Pressure, pal.secondary),
            ],
            Instrument::Power => {
                let mut traces = Vec::new();
                if matches!(rail, Rail::Components | Rail::System) {
                    traces.push(self.trace(rail.label(), Metric::Power(rail), pal.warning));
                }
                traces.extend([
                    self.trace("CPU", Metric::CpuPower, pal.accent),
                    self.trace("GPU", Metric::GpuPower, pal.secondary),
                ]);
                traces
            }
            Instrument::Network => vec![
                self.trace("Download", Metric::Download, pal.network),
                self.trace("Upload", Metric::Upload, pal.upload),
            ],
            Instrument::Disk => vec![
                self.trace("Read", Metric::Read, pal.danger),
                self.trace("Write", Metric::Write, pal.warning),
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
        left(p, x, y, "Sensor", sans(13.0), pal.muted);
        for (i, name) in ["Current", "Minimum", "Average", "Peak"]
            .into_iter()
            .enumerate()
        {
            right(p, col(i), y, name, sans(13.0), pal.muted);
        }
        y += 15.0;
        for (i, t) in lines.iter().enumerate() {
            if i % 2 == 0 {
                fill(p, rect(x, y, r.width(), 32.0), pal.raised);
            }
            fill(p, rect(x + 8.0, y + 12.0, 7.0, 7.0), t.color);
            left(p, x + 24.0, y + 16.0, t.name, sans(14.0), pal.bright);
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
                    if j == 0 { t.color } else { pal.text },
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
            field(p, slot, pal.readout_edge, pal.readout);
            Glyph::Time.paint(p, pos2(slot.left() + 14., header_y), 13., pal.muted);
            right(p, hover_x, header_y, sample.label(), mono(12.), pal.bright);
            for (i, t) in lines.iter().enumerate() {
                let value = sample.value(t);
                let line_y = header_y + 31. + i as f32 * 32.;
                fit(
                    p,
                    rect(slot.left() + 6., line_y - 11., pitch - 11., 22.),
                    &fmt::metric(t.metric, value),
                    mono(13.5),
                    if value.is_some() { t.color } else { pal.muted },
                    true,
                );
            }
        }
        y += 11.0;
        hline(p, x, y, r.width(), pal.edge);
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
        let pal = palette(ui.ctx());
        let painter = ui.painter().clone();
        let p = &painter;
        let h = &self.data.host;
        let y = r.top() + 14.0;
        let subtitle = if h.topology.is_empty() {
            format!("{} CPU cores", h.physical_cores)
        } else {
            format!("{} CPU cores    /    {}", h.physical_cores, h.topology)
        };
        let clock = right(p, r.right(), y, fmt::clock(h.freq_mhz), mono(13.), pal.text);
        fit(
            p,
            rect(r.left(), y - 11., clock.left() - r.left() - 8., 22.),
            &subtitle,
            sans(14.),
            pal.bright,
            false,
        );
        let core_r = if let Some(source) = temperature_source {
            fit(
                p,
                rect(r.left(), y + 9., r.width(), 22.),
                &format!("Temperature sensor   ·   {source}"),
                sans(13.),
                pal.warning,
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
                let tween = self.core_tween(ui.ctx());
                hovered = core_grid(ui, inner, h, &columns, self.previous_cores, tween);
            });
            if let Some(i) = hovered {
                let slot = rect(r.center().x - 110., y - 12., 220., 24.);
                let clock = h
                    .core_clocks
                    .get(i)
                    .filter(|&&v| v > 0)
                    .map_or_else(String::new, |&v| fmt::clock(v));
                field(p, slot, pal.readout_edge, pal.readout);
                left(
                    p,
                    slot.left() + 9.,
                    y,
                    h.core_label(i),
                    mono(12.),
                    pal.bright,
                );
                right(p, slot.left() + 140., y, clock, mono(12.), pal.text);
                right(
                    p,
                    slot.right() - 9.,
                    y,
                    fmt::percent(Some(h.cores[i])),
                    mono(13.),
                    pal.accent,
                );
            }
        } else {
            center(
                p,
                core_r.center().x,
                core_r.center().y,
                "Waiting for CPU counters",
                sans(14.0),
                pal.muted,
            );
        }
    }

    fn power_info(&self, ui: &mut Ui, r: Rect) {
        let pal = palette(ui.ctx());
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
            Rail::Unavailable if !power.sensors => {
                "Using system counters. Apple silicon sensor readings are unavailable."
            }
            _ => "Available readings depend on the chip and macOS version.",
        };
        fit(
            ui.painter(),
            rect(r.left(), r.bottom() - 29., r.width(), 24.),
            note,
            sans(13.0),
            pal.muted,
            false,
        );
    }
    fn gpu_info(&self, ui: &Ui, r: Rect) {
        let pal = palette(ui.ctx());
        let Some(g) = &self.data.gpu else {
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
            pal.muted,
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
        let pal = palette(ui.ctx());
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
        left(ui.painter(), x, y, headers[0], sans(13.5), pal.muted);
        for (i, name) in headers.into_iter().enumerate().skip(1) {
            right(ui.painter(), right_col(i), y, name, sans(13.5), pal.muted);
        }
        let area = r.with_min_y(r.top() + 31.0);
        if count == 0 {
            center(
                ui.painter(),
                area.center().x,
                area.center().y,
                "No active devices",
                sans(14.0),
                pal.muted,
            );
            return;
        }
        scroll(ui, area, count as f32 * 58.0, |ui, body| {
            let painter = ui.painter().clone();
            let p = &painter;
            let device_width = right_col(1) - x - 137.0;
            for i in 0..count {
                let y = body.top() + 58.0 * i as f32;
                hline(p, x, y, body.width(), pal.line);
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
                        pal.bright,
                        false,
                    );
                    fit(
                        p,
                        rect(x, y + 26., device_width, 19.),
                        &d.model,
                        sans(12.),
                        pal.muted,
                        false,
                    );
                    if let Some(pct) = percent(d.used, d.total) {
                        segmented(p, rect(x, y + 47., device_width, 5.), pct, pal.danger, 7.);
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
                        [pal.text, pal.text, pal.danger, pal.warning],
                    )
                } else {
                    let n = &h.network.interfaces[i];
                    fit(
                        p,
                        rect(x, y + 7.0, device_width, 22.0),
                        &n.name,
                        mono(13.),
                        pal.bright,
                        false,
                    );
                    fit(
                        p,
                        rect(x, y + 27.0, device_width, 21.0),
                        &n.description,
                        sans(12.5),
                        pal.muted,
                        false,
                    );
                    (
                        [
                            fmt::sized(n.received),
                            fmt::sized(n.sent),
                            rate(n.down_bps, n.valid),
                            rate(n.up_bps, n.valid),
                        ],
                        [pal.text, pal.text, pal.network, pal.upload],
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
    let pal = palette(ui.ctx());
    let painter = ui.painter().clone();
    let p = &painter;
    let rows = fields.len().div_ceil(2);
    let h = (r.height() / rows as f32).min(53.0);
    let pitch = (r.width() + 36.0) / 2.0;
    for (i, (name, text)) in fields.iter().enumerate() {
        let x = r.left() + (i % 2) as f32 * pitch;
        let y = r.top() + h * (i / 2) as f32;
        left(p, x, y + h / 2.0, name, sans(14.0), pal.muted);
        fit(
            p,
            rect(x + 110.0, y, pitch - 146.0, h),
            text,
            mono(14.0),
            pal.text,
            true,
        );
        if i / 2 + 1 < rows {
            hline(p, x, y + h, pitch - 36.0, pal.line);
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
