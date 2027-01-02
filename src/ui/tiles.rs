//! Each dashboard stores instrument identities and relative sizes only.
//! Hidden tiles keep their position and size preset until restored.
mod cards;
mod editor;
mod toolbar;

use super::{
    App, Dashboard, Dialog, Instrument,
    glyph::Glyph,
    split::{Change, Density, Divider},
    style::*,
};
pub(super) use editor::{Editor, Finish};
use egui::*;

const MIN_CHART_WIDTH: f32 = 230.;
const WIDTH_STEP: f32 = 16.;
const CHART_GAP: f32 = 4.;
const MIN_ROW: f32 = 130.;
const MIN_CARD_WIDTH: f32 = 326.;
type Cell = (usize, Rect);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    fn standard(chart: Instrument) -> Self {
        match chart {
            Instrument::Cpu | Instrument::Power => Self::Large,
            _ => Self::Medium,
        }
    }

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
pub(super) struct Tile {
    kind: Kind,
    size: Size,
    visible: bool,
    // Chart widths are relative within a row. The full-height card stores
    // its share of the dashboard in basis points. Zero selects S/M/L.
    pub(super) width: u16,
}

impl Tile {
    fn set_size(&mut self, size: Size) {
        self.size = size;
        self.width = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    Chart(Instrument),
    Processes,
}

impl Kind {
    fn key(self) -> &'static str {
        use Instrument::*;
        match self {
            Self::Chart(Cpu) => "cpu",
            Self::Chart(Gpu) => "gpu",
            Self::Chart(Memory) => "memory",
            Self::Chart(Power) => "power",
            Self::Chart(Network) => "network",
            Self::Chart(Disk) => "disk",
            Self::Processes => "processes",
        }
    }

    fn style(self, pal: &Palette) -> (&'static str, Glyph, Color32) {
        match self {
            Self::Chart(kind) => kind.style(pal),
            Self::Processes => (
                if pal.id.light() {
                    "Processes"
                } else {
                    "PROCESSES"
                },
                Glyph::Task,
                pal.secondary,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tiles {
    Local([Tile; Instrument::ALL.len()]),
    Swarm([Tile; 5]),
}

impl std::ops::Deref for Tiles {
    type Target = [Tile];

    fn deref(&self) -> &[Tile] {
        match self {
            Self::Local(tiles) => tiles,
            Self::Swarm(tiles) => tiles,
        }
    }
}

impl std::ops::DerefMut for Tiles {
    fn deref_mut(&mut self) -> &mut [Tile] {
        match self {
            Self::Local(tiles) => tiles,
            Self::Swarm(tiles) => tiles,
        }
    }
}

impl Default for Tiles {
    fn default() -> Self {
        Self::Local(Instrument::ALL.map(|kind| Tile {
            kind: Kind::Chart(kind),
            size: Size::standard(kind),
            visible: true,
            width: 0,
        }))
    }
}

impl Tiles {
    const SWARM: [Kind; 5] = [
        Kind::Chart(Instrument::Cpu),
        Kind::Chart(Instrument::Memory),
        Kind::Chart(Instrument::Disk),
        Kind::Chart(Instrument::Network),
        Kind::Processes,
    ];

    pub fn swarm() -> Self {
        Self::Swarm(Self::SWARM.map(|kind| Tile {
            kind,
            size: Size::Medium,
            visible: kind != Kind::Processes,
            width: 0,
        }))
    }

    pub fn has_charts(&self) -> bool {
        self.iter()
            .any(|tile| tile.visible && matches!(tile.kind, Kind::Chart(_)))
    }

    fn card(&self) -> Option<usize> {
        self.iter()
            .position(|t| t.kind == Kind::Processes && t.visible)
    }

    pub fn processes(&self) -> bool {
        self.card().is_some()
    }

    fn multiple(&self) -> bool {
        self.iter().filter(|t| t.visible).nth(1).is_some()
    }

    // With just one chart beside Processes, both tiles share one divider.
    fn width_owner(&self, i: usize) -> usize {
        self.card()
            .filter(|_| self.iter().filter(|t| t.visible).count() == 2)
            .unwrap_or(i)
    }

    fn uses(&self, i: usize, size: Size) -> bool {
        self[self.width_owner(i)].width == 0 && self[i].size == size
    }

    fn preset(&mut self, i: usize, size: Size) {
        let owner = self.width_owner(i);
        self[owner].width = 0;
        self[i].size = size;
    }

    pub fn show_processes(&mut self) {
        if let Some(tile) = self.iter_mut().find(|t| t.kind == Kind::Processes) {
            tile.visible = true;
        }
    }

    fn restore_chart_sizes(&mut self) {
        let swarm = matches!(self, Self::Swarm(_));
        for tile in self.iter_mut().filter(|t| t.visible) {
            if let Kind::Chart(chart) = tile.kind {
                tile.set_size(if swarm {
                    Size::Medium
                } else {
                    Size::standard(chart)
                });
            } else {
                tile.width = 0;
            }
        }
    }

    pub fn encode(self) -> String {
        self.iter()
            .map(|tile| {
                let prefix = if tile.visible { "" } else { "-" };
                format!("{prefix}{}:{}", tile.kind.key(), tile.size.label())
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::default().decode(value)
    }

    pub fn parse_swarm(value: &str) -> Option<Self> {
        Self::swarm().decode(value)
    }

    fn decode(self, value: &str) -> Option<Self> {
        let mut result = self;
        let mut entries = value.split(',');
        for i in 0..result.len() {
            let (key, size) = entries.next()?.split_once(':')?;
            let hidden = key.strip_prefix('-');
            let kind = self
                .iter()
                .find(|t| t.kind.key() == hidden.unwrap_or(key))?
                .kind;
            if result[..i].iter().any(|tile| tile.kind == kind)
                || (kind == Kind::Processes && i != 0 && i != result.len() - 1)
            {
                return None;
            }
            result[i] = Tile {
                kind,
                size: Size::ALL.into_iter().find(|s| s.label() == size)?,
                visible: hidden.is_none(),
                width: 0,
            };
        }
        entries.next().is_none().then_some(result)
    }

    fn move_to(&mut self, mut from: usize, to: usize) -> usize {
        if from == to {
            return from;
        }
        // Dock the full-height process card at either edge. Dropping a
        // graph onto the card also moves that graph to the vacated edge.
        if self[from].kind == Kind::Processes || self[to].kind == Kind::Processes {
            let card = self[from].kind == Kind::Processes;
            if self[0].kind == Kind::Processes {
                self.rotate_left(1);
                if card {
                    return self.len() - 1;
                }
                from -= 1;
            } else {
                self.rotate_right(1);
                if card {
                    return 0;
                }
                from += 1;
            }
        }
        // Reorder only the visible slots. Restoring a hidden tile should
        // put it back where it was, even after a drag across its position.
        let mut slot = from;
        for distance in 1..=from.abs_diff(to) {
            let next = if from < to {
                from + distance
            } else {
                from - distance
            };
            if self[next].visible {
                self.swap(slot, next);
                slot = next;
            }
        }
        slot
    }

    /// Return unused rows to the list. A lone tile can resize vertically.
    pub fn height(&self, top: f32, bottom: f32, gap: f32) -> f32 {
        let mut shown = self.iter().filter(|t| t.visible);
        let Some(first) = shown.next() else {
            return 34.;
        };
        if self.processes() {
            let full = top + gap + bottom;
            // Keep the five process rows readable even in the shortest window.
            return if shown.next().is_some() {
                full
            } else {
                match first.size {
                    Size::Small => 300.,
                    Size::Medium => (full * 0.9).round().max(314.),
                    Size::Large => full,
                }
            };
        }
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

    fn chart_id(&self, kind: Kind) -> Id {
        Id::unique(("dashboard-chart", matches!(self, Self::Swarm(_)), kind))
    }

    // Hit-test the original cells on every frame. The preview can have
    // different widths, so using it as the target would make tiles jump.
    fn drag_chart(&mut self, ui: &Ui, area: Rect, top: f32) -> Option<Self> {
        let ctx = ui.ctx();
        let id = ctx.dragged_id().or_else(|| ctx.drag_stopped_id())?;
        let from = self
            .iter()
            .position(|t| t.visible && self.chart_id(t.kind) == id)?;
        let response = ctx.read_response(id)?;
        let held = response.dragged_by(PointerButton::Primary);
        if !held
            && (!response.drag_stopped_by(PointerButton::Primary)
                || ctx.input(|i| i.key_pressed(Key::Escape)))
        {
            return None;
        }
        let pos = ctx.pointer_interact_pos()?;
        let mut view = *self;
        let cells = self.cells(area, top, CHART_GAP);
        let target = cells.iter().find(|&&(i, r)| {
            (i == from || self[i].kind != Kind::Processes)
                && r.expand(CHART_GAP * 0.5).contains(pos)
        });
        if let Some(&(to, _)) = target
            && to != from
        {
            view.move_to(from, to);
            view.retain_widths(*self);
        }
        if held {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            let hint = match target {
                Some(&(to, _)) if to == from => "Drag to move",
                Some(_) => "Drop to move",
                None => "Release to cancel",
            };
            cards::drag_label(ui, pos, self[from].kind, hint);
            Some(view)
        } else {
            *self = view;
            None
        }
    }

    fn shown_charts(&self) -> Vec<usize> {
        self.iter()
            .enumerate()
            .filter_map(|(i, t)| (t.visible && t.kind != Kind::Processes).then_some(i))
            .collect()
    }

    fn columns(&self, charts: usize) -> usize {
        if charts == 4 || self.processes() {
            2
        } else {
            3
        }
    }

    // The Processes card is always first or last and spans both rows.
    fn chart_rows<'a>(&self, cells: &'a mut [Cell]) -> std::slice::ChunksMut<'a, Cell> {
        let n = cells.len();
        let charts = match self.card() {
            Some(0) => &mut cells[1..],
            Some(_) => &mut cells[..n - 1],
            None => cells,
        };
        charts.chunks_mut(self.columns(charts.len()))
    }

    // Keep custom proportions only for complete rows with the same charts in
    // the same order. A single preset selection returns its row to S/M/L.
    pub(super) fn retain_widths(&mut self, before: Self) {
        if !self.iter().any(|t| t.width != 0) {
            return;
        }
        let old = before.shown_charts();
        let new = self.shown_charts();
        let mut rows = old.chunks(before.columns(old.len()));
        for tile in self.iter_mut().filter(|t| !t.visible || new.is_empty()) {
            tile.width = 0;
        }
        for row in new.chunks(self.columns(new.len())) {
            let prev = rows.next().unwrap_or_default();
            let same = prev.len() == row.len()
                && prev
                    .iter()
                    .zip(row)
                    .all(|(&a, &b)| before[a].kind == self[b].kind);
            if !same || row.len() < 2 || row.iter().any(|&i| self[i].width == 0) {
                for &i in row {
                    self[i].width = 0;
                }
            }
        }
    }

    // The process card spans both rows. Share the remaining width between
    // graphs, keeping the same two-by-two arrangement when the card is hidden.
    fn cells(&self, area: Rect, top: f32, gap: f32) -> Vec<Cell> {
        let shown = self.shown_charts();
        let mut cells = Vec::with_capacity(self.len());
        let mut charts = area;
        let mut upper = top;
        let cols = self.columns(shown.len());
        if let Some(i) = self.card() {
            if shown.is_empty() {
                return vec![(i, area)];
            }
            let width = area.width() - 2. * gap;
            let card = if self[i].width != 0 {
                let max = Self::card_limit(area.width(), gap, shown.len());
                (area.width() * f32::from(self[i].width) / 10000.).clamp(MIN_CARD_WIDTH, max)
            } else if shown.len() == 1 {
                let bias = self[i].size.weight() - self[shown[0]].size.weight();
                (area.width() - gap) * (0.5 + bias * 0.015)
            } else {
                match self[i].size {
                    Size::Small => (width * 0.27).max(MIN_CARD_WIDTH),
                    Size::Medium => (width * 0.345).max(344.),
                    Size::Large => (width * 0.43).min(width - 504.),
                }
            }
            .round();
            let process = if i == 0 {
                charts.set_left(area.left() + card + gap);
                area.with_max_x(area.left() + card)
            } else {
                charts.set_right(area.right() - card - gap);
                area.with_min_x(area.right() - card)
            };
            cells.push((i, process));
        }
        if matches!(self, Self::Swarm(_)) && shown.len() > cols {
            let split = if shown.len() == 3 {
                match self[shown[2]].size {
                    Size::Small => 0.59,
                    Size::Medium => 0.54,
                    Size::Large => 0.45,
                }
            } else {
                0.54
            };
            let rows = charts.height() - gap;
            upper = (rows * split).round();
            if rows >= 2. * MIN_ROW {
                upper = upper.clamp(MIN_ROW, rows - MIN_ROW);
            }
        }

        // Balance incomplete rows, keeping reading order fixed across resizes.
        // The original 14:9:9 split gives CPU and Power exactly 43.75% each.
        for (n, row) in shown.chunks(cols).enumerate() {
            let band = if shown.len() <= cols {
                charts
            } else if n == 0 {
                charts.with_max_y(charts.top() + upper)
            } else {
                charts.with_min_y(charts.top() + upper + gap)
            };
            let width = charts.width() - (row.len() - 1) as f32 * gap;
            let widths = self.row_widths(row, width);
            let mut x = charts.left();
            for (&i, w) in row.iter().zip(widths) {
                cells.push((i, rect(x, band.top(), w, band.height())));
                x += w + gap;
            }
        }
        cells.sort_unstable_by_key(|&(i, _)| i);
        cells
    }

    // Change two widths using the actual window geometry, including any
    // minimums imposed since the last resize. Only a release saves the drag.
    fn shift(&mut self, row: &mut [Cell], a: usize, b: usize, delta: f32, commit: bool) {
        let (left, right, delta) = if a < b { (a, b, delta) } else { (b, a, -delta) };
        let spare = |n: usize| (row[n].1.width() - MIN_CHART_WIDTH).max(0.);
        let delta = delta.clamp(-spare(left), spare(right));
        if delta == 0. {
            return;
        }
        row[left].1.max.x += delta;
        for (_, r) in &mut row[left + 1..right] {
            *r = r.translate(vec2(delta, 0.));
        }
        row[right].1.min.x += delta;
        if commit {
            for (i, r) in row {
                self[*i].width = r.width().round() as u16;
            }
        }
    }

    fn card_limit(width: f32, gap: f32, charts: usize) -> f32 {
        let reserved = charts.min(2) as f32 * (MIN_CHART_WIDTH + gap);
        (width - reserved).floor().max(MIN_CARD_WIDTH)
    }

    fn card_cell(&self, cells: &[Cell]) -> Option<Cell> {
        let i = self.card()?;
        (cells.len() > 1).then(|| cells[if i == 0 { 0 } else { cells.len() - 1 }])
    }

    fn resize_card(&mut self, width: f32, cells: &[Cell], delta: f32) {
        if let Some((i, card)) = self.card_cell(cells) {
            let max = Self::card_limit(width, CHART_GAP, cells.len() - 1);
            let next = (card.width() + delta).clamp(MIN_CARD_WIDTH, max);
            if next != card.width() {
                self[i].width = (next / width * 10000.).round() as u16;
            }
        }
    }

    fn chart_cells(&mut self, ui: &Ui, area: Rect, top: f32) -> Vec<Cell> {
        let mut cells = self.cells(area, top, CHART_GAP);
        if let Some((i, _)) = self.card_cell(&cells)
            && let Some(change) = Divider::Charts(i).change(ui, WIDTH_STEP)
        {
            let mut view = *self;
            match change {
                Change::Reset => self[i].width = 0,
                Change::Move { delta, commit } => {
                    view.resize_card(area.width(), &cells, if i == 0 { delta } else { -delta });
                    if !commit {
                        return view.cells(area, top, CHART_GAP);
                    }
                    *self = view;
                }
            }
            return self.cells(area, top, CHART_GAP);
        }
        'rows: for row in self.chart_rows(&mut cells) {
            for col in 0..row.len() - 1 {
                match Divider::Charts(row[col].0).change(ui, WIDTH_STEP) {
                    Some(Change::Move { delta, commit }) => {
                        self.shift(row, col, col + 1, delta, commit)
                    }
                    Some(Change::Reset) => {
                        for (i, _) in row {
                            self[*i].width = 0;
                        }
                        cells = self.cells(area, top, CHART_GAP);
                    }
                    None => continue,
                }
                break 'rows;
            }
        }
        cells
    }

    // Share width by weight. Reserve narrow tiles first, then redivide
    // the remaining space. Distinct minima keep all sizes selectable
    // even with two large neighbours at the minimum window size.
    fn row_widths(&self, row: &[usize], mut available: f32) -> [f32; 3] {
        if row.len() == 1 {
            // The full-height card can leave just the chart minimum.
            return [available, 0., 0.];
        }
        let custom = row.iter().all(|&i| self[i].width > 0);
        if let [a, b] = row
            && self.processes()
            && !custom
        {
            // Even alongside a large process card, each step must still move
            // the divider. Leave 230 points for each graph's editor controls.
            let travel = (available / 2. - MIN_CHART_WIDTH).min(available * 0.2);
            let bias = (self[*a].size.weight() - self[*b].size.weight()) / 8.;
            let left = (available / 2. + travel * bias).round();
            return [left, available - left, 0.];
        }
        // A drag saves all widths in that row as proportions. Selecting a
        // preset on any one of its tiles returns the row to preset sizing.
        let weight = |i: usize| {
            if custom {
                f32::from(self[i].width)
            } else {
                self[i].size.weight()
            }
        };
        let mut total: f32 = row.iter().map(|&i| weight(i)).sum();
        let mut widths = [0.; 3];
        let mut order = [0, 1, 2];
        let order = &mut order[..row.len()];
        order.sort_unstable_by_key(|&col| weight(row[col]) as u16);
        for &col in order.iter() {
            let i = row[col];
            let min = if !custom && self[i].size == Size::Medium {
                250.
            } else {
                MIN_CHART_WIDTH
            };
            if available * weight(i) < min * total {
                widths[col] = min;
                available -= min;
                total -= weight(i);
            }
        }
        for (col, &i) in row.iter().enumerate() {
            if widths[col] == 0. {
                let weight = weight(i);
                widths[col] = (available * weight / total).round();
                available -= widths[col];
                total -= weight;
            }
        }
        widths
    }

    pub fn panels(&self, area: Rect, top: f32, gap: f32) -> impl Iterator<Item = (Kind, Rect)> {
        self.cells(area, top, gap)
            .into_iter()
            .map(|(i, r)| (self[i].kind, r))
    }
}

impl App {
    pub(super) fn chart_size_button(&mut self, ui: &Ui, speed: Rect) -> Rect {
        if self.table.expanded {
            return speed;
        }
        let (tiles, editor) = self.active_layout();
        let mut layout = editor.as_ref().map_or(*tiles, Editor::layout);
        if !layout.multiple() {
            return speed;
        }
        let sizes = rect(speed.left() - 42., speed.top(), 34., 34.);
        if button(
            ui,
            sizes,
            "chart-sizes",
            Glyph::ChartSizes,
            false,
            "Restore default chart sizes without changing the order or hidden charts",
        ) {
            layout.restore_chart_sizes();
            if let Some(editor) = editor {
                editor.change(editor::Draft {
                    layout,
                    ..editor.draft
                });
            } else {
                *tiles = layout;
            }
        }
        sizes
    }

    pub(super) fn show_tiles(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        top: f32,
        bottom: f32,
        gap: f32,
    ) -> (Rect, Density, bool) {
        let swarm = self.swarm_dashboard();
        let (layout, editor) = self.active_layout();
        let tiles = *layout;
        if let Some(mut draft) = editor.take() {
            let mut preview = self.dashboard();
            if swarm {
                preview.history = self.swarm.combined_history();
            }
            let (height, finish) = draft.show(ui, &preview, area, top, bottom, gap);
            *self.active_layout().1 = Some(draft);
            if let Some(finish) = finish {
                self.finish_layout(finish);
            }
            let list = area.with_min_y(area.top() + height + gap);
            return (list, Density::new(list.height()), false);
        }
        let normal = tiles.height(top, bottom, gap);
        let count = tiles.iter().filter(|t| t.visible).count();
        let split = count > 0;
        let gap = if split { CHART_GAP } else { gap };
        let available = area.height() - gap;
        let density = Density::new(available - normal);
        let (height, top, resizable) = if split {
            let two_rows = count > 3;
            let min = if tiles.processes() {
                300. // Keep all five process rows readable.
            } else if two_rows {
                2. * MIN_ROW + CHART_GAP
            } else {
                MIN_ROW
            };
            let (height, resizable) = self.list_split(ui, available, normal, min, density);
            let top = if two_rows {
                let rows = height - CHART_GAP;
                (rows * top / (top + bottom))
                    .round()
                    .clamp(MIN_ROW, rows - MIN_ROW)
            } else {
                height
            };
            (height, top, resizable)
        } else {
            (normal, top, false)
        };
        let r = area.with_max_y(area.top() + height);
        if count == 0
            && super::detail::action(
                ui,
                r.with_max_x(r.left() + 136.),
                "Edit Layout",
                Glyph::Edit,
            )
        {
            self.edit_layout();
        }
        self.show_charts(ui, r, top, swarm);
        (area.with_min_y(r.bottom() + gap), density, resizable)
    }

    fn show_charts(&mut self, ui: &mut Ui, r: Rect, top: f32, swarm: bool) {
        let interactive =
            self.dialog.is_none() && self.capture.is_none() && !Popup::is_any_open(ui.ctx());
        let (layout, _) = self.active_layout();
        // Swarm charts have no detail action, so keep them out of the tab order.
        let mut sense = if interactive && !swarm {
            Sense::click()
        } else {
            Sense::hover()
        };
        let mut preview = if interactive && layout.multiple() {
            sense |= Sense::CLICK | Sense::DRAG;
            layout.drag_chart(ui, r, top)
        } else {
            None
        };
        let tiles = preview.as_mut().unwrap_or(layout);
        let mut cells = if interactive {
            tiles.chart_cells(ui, r, top)
        } else {
            tiles.cells(r, top, CHART_GAP)
        };
        let tiles = *tiles;
        for &(i, panel) in &cells {
            let kind = tiles[i].kind;
            match kind {
                Kind::Processes => {
                    if sense.senses_drag() {
                        // Leave the card's tabs, expand button and rows clickable.
                        let title = Rect::from_min_size(panel.min, vec2(110., 42.));
                        ui.interact(title, tiles.chart_id(kind), sense)
                            .on_hover_cursor(CursorIcon::Grab);
                    }
                    self.swarm_processes(ui, panel);
                }
                Kind::Chart(chart) => {
                    let response = ui.interact(panel, tiles.chart_id(kind), sense);
                    if response.hovered() && !response.dragged() && sense.senses_click() {
                        ui.ctx().set_cursor_icon(if swarm {
                            CursorIcon::Grab
                        } else {
                            CursorIcon::PointingHand
                        });
                    }
                    if swarm {
                        self.swarm
                            .overview_graph(ui, response, chart, self.window, self.glide);
                    } else if self.dashboard().instrument(ui, chart, response) {
                        self.dialog = Some(Dialog::Instrument(chart));
                    }
                }
            }
            if let Some(editor) = tiles.context_menu(ui, panel, kind) {
                *self.active_layout().1 = Some(editor);
            }
        }
        // Draw last so the border wins over the two draggable chart bodies.
        if interactive {
            if let Some((i, card)) = tiles.card_cell(&cells) {
                let edge = if i == 0 {
                    card
                } else {
                    card.with_max_x(card.left())
                };
                Divider::Charts(i).draw(ui, edge);
            }
            for row in tiles.chart_rows(&mut cells) {
                for &(i, panel) in &row[..row.len() - 1] {
                    Divider::Charts(i).draw(ui, panel);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
