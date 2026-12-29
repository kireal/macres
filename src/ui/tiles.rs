//! The local dashboard stores instrument identities and relative sizes only.
//! Hidden tiles keep their position and size until restored.
use super::{Instrument, detail::action, glyph::Glyph, style::*};
use eframe::egui::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    fn label(self) -> &'static str {
        match self {
            Self::Small => "S",
            Self::Medium => "M",
            Self::Large => "L",
        }
    }

    fn weight(self) -> f32 {
        match self {
            Self::Small => 6.,
            Self::Medium => 9.,
            Self::Large => 14.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Tile {
    kind: Instrument,
    size: Size,
    visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Tiles([Tile; Instrument::ALL.len()]);

impl Default for Tiles {
    fn default() -> Self {
        Self(Instrument::ALL.map(|kind| Tile {
            kind,
            size: match kind {
                Instrument::Cpu | Instrument::Power => Size::Large,
                _ => Size::Medium,
            },
            visible: true,
        }))
    }
}

impl Instrument {
    fn key(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
            Self::Memory => "memory",
            Self::Power => "power",
            Self::Network => "network",
            Self::Disk => "disk",
        }
    }
}

impl Tiles {
    pub fn encode(self) -> String {
        self.0
            .map(|tile| {
                let prefix = if tile.visible { "" } else { "-" };
                format!("{prefix}{}:{}", tile.kind.key(), tile.size.label())
            })
            .join(",")
    }

    pub fn parse(value: &str) -> Option<Self> {
        let mut result = Self::default();
        let mut entries = value.split(',');
        for i in 0..result.0.len() {
            let (key, size) = entries.next()?.split_once(':')?;
            let hidden = key.strip_prefix('-');
            let kind = Instrument::ALL
                .into_iter()
                .find(|k| k.key() == hidden.unwrap_or(key))?;
            if result.0[..i].iter().any(|tile| tile.kind == kind) {
                return None;
            }
            result.0[i] = Tile {
                kind,
                size: Size::ALL.into_iter().find(|s| s.label() == size)?,
                visible: hidden.is_none(),
            };
        }
        entries.next().is_none().then_some(result)
    }

    fn move_to(&mut self, from: usize, to: usize) {
        // Reorder only the visible slots. Restoring a hidden tile should
        // put it back where it was, even after a drag across its position.
        let mut slot = from;
        for distance in 1..=from.abs_diff(to) {
            let next = if from < to {
                from + distance
            } else {
                from - distance
            };
            if self.0[next].visible {
                self.0.swap(slot, next);
                slot = next;
            }
        }
    }

    /// Return unused rows to the list. A lone tile can resize vertically.
    pub fn height(&self, top: f32, bottom: f32, gap: f32) -> f32 {
        let mut shown = self.0.iter().filter(|t| t.visible);
        let Some(first) = shown.next() else {
            return 34.;
        };
        match shown.count() {
            0 => match first.size {
                Size::Small => bottom,
                Size::Medium => top,
                Size::Large => top + bottom * 0.5,
            },
            1 | 2 => top,
            _ => top + gap + bottom,
        }
    }

    // Balance incomplete rows, keeping reading order fixed across resizes.
    // The original 14:9:9 split gives CPU and Power exactly 43.75% each.
    fn cells(&self, area: Rect, top: f32, gap: f32) -> Vec<(usize, Rect)> {
        let shown: Vec<_> = self
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.visible.then_some(i))
            .collect();
        let mut cells = Vec::with_capacity(shown.len());
        let cols = if shown.len() > 3 {
            shown.len().div_ceil(2)
        } else {
            3
        };
        for (n, row) in shown.chunks(cols).enumerate() {
            let band = if shown.len() <= 3 {
                area
            } else if n == 0 {
                area.with_max_y(area.top() + top)
            } else {
                area.with_min_y(area.top() + top + gap)
            };
            let width = area.width() - (row.len() - 1) as f32 * gap;
            let mut x = area.left();
            for (&i, w) in row.iter().zip(self.row_widths(row, width)) {
                cells.push((i, rect(x, band.top(), w, band.height())));
                x += w + gap;
            }
        }
        cells
    }

    // Share width by weight. Reserve narrow tiles first, then redivide
    // the remaining space. Distinct minima keep all sizes selectable
    // even with two large neighbours at the minimum window size.
    fn row_widths(&self, row: &[usize], mut available: f32) -> [f32; 3] {
        let mut total: f32 = row.iter().map(|&i| self.0[i].size.weight()).sum();
        let mut widths = [0.; 3];
        for (size, min) in [(Size::Small, 230.), (Size::Medium, 250.)] {
            for (col, &i) in row.iter().enumerate() {
                if self.0[i].size == size && available * size.weight() < min * total {
                    widths[col] = min;
                    available -= min;
                    total -= size.weight();
                }
            }
        }
        for (col, &i) in row.iter().enumerate() {
            if widths[col] == 0. {
                let weight = self.0[i].size.weight();
                widths[col] = (available * weight / total).round();
                available -= widths[col];
                total -= weight;
            }
        }
        widths
    }

    pub fn panels(
        &self,
        area: Rect,
        top: f32,
        gap: f32,
    ) -> impl Iterator<Item = (Instrument, Rect)> {
        self.cells(area, top, gap)
            .into_iter()
            .map(|(i, r)| (self.0[i].kind, r))
    }
}

pub(super) enum Action {
    Open(Instrument),
    Edit,
}

impl Tiles {
    fn toolbar(&mut self, ui: &Ui, area: Rect) -> bool {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let y = area.top() + 17.;
        let done = action(
            ui,
            rect(area.right() - 91., y - 15., 91., 30.),
            "Done",
            Glyph::Check,
        );
        if action(
            ui,
            rect(area.right() - 194., y - 15., 94., 30.),
            "Reset",
            Glyph::Shrink,
        ) {
            *self = Self::default();
            return false;
        }
        let mut x = area.left();
        if self.0.iter().all(|t| t.visible) {
            left(p, x, y, "Edit Layout", pal.display(22.), pal.bright);
            left(
                p,
                x + 142.,
                y,
                "Drag a tile to move it. Choose S, M or L to resize.",
                sans(14.),
                pal.text,
            );
        } else {
            left(p, x, y, "Add", sans(14.), pal.text);
            x += 40.;
            for tile in self.0.iter_mut().filter(|t| !t.visible) {
                let (title, glyph, _) = tile.kind.style(pal);
                let w = p.layout_no_wrap(title.into(), sans(14.), pal.text).size().x + 48.;
                if action(ui, rect(x, y - 15., w, 30.), title, glyph) {
                    tile.visible = true;
                }
                x += w + 6.;
            }
        }
        done
    }

    /// Controls replace the graphs while editing, leaving the list in place.
    pub fn edit(&mut self, ui: &Ui, area: Rect, top: f32, gap: f32) -> bool {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let bar = 34. + gap;
        let cells = self.cells(area.with_min_y(area.top() + bar), top - bar, gap);
        let mut dragging = None;
        let mut movement = None;
        for (slot, &(i, r)) in cells.iter().enumerate() {
            let tile = &mut self.0[i];
            let drag = tile.card(ui, r);
            let held = drag.dragged_by(PointerButton::Primary);
            if held || drag.drag_stopped_by(PointerButton::Primary) {
                dragging = Some((i, held));
            }
            let id = tile.kind.key();
            let mid = r.center().x;
            let y = r.center().y + 19.;
            for (step, icon, hint) in [
                (-1, Glyph::ArrowLeft, "Move earlier"),
                (1, Glyph::ArrowRight, "Move later"),
            ] {
                if let Some(&(to, _)) = slot.checked_add_signed(step).and_then(|n| cells.get(n))
                    && button(
                        ui,
                        rect(mid + step as f32 * 86. - 14., y - 14., 28., 28.),
                        &format!("{hint}-{id}"),
                        icon,
                        false,
                        hint,
                    )
                {
                    movement = Some((i, to));
                }
            }
        }
        if let Some((from, held)) = dragging
            && let Some(pos) = ui.ctx().pointer_interact_pos()
        {
            if held {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                let (title, glyph, ink) = self.0[from].kind.style(pal);
                let x = (pos.x + 12.).min(area.right() - 132.);
                let tag = rect(x, pos.y + 12., 132., 33.);
                let p = ui
                    .ctx()
                    .layer_painter(LayerId::new(Order::Tooltip, Id::unique("tile-drag")));
                field(&p, tag, ink, pal.raised);
                glyph.paint(&p, pos2(tag.left() + 17., tag.center().y), 17., ink);
                left(
                    &p,
                    tag.left() + 33.,
                    tag.center().y,
                    title,
                    sans(14.),
                    pal.bright,
                );
            }
            if let Some(&(to, r)) = cells.iter().find(|(_, r)| r.contains(pos))
                && from != to
            {
                if held {
                    let x = if from < to { r.right() } else { r.left() };
                    fill(p, rect(x - 2., r.top(), 4., r.height()), pal.accent);
                } else {
                    movement = Some((from, to));
                }
            }
        }
        if let Some((from, to)) = movement {
            self.move_to(from, to);
        }
        // Apply restores and resets after painting the old geometry. The
        // number of rows (and the space for the list) can change next frame.
        self.toolbar(ui, area)
    }
}

impl Tile {
    fn card(&mut self, ui: &Ui, r: Rect) -> Response {
        let pal = palette(ui.ctx());
        let p = ui.painter();
        let (title, glyph, ink) = self.kind.style(pal);
        let id = self.kind.key();
        let drag = ui
            .interact(r, ui.scope_id().with(("move-tile", id)), Sense::drag())
            .on_hover_cursor(CursorIcon::Grab);
        let held = drag.dragged_by(PointerButton::Primary);
        let edge = if held || drag.hovered() {
            ink
        } else {
            pal.edge
        };
        panel(p, r, edge, if held { pal.raised } else { pal.panel });
        let mid = r.center().x;
        let y = r.center().y - 18.;
        for dx in [12., 17.] {
            for dy in [-5., 0., 5.] {
                fill(p, rect(r.left() + dx, y + dy - 1., 2., 2.), pal.muted);
            }
        }
        let w = p
            .layout_no_wrap(title.into(), pal.display(23.), ink)
            .size()
            .x;
        glyph.paint(p, pos2(mid - w / 2. - 16., y), 23., ink);
        left(p, mid - w / 2. + 5., y, title, pal.display(23.), pal.bright);
        if button(
            ui,
            rect(r.right() - 36., r.top() + 7., 29., 29.),
            &format!("hide-{id}"),
            Glyph::Close,
            false,
            "Remove tile",
        ) {
            self.visible = false;
        }

        let y = y + 37.;
        left(p, mid - 54., y, "Size", sans(13.), pal.text);
        field(p, rect(mid - 22., y - 16., 87., 32.), pal.edge, pal.inset);
        for (n, size) in Size::ALL.into_iter().enumerate() {
            let cell = rect(mid - 20. + n as f32 * 28., y - 14., 27., 28.);
            if choice(ui, cell, id, size.label(), self.size == size) {
                self.size = size;
            }
        }
        drag
    }
}

#[cfg(test)]
mod tests;
