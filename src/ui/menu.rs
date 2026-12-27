//! Native menu events must wake the view while paused. Cocoa dispatch and
//! egui frames run on the main thread; no raw pointer to App crosses the ABI.
use super::{App, Dialog, Instrument, byte, table};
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
    let ctx = INBOX.with_borrow_mut(|inbox| {
        inbox.commands.push(command);
        inbox.context.clone()
    });
    if let Some(ctx) = ctx {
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

impl App {
    pub(super) fn menu(&mut self, ctx: &Context) {
        let commands = INBOX.with_borrow_mut(|inbox| std::mem::take(&mut inbox.commands));
        for tag in commands {
            if tag == 11 {
                self.toggle_pause();
                continue;
            }
            self.dialog = None;
            ctx.memory_mut(|m| {
                m.surrender_focus(table::search_id());
                m.surrender_focus(byte::input_id());
            });
            match tag {
                0 => self.table.expanded = false,
                1..=6 => self.dialog = Some(Dialog::Instrument(Instrument::ALL[tag as usize - 1])),
                7 => self.table.focus(),
                8 => self.table.expanded = true,
                9 => {
                    if ctx.content_rect().width() >= 1300. && !self.table.expanded {
                        self.byte.enabled = true;
                    } else {
                        self.dialog = Some(Dialog::Guide)
                    }
                    ctx.memory_mut(|m| m.request_focus(byte::input_id()));
                }
                10 => self.dialog = Some(Dialog::Settings),
                12 => self.table.toggle_grouping(),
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
