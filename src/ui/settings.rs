//! CLI changes are saved as one edit before updating the live controls.
use super::{App, Pane, Preferences};
use crate::control::{
    Command, Reply,
    settings::{Custom, Monitor, Operation, Request, Status, View},
};
use eframe::egui::Context;

impl App {
    pub(super) fn set_dashboard(&mut self, combined: bool) {
        if combined && let Some(panel) = &self.local_tree {
            self.card_tree = Some(panel.for_scope(true));
        } else if !combined && let Some(panel) = &self.card_tree {
            self.local_tree = Some(panel.for_scope(false));
        }
        if combined {
            self.swarm.enter_combined(self.table.pane);
            self.table.pane = Pane::Swarm;
        } else if self.swarm.combined() {
            self.table.pane = self.swarm.leave_combined();
        }
        self.table.expanded = false;
        self.transition = 1.;
        self.glide = 1.;
    }

    pub(super) fn handle_command(
        &mut self,
        ctx: &Context,
        cmd: Command,
    ) -> Result<Reply, &'static str> {
        match cmd {
            Command::Viewer(r) => self
                .viewer
                .command(ctx, r, !self.can_mirror())
                .map(Reply::Viewer),
            Command::Settings(r) => {
                let before = self.theme.clone();
                let result = self.update_settings(ctx, r, Preferences::configure)?;
                if !self.theme.same(&before) {
                    self.theme.install(ctx);
                }
                Ok(Reply::Settings(result))
            }
        }
    }

    fn current_settings(&self) -> Status {
        Status {
            theme: Some(self.theme.key),
            custom: Custom::for_design(&self.theme),
            interval_ms: self.schedule.millis,
            monitor: if self.swarm.background {
                Monitor::Always
            } else {
                Monitor::Swarm
            },
            recording: self.recorder.mode,
            view: if self.table.pane == Pane::Swarm && self.swarm.combined() {
                View::Swarm
            } else {
                View::ThisMac
            },
            advisor: Some(self.monitor.advising()),
            byte: self.byte.panel_open,
            local_containers: self.swarm.local_containers,
            paused: self.schedule.paused,
            dry_run: false,
            changed: false,
            would_change: false,
        }
    }

    fn update_settings(
        &mut self,
        ctx: &Context,
        request: Request,
        configure: impl FnOnce(&Request) -> Result<bool, &'static str>,
    ) -> Result<Status, &'static str> {
        request.validate()?;
        let current = self.current_settings();
        if request.settings == Operation::Status {
            return Ok(current);
        }
        if (request.view.is_some() || request.advisor.is_some() || request.byte.is_some())
            && self.dialog.is_some()
        {
            return Err("Close the dialog in MacRes before changing the dashboard.");
        }
        let (advisor, byte) = request.advisor_state(self.monitor.advising(), current.byte);
        if !advisor && byte {
            return Err("Enable Advisor in Settings or use --advisor on to show the guide.");
        }
        if (request.recording.is_some() || request.monitor.is_some())
            && self.monitoring_save.error().is_some()
        {
            return Err(
                "Resolve the unsaved change in Settings → History before editing monitoring.",
            );
        }
        // Resolve the complete pack before touching any preference or live
        // control. Re-applying the same ID also picks up PNG-only edits.
        let target = request
            .theme
            .map(|key| key.load())
            .transpose()
            .map_err(|_| "Cannot load this theme. Check it with macres theme validate.")?;
        let appearance = target.as_ref().unwrap_or(&self.theme);
        let mut next = Status {
            theme: Some(appearance.key),
            custom: Custom::for_design(appearance),
            interval_ms: request.interval_ms.unwrap_or(current.interval_ms),
            monitor: request.monitor.unwrap_or(current.monitor),
            recording: request.recording.unwrap_or(current.recording),
            view: request.view.unwrap_or(current.view),
            advisor: Some(advisor),
            byte,
            local_containers: request.local_containers.unwrap_or(current.local_containers),
            ..current
        };
        next.would_change = next != current || (request.view.is_some() && self.table.expanded);
        // A launch override can match the live request but differ from disk.
        // Dry runs only need to read the file when the live state matches.
        if request.persists() && (!request.dry_run || !next.would_change) {
            next.would_change |= configure(&request)?;
        }
        if request.dry_run {
            next.dry_run = true;
            return Ok(next);
        }
        // Ignore already saved choices when merging later GUI changes on exit.
        if let Some(initial) = self.preferences.as_mut() {
            initial.apply_settings(&request);
        }
        if let Some(v) = request.view {
            self.set_dashboard(v == View::Swarm);
        }
        if next.interval_ms != current.interval_ms {
            self.schedule.millis = next.interval_ms;
            self.monitor.change(self.schedule);
        }
        if next.recording != current.recording {
            self.recorder.set(next.recording);
            self.confirm_clear = false;
        }
        self.swarm.background = next.monitor == Monitor::Always;
        if let Some(theme) = target {
            if !self.theme.same(&theme) {
                self.theme = theme;
                self.theme_picker = None;
            }
            self.theme_error = None;
        }
        self.swarm.local_containers = next.local_containers;
        self.set_advisor(ctx, advisor);
        self.byte.panel_open = next.byte;
        next.changed = next.would_change;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::Mode;

    #[test]
    fn showing_the_guide_requires_opt_in_and_hiding_it_keeps_analysis() {
        let (ctx, mut app) = crate::ui::tests::fixture();
        let request = |advisor, byte| Request {
            settings: Operation::Configure,
            advisor,
            byte,
            ..Default::default()
        };
        assert_eq!(app.current_settings().advisor, Some(false));
        assert!(
            app.update_settings(&ctx, request(None, Some(true)), |_| unreachable!())
                .is_err()
        );
        for (advisor, byte, on, visible) in [
            (Some(true), None, true, true),
            (None, Some(false), true, false),
            (Some(true), None, true, false),
            (None, Some(true), true, true),
            (Some(false), None, false, false),
            (Some(true), Some(false), true, false),
        ] {
            let result = app
                .update_settings(&ctx, request(advisor, byte), |edit| {
                    assert_eq!(edit.byte, byte);
                    Ok(true)
                })
                .unwrap();
            assert_eq!((result.advisor, result.byte), (Some(on), visible));
            assert_eq!((app.monitor.advising(), app.byte.panel_open), (on, visible));
        }
    }

    #[test]
    fn repeating_advisor_on_keeps_a_temporary_dashboard_override_out_of_preferences() {
        for view in ["dashboard", "groups"] {
            let (ctx, mut app) = crate::ui::tests::launch_fixture(true, view);
            let mut saved = Preferences {
                advisor: true,
                byte: true,
                ..Default::default()
            };
            let (active, visible) = saved.advisor_at_launch(view);
            app.monitor.set_advisor(active);
            app.byte.panel_open = visible;
            let request = Request {
                settings: Operation::Configure,
                advisor: Some(true),
                ..Default::default()
            };
            let result = app
                .update_settings(&ctx, request, |edit| Ok(saved.apply_settings(edit)))
                .unwrap();
            assert!(!result.changed && !result.byte);
            assert_eq!(saved.advisor_at_launch(""), (true, true));
        }
    }

    #[test]
    fn preview_and_apply_agree_when_the_guide_is_a_launch_override() {
        for view in ["byte", "patterns", "swarm-byte"] {
            let (ctx, mut app) = crate::ui::tests::launch_fixture(true, view);
            let mut saved = Preferences::default();
            assert!(app.monitor.advising() && app.byte.panel_open);
            assert!(!super::super::saves_view_preferences(view));
            for (dry_run, expect_change, persisted) in [
                (true, true, false),
                (false, true, true),
                (true, false, true),
            ] {
                let request = Request {
                    settings: Operation::Configure,
                    advisor: Some(true),
                    dry_run,
                    ..Default::default()
                };
                let result = app
                    .update_settings(&ctx, request, |edit| {
                        assert_eq!(edit.dry_run, dry_run);
                        Ok(if edit.dry_run {
                            saved.clone().apply_settings(edit)
                        } else {
                            saved.apply_settings(edit)
                        })
                    })
                    .unwrap();
                assert_eq!(result.would_change, expect_change);
                assert_eq!(result.changed, expect_change && !dry_run);
                assert_eq!((saved.advisor, saved.byte), (persisted, persisted));
            }
        }
    }

    #[test]
    fn settings_are_atomic_and_preview_does_not_connect_or_save() {
        let (ctx, mut app) = crate::ui::tests::fixture();
        app.schedule.paused = true;
        let before = app.current_settings();
        assert!(!before.byte);
        let mut request = Request {
            settings: Operation::Configure,
            theme: Some(crate::ui::Skin::MacOS.into()),
            interval_ms: Some(5000),
            view: Some(View::Swarm),
            monitor: Some(Monitor::Always),
            recording: Some(Mode::Processes),
            advisor: Some(true),
            byte: Some(true),
            local_containers: Some(true),
            dry_run: true,
        };
        let result = app
            .update_settings(&ctx, request, |_| panic!("preview must be read-only"))
            .unwrap();
        assert!(result.would_change && !result.changed && result.paused && result.local_containers);
        assert_eq!(result.theme, Some(crate::ui::Skin::MacOS.into()));
        assert_eq!(app.current_settings(), before);
        request.dry_run = false;
        assert!(app.update_settings(&ctx, request, |_| Err("busy")).is_err());
        assert_eq!(app.current_settings(), before);
        let result = app.update_settings(&ctx, request, |_| Ok(true)).unwrap();
        assert!(result.changed && result.paused && result.byte);
        assert_eq!(app.theme.key, crate::ui::Skin::MacOS.into());
        assert_eq!(app.current_settings().view, View::Swarm);
        assert_eq!(app.schedule.millis, 5000);
        assert!(app.swarm.background && app.swarm.local_containers);
        assert_eq!(app.recorder.mode, Mode::Processes);
        assert!(
            !app.update_settings(&ctx, request, |_| Ok(false))
                .unwrap()
                .changed
        );
        let back = Request {
            settings: Operation::Configure,
            view: Some(View::ThisMac),
            ..Default::default()
        };
        app.dialog = Some(super::super::Dialog::Settings);
        assert!(app.update_settings(&ctx, back, |_| unreachable!()).is_err());
        app.dialog = None;
        let r = app.update_settings(&ctx, back, |_| unreachable!()).unwrap();
        assert_eq!(r.view, View::ThisMac);
        assert_eq!(r.interval_ms, 5000);
        assert!(r.paused);
    }
}
