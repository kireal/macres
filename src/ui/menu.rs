//! Native menu events must wake the view while paused. Cocoa dispatch and
//! egui frames run on the main thread; no raw pointer to App crosses the ABI.
use super::{App, Dialog, Instrument, Pane, byte, containers, swarm, table};
use eframe::egui::Context;
use std::cell::RefCell;

#[derive(Default)]
struct Inbox {
    context: Option<Context>,
    commands: Vec<u32>,
}
thread_local! {
    static INBOX:RefCell<Inbox>=RefCell::default();
}
extern "C" fn dispatch(command: u32) {
    INBOX.with_borrow_mut(|inbox| inbox.commands.push(command));
    wake();
}

pub(super) extern "C" fn wake() {
    if let Some(ctx) = INBOX.with_borrow(|inbox| inbox.context.clone()) {
        ctx.request_repaint();
    }
}

pub(super) fn install(ctx: &Context) {
    unsafe extern "C" {
        fn mr_menu(callback: extern "C" fn(u32));
    }
    INBOX.with_borrow_mut(|inbox| inbox.context = Some(ctx.clone()));
    // SAFETY: the callback is a static function. Called after winit creates
    // the application menu on the main thread.
    unsafe { mr_menu(dispatch) }
}

pub(super) fn guide(name: &str) {
    // No native menu on snapshot or headless test threads.
    if !INBOX.with_borrow(|inbox| inbox.context.is_some()) {
        return;
    }
    unsafe extern "C" {
        fn mr_guide_name(name: *const std::ffi::c_char);
    }
    let name = std::ffi::CString::new(name).expect("validated guide name");
    // SAFETY: installed on the main thread. AppKit copies the name here.
    unsafe { mr_guide_name(name.as_ptr()) }
}

pub(super) fn advisor(enabled: bool) {
    if INBOX.with_borrow(|inbox| inbox.context.is_some()) {
        unsafe extern "C" {
            fn mr_advisor(enabled: bool);
        }
        // SAFETY: the menu and its items belong to the AppKit main thread.
        unsafe { mr_advisor(enabled) }
    }
}

/// Closing the window leaves recording, SSH and the viewer running.
pub(super) fn hide() {
    unsafe extern "C" {
        fn mr_hide();
    }
    // SAFETY: egui runs its logic on the main thread. AppKit takes no pointer.
    unsafe { mr_hide() }
}

impl App {
    pub(super) fn menu(&mut self, ctx: &Context) {
        let commands = INBOX.with_borrow_mut(|inbox| std::mem::take(&mut inbox.commands));
        for tag in commands {
            if matches!(tag, 9 | 14) && !self.monitor.advising() {
                continue;
            }
            if tag == 11 {
                self.toggle_pause();
                continue;
            }
            if tag == 7
                && let Some(tree) = self.modal_tree_mut()
            {
                tree.focus_search();
                continue;
            }
            self.dialog = None;
            ctx.memory_mut(|m| {
                m.surrender_focus(table::search_id());
                super::tree::surrender(m);
                m.surrender_focus(containers::search_id());
                m.surrender_focus(byte::input_id());
                swarm::surrender(m);
            });
            match tag {
                0 => {
                    self.table.expanded = false;
                    self.table.pane = Pane::Processes;
                }
                1..=6 => self.dialog = Some(Dialog::Instrument(Instrument::ALL[tag as usize - 1])),
                7 => self.focus_filter(),
                8 => {
                    self.local_tree = None;
                    self.table.pane = Pane::Processes;
                    self.table.expanded = true;
                }
                13 => self.table.pane = Pane::Containers,
                15 => self.table.pane = Pane::Swarm,
                16 => self.dialog = Some(Dialog::Report),
                17 => self.edit_layout(),
                9 | 14 => {
                    if ctx.content_rect().width() >= 1300. && !self.table.expanded {
                        self.byte.panel_open = true;
                    } else {
                        self.dialog = Some(Dialog::Guide)
                    }
                    if tag == 14 {
                        self.byte.open_patterns();
                    } else {
                        ctx.memory_mut(|m| m.request_focus(byte::input_id()));
                    }
                }
                10 => self.dialog = Some(Dialog::Settings),
                12 => {
                    self.table.pane = Pane::Processes;
                    self.local_tree = None;
                    self.table.toggle_grouping();
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    #[test]
    fn layout_menu_resumes_an_existing_draft_from_the_full_list() {
        use super::super::tests::{fixture, key, render};
        use eframe::egui::Key;
        let (ctx, mut app) = fixture();
        let size = vec2(1100., 700.);
        app.schedule.paused = true;
        dispatch(17);
        render(&ctx, &mut app, size, vec![]);
        render(&ctx, &mut app, size, vec![key(Key::Delete)]);
        let draft = app.tile_editor.as_ref().unwrap().layout();
        assert_ne!(draft, app.tiles);
        dispatch(8);
        render(&ctx, &mut app, size, vec![]);
        assert!(app.table.expanded);
        dispatch(17);
        render(&ctx, &mut app, size, vec![]);
        assert!(!app.table.expanded && app.schedule.paused);
        assert_eq!(app.tile_editor.as_ref().unwrap().layout(), draft);
        assert_ne!(draft, app.tiles);
    }

    #[test]
    fn menu_opens_the_correct_list_and_patterns_on_both_layouts() {
        let (ctx, mut app) = super::super::tests::advisor_fixture();
        let frame = |app: &mut App, width| {
            let _ = super::super::tests::render(&ctx, app, vec2(width, 800.), vec![]);
        };
        frame(&mut app, 1440.);
        assert!(!app.byte_docked(&ctx));
        dispatch(9);
        frame(&mut app, 1440.);
        assert!(app.byte_docked(&ctx));
        assert!(ctx.memory(|m| m.has_focus(byte::input_id())));
        dispatch(13);
        dispatch(7);
        frame(&mut app, 1440.);
        assert!(app.table.pane == Pane::Containers);
        assert!(ctx.memory(|m| m.has_focus(containers::search_id())));
        dispatch(15);
        frame(&mut app, 1440.);
        assert_eq!(app.table.pane, Pane::Swarm);
        assert!(!ctx.memory(|m| m.has_focus(containers::search_id())));
        dispatch(8);
        frame(&mut app, 1440.);
        assert!(app.table.pane == Pane::Processes && app.table.expanded);
        app.local_tree = Some(super::super::tree::Panel::tasks());
        dispatch(8);
        frame(&mut app, 1440.);
        assert!(app.local_tree.is_none() && app.table.expanded);
        dispatch(14);
        frame(&mut app, 1440.);
        assert_eq!(app.dialog, Some(Dialog::Guide));
        dispatch(0);
        dispatch(14);
        frame(&mut app, 1440.);
        assert!(app.byte.panel_open && app.dialog.is_none());
        frame(&mut app, 1100.);
        dispatch(14);
        frame(&mut app, 1100.);
        assert_eq!(app.dialog, Some(Dialog::Guide));
    }

    #[test]
    fn menu_operates_when_paused_and_finds_byte_on_narrow_screens() {
        let (ctx, mut app) = super::super::tests::fixture();
        let size = vec2(1100., 700.);
        let frame = |app: &mut App| {
            let _ = super::super::tests::render(&ctx, app, size, vec![]);
        };
        frame(&mut app);
        dispatch(11);
        dispatch(2);
        frame(&mut app);
        assert!(app.schedule.paused);
        assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Gpu)));
        // Even an already queued native command cannot opt in.
        dispatch(9);
        dispatch(14);
        frame(&mut app);
        assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Gpu)));
        app.set_advisor(&ctx, true);
        dispatch(9);
        frame(&mut app);
        assert_eq!(app.dialog, Some(Dialog::Guide));
        dispatch(0);
        dispatch(11);
        frame(&mut app);
        assert!(!app.schedule.paused);
        assert_eq!(app.dialog, None);
    }
}
