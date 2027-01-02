//! Live dividers between charts and above the list on both dashboards.
use super::{App, Instrument, Pane, style::*};
use egui::*;

/// Choose the density from the unadjusted layout. Otherwise making the
/// list taller can switch to larger controls and show fewer processes.
#[derive(Clone, Copy)]
pub(super) struct Density {
    pub bar: f32,
    row: f32,
}

impl Density {
    // Two panel edges, the column headers and their separator.
    const TRIM: f32 = 4. + 30. + 1.;

    pub fn new(height: f32) -> Self {
        let bar = if height - 4. < 245. { 42. } else { 52. };
        let row = if height - bar - Self::TRIM < 205. {
            26.
        } else {
            31.
        };
        Self { bar, row }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Divider {
    List,
    Charts(usize),
}

pub(super) enum Change {
    Reset,
    Move { delta: f32, commit: bool },
}

impl Divider {
    pub fn id(self) -> Id {
        match self {
            Self::List => Id::unique("dashboard-list-divider"),
            Self::Charts(i) => Id::unique(("dashboard-chart-divider", i)),
        }
    }

    // egui resolves input before layout. Read it first so the hit target and
    // the painted divider move together, including on the release frame.
    pub fn change(self, ui: &Ui, step: f32) -> Option<Change> {
        let id = self.id();
        let handle = ui.ctx().read_response(id)?;
        let (axis, less, more) = match self {
            Self::List => (1, Key::ArrowUp, Key::ArrowDown),
            Self::Charts(_) => (0, Key::ArrowLeft, Key::ArrowRight),
        };
        let key = |k| {
            handle.has_focus()
                && !handle.dragged()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
        };
        if handle.double_clicked() || key(Key::Enter) {
            return Some(Change::Reset);
        }
        let step = if key(less) {
            -step
        } else if key(more) {
            step
        } else {
            0.
        };
        if step != 0. {
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            return Some(Change::Move {
                delta: step,
                commit: true,
            });
        }
        if handle.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            ui.data_mut(|d| d.insert_temp(id, origin[axis]));
        }
        // Refer to the original press even after dragging past either limit.
        let commit = handle.drag_stopped_by(PointerButton::Primary);
        if commit || handle.dragged_by(PointerButton::Primary) {
            let pos = ui.ctx().pointer_interact_pos()?;
            let start = ui.data_mut(|d| {
                if commit {
                    d.remove_temp::<f32>(id)
                } else {
                    d.get_temp::<f32>(id)
                }
            })?;
            return Some(Change::Move {
                delta: (pos[axis] - start).round(),
                commit,
            });
        }
        None
    }

    pub fn draw(self, ui: &Ui, panel: Rect) {
        // Keep a generous target on either side of the thin panel border.
        let (strip, cursor, tip, size) = match self {
            Self::List => (
                Rect::from_center_size(panel.center_top(), vec2(panel.width(), 12.)),
                CursorIcon::ResizeVertical,
                "Drag to resize the list or click and use ↑ ↓. Double-click to reset.",
                vec2(56., 4.),
            ),
            Self::Charts(_) => (
                Rect::from_center_size(panel.right_center(), vec2(12., panel.height())),
                CursorIcon::ResizeHorizontal,
                "Drag to resize or click and use ← →. Double-click to reset.",
                vec2(3., 34.),
            ),
        };
        let handle = ui
            .interact(strip, self.id(), Sense::click_and_drag())
            .on_hover_and_drag_cursor(cursor)
            .on_hover_text(tip);
        if handle.clicked_by(PointerButton::Primary) {
            handle.request_focus();
        }
        if !grip_visible(&handle) {
            return;
        }
        let pal = palette(ui.ctx());
        let line = match self {
            Self::List => rect(panel.left() + 14., panel.top(), panel.width() - 28., 1.),
            Self::Charts(_) => rect(
                panel.right() - 1.,
                panel.top() + 14.,
                1.,
                panel.height() - 28.,
            ),
        };
        fill(ui.painter(), line, blend(pal.base, pal.accent, 0.6));
        ui.painter()
            .rect_filled(Rect::from_center_size(strip.center(), size), 2., pal.accent);
    }
}

pub(super) fn grip_visible(handle: &Response) -> bool {
    // egui keeps the last interaction position for one frame after pointer exit.
    if handle.dragged() || handle.hover_pos().is_some() {
        return true;
    }
    if !handle.has_focus() {
        return false;
    }
    // Keyboard steps move the border away from a stationary pointer.
    if handle.ctx.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, Event::PointerMoved(_) | Event::PointerGone))
    }) {
        handle.surrender_focus();
        return false;
    }
    true
}

pub(super) fn cancel(ctx: &Context) -> bool {
    if !ctx.input(|i| i.key_pressed(Key::Escape)) {
        return false;
    }
    let mut dividers =
        std::iter::once(Divider::List).chain((0..Instrument::ALL.len()).map(Divider::Charts));
    let stopped = ctx.drag_stopped_id();
    if let Some(id) = dividers.find_map(|d| {
        let id = d.id();
        stopped
            .map_or_else(|| ctx.memory(|m| m.had_focus_last_frame(id)), |s| s == id)
            .then_some(id)
    }) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        ctx.data_mut(|d| d.remove::<f32>(id));
        return true;
    }
    false
}

/// Keep the same first row as the height of each row changes.
#[derive(Default)]
pub(super) struct RowScroll {
    pub top: f32,
    visible: usize,
}

impl RowScroll {
    pub fn area(
        &mut self,
        body: Rect,
        density: Density,
        count: usize,
        reveal: Option<std::ops::RangeInclusive<usize>>,
    ) -> (ScrollArea, f32) {
        let visible = (body.height() / density.row).round().max(1.) as usize;
        let height = body.height() / visible as f32;
        if let Some(rows) = reveal {
            let min = (rows.end() + 1).saturating_sub(visible);
            self.top = self.top.clamp(min as f32, (*rows.start()).max(min) as f32);
        }
        // At the bottom, reveal earlier rows in the same frame as expansion.
        // Leave ordinary trackpad overscroll to egui.
        if visible > self.visible {
            self.top = self.top.min(count.saturating_sub(visible) as f32);
        }
        self.visible = visible;
        let scroll = ScrollArea::vertical()
            .auto_shrink([false, false])
            .animated(false)
            .vertical_scroll_offset(self.top * height);
        (scroll, height)
    }
}

impl App {
    pub(super) fn list_split(
        &mut self,
        ui: &Ui,
        available: f32,
        normal: f32,
        min: f32,
        density: Density,
    ) -> (f32, bool) {
        let list_min = if self.table.pane == Pane::Swarm {
            // This Mac and two remote hosts in the compact host list.
            4. + 42. + 27. + 3. * 38.
        } else {
            Density::TRIM + density.bar + 3. * density.row
        };
        let max = available - list_min;
        if max <= min {
            return (normal, false);
        }
        // Keep the saved adjustment when a smaller window temporarily limits it.
        let saved = if self.swarm_dashboard() {
            &mut self.swarm_list_height_delta
        } else {
            &mut self.list_height_delta
        };
        let initial = (normal - f32::from(*saved)).clamp(min, max);
        let mut height = initial;
        let enabled =
            self.dialog.is_none() && self.capture.is_none() && !Popup::is_any_open(ui.ctx());
        if enabled && let Some(change) = Divider::List.change(ui, density.row) {
            match change {
                Change::Reset => {
                    height = normal.clamp(min, max);
                    *saved = 0;
                }
                Change::Move { delta, commit } => {
                    height = (initial + delta).clamp(min, max);
                    if commit && height != initial {
                        *saved = (normal - height).round() as i16;
                    }
                }
            }
        }
        (height, enabled)
    }
}
