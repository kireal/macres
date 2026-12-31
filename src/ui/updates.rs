//! The first interactive window owns the update UI. Never give the helper
//! access to the monitor, its IPC endpoint, or any readings.
use super::*;

// State and commands defined in native/updates.h. A manual check must never
// turn into a restart if the state changes between painting and clicking.
const MODE: u8 = 3;
const AUTOMATIC: u8 = 3;
const CAN_CHECK: u8 = 4;
const READY: u8 = 8;
const AVAILABLE: u8 = 16;
const BUSY: u8 = 32;
const CHECK: u8 = b'?';
const RESTART: u8 = b'!';
const QUIET_RESTART: u8 = b'q';

unsafe extern "C" {
    fn mr_updates_start(wake: extern "C" fn()) -> bool;
    fn mr_update_state() -> u8;
    fn mr_update_quiet() -> bool;
    fn mr_update_command(command: u8);
}

#[derive(Default)]
pub(super) struct Updates {
    enabled: bool,
    state: u8,
    quiet_since: Option<Instant>,
}

impl App {
    pub(super) fn can_restart(&self) -> bool {
        self.capture.is_none()
            && self.preferences.is_some()
            && self.monitoring_save.error().is_none()
            && self.dialog.is_none()
            && self.tile_editor.is_none()
            && self.swarm_editor.is_none()
            && !self.byte.has_draft()
            && !self.schedule.paused
            && !self.viewer.enabled()
            && !(self.swarm.has_hosts()
                && (self.swarm.background || self.table.pane == Pane::Swarm))
            && !matches!(
                self.recorder.clear_status(),
                Some(crate::archive::ClearStatus::Clearing)
            )
    }

    pub(super) fn maintain_updates(&mut self, ctx: &Context) {
        if !self.updates.enabled {
            return;
        }
        // SAFETY: logic and AppKit callbacks run on the main thread.
        let state = unsafe { mr_update_state() };
        self.updates.state = state;
        let safe = state & (MODE | READY) == AUTOMATIC | READY
            && self.can_restart()
            && unsafe { mr_update_quiet() };
        if self.prepare_restart(Instant::now(), safe, Self::save_display) {
            self.updates.send(QUIET_RESTART);
        } else if safe {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
    }

    fn prepare_restart(
        &mut self,
        now: Instant,
        safe: bool,
        save: impl FnOnce(&mut Self) -> bool,
    ) -> bool {
        let since = &mut self.updates.quiet_since;
        if !safe {
            *since = None;
            return false;
        }
        if now.duration_since(*since.get_or_insert(now)) < Duration::from_secs(30) {
            return false;
        }
        *since = None;
        save(self)
    }
}

impl Updates {
    pub(super) fn start(&mut self) {
        // SAFETY: main thread after AppKit setup. No App pointer escapes.
        self.enabled = unsafe { mr_updates_start(menu::wake) };
    }

    fn send(&self, command: u8) {
        // SAFETY: installed on this main thread. The message is a single byte.
        unsafe { mr_update_command(command) }
    }

    pub(super) fn height(&self) -> f32 {
        if self.enabled { 64. } else { 0. }
    }

    pub(super) fn settings(&self, ui: &Ui, r: Rect) {
        if !self.enabled {
            return;
        }
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let y = r.top() + 23.;
        let mode = self.state & MODE;
        let ready = self.state & READY != 0;
        left(p, r.left(), y, "Software updates", sans(15.), pal.text);
        hline(p, r.left(), r.top() + self.height(), r.width(), pal.line);
        let hint = match mode {
            0 => "Updater not ready. If this persists, quit all copies and reopen MacRes.",
            _ if ready => "Restart now or install when the last copy of MacRes quits.",
            1 => "Check only when you ask. Choose this if you update with Homebrew.",
            2 => "Check GitHub daily and ask before downloading.",
            _ => "Download and install on quit or after 30 seconds hidden with no active sessions.",
        };
        fit(
            p,
            rect(r.left(), y + 14., r.width(), 19.),
            hint,
            sans(12.7),
            pal.muted,
            false,
        );
        if mode == 0 {
            return;
        }
        if self.state & BUSY == 0 && !ready {
            for (i, label) in ["Manual", "Notify", "Automatic"].into_iter().enumerate() {
                let item = rect(r.right() - 447. + i as f32 * 92., y - 15., 90., 30.);
                let value = i as u8 + 1;
                if choice(ui, item, "updates", label, mode == value) && mode != value {
                    self.send(value);
                }
            }
        }
        if ready || self.state & CAN_CHECK != 0 {
            let (label, command) = if ready {
                ("Restart to Update", RESTART)
            } else if self.state & AVAILABLE != 0 {
                ("Show Update…", CHECK)
            } else {
                ("Check Now…", CHECK)
            };
            if detail::action(
                ui,
                rect(r.right() - 165., y - 15., 165., 30.),
                label,
                Glyph::App,
            ) {
                self.send(command);
            }
        } else {
            right(
                p,
                r.right(),
                y,
                "Checking for updates…",
                sans(14.),
                pal.muted,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{advisor_fixture, designs, fixture, key, labels, render};

    #[test]
    fn quiet_restart_requires_an_uninterrupted_period_and_a_successful_save() {
        let (_, mut app) = fixture();
        let start = Instant::now();
        let mut tick = |seconds, safe, saved| {
            app.prepare_restart(start + Duration::from_secs(seconds), safe, |_| saved)
        };
        assert!(!tick(0, true, true));
        assert!(!tick(29, true, true));
        assert!(!tick(30, false, true));
        assert!(!tick(31, true, true));
        assert!(!tick(60, true, true));
        assert!(!tick(61, true, false));
        assert!(!tick(62, true, true));
        assert!(tick(92, true, true));
        assert!(!tick(93, true, true));
    }

    #[test]
    fn quiet_restart_respects_unsaved_or_paused_work() {
        use crate::archive::Mode;
        let (_, mut app) = fixture();
        assert!(!app.can_restart());
        app.preferences = Some(Preferences::default());
        assert!(app.can_restart());
        app.schedule.paused = true;
        assert!(!app.can_restart());
        app.schedule.paused = false;
        app.dialog = Some(Dialog::Settings);
        assert!(!app.can_restart());
        app.dialog = None;
        app.tile_editor = Some(tiles::Editor::new(app.tiles));
        assert!(!app.can_restart());
        app.tile_editor = None;
        app.swarm_editor = Some(tiles::Editor::new(app.swarm_tiles));
        assert!(!app.can_restart());
        app.swarm_editor = None;
        assert!(app.can_restart());
        app.monitoring_save
            .apply((Mode::Processes, true), (Mode::Off, false), |_| Err("busy"));
        assert!(!app.can_restart());
    }

    #[test]
    fn a_docked_advisor_draft_blocks_quiet_restart_until_cleared() {
        let (ctx, mut app) = advisor_fixture();
        let size = vec2(1760., 930.);
        app.preferences = Some(Preferences::default());
        app.byte.panel_open = true;
        render(&ctx, &mut app, size, vec![]);
        assert!(app.can_restart());
        ctx.memory_mut(|m| m.request_focus(byte::input_id()));
        render(
            &ctx,
            &mut app,
            size,
            vec![Event::Text("unfinished question".into())],
        );
        assert!(app.dialog.is_none() && !app.can_restart());
        render(&ctx, &mut app, size, vec![key(Key::Escape)]);
        assert!(app.can_restart());
    }

    #[test]
    fn smallest_settings_window_scrolls_to_the_update_controls() {
        let (ctx, mut app) = fixture();
        let size = vec2(740., 480.);
        app.dialog = Some(Dialog::Settings);
        app.updates.enabled = true;
        app.updates.state = AUTOMATIC | CAN_CHECK;
        render(&ctx, &mut app, size, vec![]);
        let pointer = Event::PointerMoved(pos2(370., 265.));
        render(&ctx, &mut app, size, vec![pointer.clone()]);
        let scroll = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0., -50.),
            phase: TouchPhase::Move,
            source: MouseWheelSource::Trackpad,
            modifiers: Modifiers::NONE,
        };
        for _ in 0..18 {
            render(&ctx, &mut app, size, vec![pointer.clone(), scroll.clone()]);
        }
        let out = render(&ctx, &mut app, size, vec![]);
        for title in [
            "Software updates",
            "Manual",
            "Notify",
            "Automatic",
            "Check Now…",
        ] {
            assert!(
                labels(&out).any(|(s, r)| s == title && r.top() > 80. && r.bottom() < size.y - 30.),
                "{title}"
            );
        }
    }

    #[test]
    fn update_controls_follow_the_helper_state_in_every_theme() {
        let (ctx, mut app) = fixture();
        let size = vec2(1440., 940.);
        app.dialog = Some(Dialog::Settings);
        let out = render(&ctx, &mut app, size, vec![]);
        assert!(!labels(&out).any(|(text, _)| text == "Software updates"));
        app.updates.enabled = true;
        for design in designs() {
            app.theme = design;
            app.theme.install(&ctx);
            app.updates.state = 2 | CAN_CHECK;
            let out = render(&ctx, &mut app, size, vec![]);
            let mut end = 0.;
            for title in [
                "Software updates",
                "Manual",
                "Notify",
                "Automatic",
                "Check Now…",
            ] {
                let (_, r) = labels(&out)
                    .find(|(s, _)| *s == title)
                    .unwrap_or_else(|| panic!("missing {title}"));
                assert!(
                    r.left() > end && r.right() < size.x && r.bottom() < size.y,
                    "{title}"
                );
                end = r.right();
            }
            for (state, action) in [
                (2 | BUSY, "Checking for updates…"),
                (2 | BUSY | AVAILABLE | CAN_CHECK, "Show Update…"),
                (AUTOMATIC | BUSY | READY, "Restart to Update"),
            ] {
                app.updates.state = state;
                let out = render(&ctx, &mut app, size, vec![]);
                assert!(labels(&out).any(|(s, _)| s == action), "{action}");
                assert!(!labels(&out).any(|(s, _)| s == "Check Now…"));
            }
        }
    }
}
