//! Both dashboard entry points retain the surrounding graphs. Host rows,
//! history and the list's grouping preference are independent of the tree.
use super::*;
use crate::ui::{tabs, tree::rows::headers};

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
        let compact = r.width() < 383.;
        let button_w = if compact { 46. } else { 58. };
        let toggle = rect(r.right() - button_w, y - 13., button_w, 26.);
        let shortcut = |i: f32| toggle.translate(vec2(-i * (button_w + 5.), 0.));
        let Some(mut tree) = self.card_tree.take() else {
            if let Some(idx) = self.swarm.top_processes(ui, area) {
                self.dialog = Some(Dialog::Mac(idx));
            }
            if swarm::pill(
                ui,
                shortcut(2.),
                "Usage",
                Glyph::App,
                VIOLET,
                "See which apps and agent runs use the most CPU and RAM",
            ) {
                self.card_tree = Some(Panel::usage());
            }
            if swarm::pill(
                ui,
                shortcut(1.),
                "Tasks",
                Glyph::Group,
                VIOLET,
                "See tasks, machines and total CPU and RAM  [G]",
            ) {
                self.card_tree = Some(Panel::tasks());
            }
            if swarm::pill(
                ui,
                toggle,
                "Tree",
                Glyph::Tree,
                MINT,
                "Show paths to the busiest Swarm processes  [T]",
            ) {
                self.card_tree = Some(Panel::top());
            }
            return;
        };
        panel(&p, area, EDGE, PANEL);
        let (title, icon) = if tree.is_usage() {
            ("USAGE", Glyph::App)
        } else if tree.is_tasks() {
            ("TASKS", Glyph::Group)
        } else if compact {
            ("TREES", Glyph::Tree)
        } else {
            ("PROCESS TREES", Glyph::Tree)
        };
        icon.paint(&p, pos2(r.left() + 10., y), 20., VIOLET);
        left(&p, r.left() + 28., y, title, pixel(22.), BRIGHT);
        let full = rect(toggle.left() - 33., y - 13., 28., 26.);
        let back = swarm::pill(
            ui,
            toggle,
            "List",
            Glyph::List,
            MINT,
            "Return to top processes  [T]",
        );
        if button(
            ui,
            full,
            "open-full-tree",
            Glyph::Expand,
            false,
            if tree.is_usage() {
                "Open full usage summary"
            } else if tree.is_tasks() {
                "Open task breakdown"
            } else {
                "Open full process trees"
            },
        ) {
            self.tree = Some(Panel {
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
            });
            self.dialog = Some(Dialog::Tree);
        }
        tree.groups.read_board = !self.private && self.capture.is_none();
        tree.groups.all_hosts = true;
        tree.groups.usage.expected_hosts = Some(self.swarm.coverage().1);
        let before = tree.filter.clone();
        let mode = shortcut(1.).translate(vec2(-33., 0.));
        let (name, icon) = if tree.is_tasks() {
            ("Tree", Glyph::Tree)
        } else {
            ("Tasks", Glyph::Group)
        };
        if swarm::pill(
            ui,
            mode,
            name,
            icon,
            CYAN,
            "Switch between task totals and process trees",
        ) {
            tree.set_tasks(!tree.is_tasks());
        }
        let other = shortcut(2.).translate(vec2(-33., 0.));
        let (name, icon) = if tree.is_usage() {
            ("Tasks", Glyph::Group)
        } else {
            ("Usage", Glyph::App)
        };
        if swarm::pill(
            ui,
            other,
            name,
            icon,
            VIOLET,
            "Switch between usage and individual tasks",
        ) {
            let usage = !tree.is_usage();
            tree.set_tasks(true);
            tree.filter.usage = usage;
        }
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
        if !back {
            self.card_tree = Some(tree);
        }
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
