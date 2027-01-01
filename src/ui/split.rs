//! The space between This Mac's graphs and the list is a draggable divider.
use super::{App, Pane, style::*};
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

pub(super) fn id() -> Id {
    Id::unique("dashboard-list-divider")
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
        area: Rect,
        gap: f32,
        normal: f32,
        min: f32,
        density: Density,
    ) -> f32 {
        let list_min = if self.table.pane == Pane::Swarm {
            // This Mac and two remote hosts in the compact host list.
            4. + 42. + 27. + 3. * 38.
        } else {
            Density::TRIM + density.bar + 3. * density.row
        };
        let max = area.height() - gap - list_min;
        if max <= min {
            return normal;
        }
        // Keep the saved adjustment when a smaller window temporarily limits it.
        let initial = (normal - f32::from(self.list_height_delta)).clamp(min, max);
        let mut height = initial;
        let enabled =
            self.dialog.is_none() && self.capture.is_none() && !Popup::is_any_open(ui.ctx());
        // egui resolves input before layout. Handle it first so the next hit
        // target and the painted divider move together, even on release.
        if enabled && let Some(handle) = ui.ctx().read_response(id()) {
            let released = handle.drag_stopped_by(PointerButton::Primary);
            if handle.drag_started_by(PointerButton::Primary)
                && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            {
                ui.data_mut(|d| d.insert_temp(id(), origin.y));
            }
            // Preview from the original press. Escape or a lost drag restores
            // the old size, including when the pointer passed either limit.
            if (handle.dragged_by(PointerButton::Primary) || released)
                && let Some(pos) = ui.ctx().pointer_interact_pos()
                && let Some(start) = ui.data(|d| d.get_temp::<f32>(id()))
            {
                height = (height + (pos.y - start).round()).clamp(min, max);
            }
            let key = |k| {
                handle.has_focus()
                    && !handle.dragged()
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
            };
            let step = if key(Key::ArrowUp) {
                -density.row
            } else if key(Key::ArrowDown) {
                density.row
            } else {
                0.
            };
            if handle.double_clicked() || key(Key::Enter) {
                height = normal;
                self.list_height_delta = 0;
            } else if released || step != 0. {
                if step != 0. {
                    // The arrow moved the divider. Keep focus here for the next step.
                    ui.memory_mut(|m| m.move_focus(FocusDirection::None));
                }
                height = (height + step).clamp(min, max);
                if height != initial {
                    self.list_height_delta = (normal - height).round() as i16;
                }
            }
        }
        let strip = rect(area.left(), area.top() + height, area.width(), gap);
        let hot = enabled && {
            let handle = ui
                .interact(strip, id(), Sense::click_and_drag())
                .on_hover_and_drag_cursor(CursorIcon::ResizeVertical)
                .on_hover_text(
                    "Drag to resize the list or click and use ↑ ↓. Double-click to reset.",
                );
            if handle.clicked_by(PointerButton::Primary) {
                handle.request_focus();
            }
            handle.hovered() || handle.dragged() || handle.has_focus()
        };
        let pal = palette(ui.ctx());
        let y = strip.center().y;
        if hot {
            hline(
                ui.painter(),
                area.left(),
                y,
                area.width(),
                blend(pal.base, pal.accent, 0.6),
            );
        }
        let grip = rect(area.center().x - 28., y - 2., 56., 4.);
        ui.painter()
            .rect_filled(grip, 2., if hot { pal.accent } else { pal.muted });
        height
    }
}
