//! Both dashboard entry points retain the surrounding graphs. Host rows,
//! history and the list's grouping preference are independent of the tree.
use super::*;
use crate::ui::{tabs, tree::rows::headers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CardView {
    Usage,
    Tasks,
    Tree,
    List,
}

impl CardView {
    fn current(tree: Option<&Panel>) -> Self {
        match tree {
            None => Self::List,
            Some(t) if t.is_usage() => Self::Usage,
            Some(t) if t.is_tasks() => Self::Tasks,
            Some(_) => Self::Tree,
        }
    }

    // Keep every target stationary, including when no tree sampler is active.
    fn header(self, ui: &Ui, r: Rect) -> (Self, bool) {
        let mut next = self;
        let p = ui.painter();
        let y = r.top() + 14.;
        let (title, icon, hint) = match self {
            Self::Usage => ("ACTIVITY", Glyph::App, "Expand usage"),
            Self::Tasks => ("ACTIVITY", Glyph::App, "Expand tasks"),
            Self::Tree => ("TREES", Glyph::Tree, "Expand process trees"),
            Self::List => ("PROCESSES", Glyph::Task, "Browse all processes by machine"),
        };
        let compact = r.width() < 356.;
        let expand = rect(r.right() - 27., y - 13., 27., 26.);
        let menu_w = if compact { 52. } else { 59. };
        let more = rect(expand.left() - menu_w - 3., y - 13., menu_w, 26.);
        let width = if compact { 48. } else { 61. };
        let tabs = rect(more.left() - 2. * width - 5., y - 14., 2. * width, 28.);
        icon.paint(p, pos2(r.left() + 10., y), 20., VIOLET);
        left(
            p,
            r.left() + 28.,
            y,
            title,
            pixel(if compact { 20. } else { 22. }),
            BRIGHT,
        );
        field(p, tabs, LINE, INSET);
        for (i, view, label, hint) in [
            (
                0.,
                Self::Usage,
                "Usage",
                "Compare apps and agents by CPU and RAM",
            ),
            (1., Self::Tasks, "Tasks", "Compare tasks across machines"),
        ] {
            let cell = rect(tabs.left() + i * width, tabs.top(), width, tabs.height());
            let res = click(ui, cell, ("swarm-view", view));
            let fg = if view == self {
                field(p, cell, rgb(0x63528e), rgb(0x272342));
                VIOLET
            } else if res.hovered() || res.has_focus() {
                fill(p, cell.shrink(1.), RAISED);
                BRIGHT
            } else {
                MUTED
            };
            center(p, cell.center().x, y, label, sans(13.), fg);
            if res.on_hover_text(hint).clicked() {
                next = view;
            }
        }
        let res = click(ui, more, "swarm-more");
        let popup = Popup::menu(&res).gap(4.).width(164.);
        let hot = res.hovered() || res.has_focus() || popup.is_open();
        let fg = if hot {
            BRIGHT
        } else if matches!(self, Self::Tree | Self::List) {
            VIOLET
        } else {
            MUTED
        };
        if hot {
            field(p, more, EDGE, RAISED);
        }
        center(p, more.center().x - 6., y, "More", sans(13.), fg);
        Glyph::GearDown.paint(p, pos2(more.right() - 8., y), 9., fg);
        popup.show(|ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for (view, name, icon) in [
                (Self::Tree, "Process trees", Glyph::Tree),
                (Self::List, "Top processes", Glyph::List),
            ] {
                let (row, _) = ui.allocate_exact_size(vec2(158., 31.), Sense::hover());
                let res = click(ui, row, ("process-view", view));
                let p = ui.painter();
                if res.hovered() || res.has_focus() {
                    fill(p, row, EDGE);
                }
                icon.paint(p, pos2(row.left() + 15., row.center().y), 16., VIOLET);
                left(p, row.left() + 30., row.center().y, name, sans(13.), BRIGHT);
                if view == self {
                    Glyph::Check.paint(p, pos2(row.right() - 13., row.center().y), 13., MINT);
                }
                if res.clicked() {
                    next = view;
                    ui.close();
                }
            }
        });
        let res = click(ui, expand, "open-full-tree");
        let hot = res.hovered() || res.has_focus();
        if hot {
            field(p, expand, EDGE, RAISED);
        }
        Glyph::Expand.paint(p, expand.center(), 15., if hot { BRIGHT } else { MUTED });
        (next, res.on_hover_text(hint).clicked())
    }
}

impl App {
    pub(in crate::ui) fn toggle_tree(&mut self) {
        match self.table.pane {
            Pane::Processes => {
                if self.local_tree.take().is_none() {
                    self.local_tree = Some(Panel::default());
                }
            }
            Pane::Swarm if self.swarm.combined() && !self.table.expanded => {
                if self.card_tree.take().is_none() {
                    self.card_tree = Some(Panel::top());
                }
            }
            Pane::Swarm => self.dialog = Some(Dialog::Tree),
            Pane::Containers => (),
        }
    }

    pub(in crate::ui) fn inline_tree(&mut self, ui: &mut Ui, area: Rect) {
        let mut tree = self.local_tree.take().unwrap_or_default();
        tree.groups.read_board = !self.private && self.capture.is_none();
        let before = tree.filter.clone();
        if !tree.frozen && (tree.machines.is_empty() || !ui.input(|i| i.pointer.primary_down())) {
            tree.observe(vec![self.local_input(ui.ctx())]);
        }
        panel(ui.painter(), area, EDGE, PANEL);
        let inner = area.shrink(2.);
        let h = if inner.height() < 245. { 42. } else { 52. };
        let bar = inner.with_max_y(inner.top() + h);
        let y = bar.center().y;
        let count = tree.machines.first().map_or(0, Machine::count);
        let unit = if bar.width() < 1120. {
            ""
        } else if tree.frozen {
            "frozen"
        } else if self.table.stale {
            "last reading"
        } else {
            "processes"
        };
        let (pane, x) = tabs::show(ui, bar, Pane::Processes, &count.to_string(), unit);
        let full = rect(inner.right() - 47., y - 15., 32., 30.);
        let list = rect(full.left() - 88., y - 15., 80., 30.);
        if button(
            ui,
            full,
            "expand-processes",
            if self.table.expanded {
                Glyph::Shrink
            } else {
                Glyph::Expand
            },
            self.table.expanded,
            "Toggle full process view  [F]",
        ) {
            self.table.expanded = !self.table.expanded;
        }
        let back = swarm::pill(
            ui,
            list,
            "List",
            Glyph::List,
            MINT,
            "Return to the process list  [T]",
        );
        tree.toolbar(
            ui,
            bar.with_min_x(x + 9.).with_max_x(list.left() - 8.),
            true,
        );
        let header = rect(inner.left(), bar.bottom(), inner.width(), 30.);
        let header = if tree.filter.tasks {
            header.with_max_y(header.top())
        } else {
            headers(ui, header, &mut tree.filter.order, tree.filter.grouped);
            header
        };
        if before != tree.filter {
            tree.invalidate();
        }
        tree.list(ui, inner.with_min_y(header.bottom()), LayoutKind::Local);
        self.open_group_detail(&mut tree);
        self.table.pane = pane;
        if !back {
            self.local_tree = Some(tree);
        }
    }

    pub(in crate::ui) fn swarm_processes(&mut self, ui: &mut Ui, area: Rect) {
        let p = ui.painter().clone();
        let r = area.shrink2(vec2(14., 9.));
        let y = r.top() + 14.;
        panel(&p, area, EDGE, PANEL);
        let mode = CardView::current(self.card_tree.as_ref());
        let (next, expand) = mode.header(ui, r);
        if mode != next {
            match next {
                CardView::List => self.card_tree = None,
                CardView::Tree => match &mut self.card_tree {
                    Some(tree) => tree.set_tasks(false),
                    None => self.card_tree = Some(Panel::top()),
                },
                CardView::Usage | CardView::Tasks => {
                    let tree = self.card_tree.get_or_insert_with(Panel::tasks);
                    tree.set_tasks(true);
                    tree.filter.usage = next == CardView::Usage;
                }
            }
            ui.ctx().request_repaint();
        }
        if expand {
            self.tree = Some(
                self.card_tree
                    .as_ref()
                    .map_or_else(Panel::default, |tree| Panel {
                        groups: tree.groups.expanded(),
                        filter: Filter {
                            agents: tree.filter.agents,
                            grouped: tree.filter.grouped,
                            tasks: tree.filter.tasks,
                            usage: tree.filter.usage,
                            order: tree.filter.order,
                            ..Default::default()
                        },
                        ..Default::default()
                    }),
            );
            self.dialog = Some(Dialog::Tree);
        }
        let Some(mut tree) = self.card_tree.take() else {
            if let Some(idx) = self.swarm.top_processes(ui, area) {
                self.dialog = Some(Dialog::Mac(idx));
            }
            return;
        };
        tree.groups.read_board = !self.private && self.capture.is_none();
        tree.groups.all_hosts = true;
        tree.groups.usage.expected_hosts = Some(self.swarm.coverage().1);
        let before = tree.filter.clone();
        let y = y + 30.;
        if !tree.is_tasks() {
            let mut x = r.left();
            for (label, w, top, agents, grouped) in [
                ("Top 5", 49., true, false, false),
                ("Agents", 56., false, true, false),
                ("Groups", 59., false, false, true),
                ("All", 33., false, false, false),
            ] {
                if choice(
                    ui,
                    rect(x, y - 12., w, 24.),
                    "card-filter",
                    label,
                    tree.filter.top == top
                        && tree.filter.agents == agents
                        && tree.filter.grouped == grouped,
                ) {
                    tree.filter.top = top;
                    tree.filter.agents = agents;
                    tree.filter.grouped = grouped;
                }
                x += w + 2.;
            }
            let cpu = right(&p, r.right() - 14., y, "Swarm CPU", sans(12.), MINT);
            ui.interact(cpu, ui.scope_id().with("branch-share"), Sense::hover())
            .on_hover_text("Each branch includes all its children as a share of total Swarm CPU capacity. ~ indicates partial coverage.");
        }
        let (totals, ranked) = self.swarm.tree_ranking();
        if tree.machines.is_empty() || !ui.input(|i| i.pointer.primary_down()) {
            let mut inputs = vec![self.local_input(ui.ctx())];
            self.swarm.tree_inputs(&mut inputs);
            tree.observe(inputs);
            for (host, m) in tree.machines.iter_mut().enumerate() {
                let mut leaders = ranked.iter().filter(|r| r.host == host).map(|r| &r.process);
                if !leaders
                    .clone()
                    .map(|p| (p.pid, &p.name))
                    .eq(m.leaders.iter().map(|(id, s)| (*id, s)))
                {
                    m.leaders = leaders.by_ref().map(|p| (p.pid, p.name.clone())).collect();
                    m.dirty = true;
                }
            }
        }
        if before != tree.filter {
            tree.invalidate();
        }
        let body = r.with_min_y(if tree.is_tasks() { y - 9. } else { y + 17. });
        if let Some((source, key)) = tree.list(ui, body, LayoutKind::Card(&totals)) {
            let mut panel = if tree.filter.grouped {
                Panel::launchers()
            } else {
                Panel::default()
            };
            panel.groups = tree.groups.expanded();
            panel.focus_branch(source, key);
            self.tree = Some(panel);
            self.dialog = Some(Dialog::Tree);
        }
        self.open_group_detail(&mut tree);
        self.card_tree = Some(tree);
    }

    // Small local panes and the Swarm card open the same detail window.
    fn open_group_detail(&mut self, tree: &mut Panel) {
        let usage = std::mem::take(&mut tree.groups.usage.inspect);
        if !usage && !std::mem::take(&mut tree.groups.tasks.inspect) {
            return;
        }
        let mut expanded = if usage {
            Panel::usage()
        } else {
            Panel::tasks()
        };
        expanded.groups = tree.groups.expanded();
        expanded.filter.order = tree.filter.order;
        if usage {
            tree.groups.usage.back();
        }
        if tree.frozen {
            expanded.frozen = true;
            for m in &tree.machines {
                expanded.machines.push(Machine {
                    title: m.title.clone(),
                    host: m.host,
                    capacity: m.capacity,
                    eligible: m.eligible,
                    contributes: m.contributes,
                    forest: m.forest.clone(),
                    apps: m.apps.clone(),
                    observed: m.observed,
                    ..Machine::new(m.id.clone())
                });
            }
        }
        self.tree = Some(expanded);
        self.dialog = Some(Dialog::Tree);
    }
}
