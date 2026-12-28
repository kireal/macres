//! A short ranking of resource consumers. The grouping here is a display
//! category only. It cannot connect SSH branches or change task attribution.
use super::*;
use crate::process::tree::{Launcher, Origin, Run, Totals as Cost};
use std::collections::{BTreeMap, BTreeSet, HashSet};

mod draw;

const LIMIT: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
enum Owner {
    Run(Launcher),
    App(String),
    Ssh,
}

impl Owner {
    fn title(&self) -> String {
        match self {
            Self::Run(run) => format!("{}  ·  {}", run.agent, run.session),
            Self::App(app) => app.clone(),
            Self::Ssh => "SSH sessions".into(),
        }
    }
}

#[derive(Default)]
struct Costs {
    total: Cost,
    // The detail of a group is a breakdown by host and activity. Multiple
    // commands with the same display label remain separate in Tasks.
    details: BTreeMap<(usize, String), Cost>,
    partial: bool,
}

impl Costs {
    fn add(&mut self, host: usize, activity: &str, t: Cost, partial: bool) {
        self.total.add(t);
        self.details
            .entry((host, activity.to_owned()))
            .or_default()
            .add(t);
        self.partial |= partial;
    }
}

struct Row {
    id: Owner,
    title: String,
    location: String,
    costs: Costs,
    score: f32,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Sort {
    #[default]
    Combined,
    Cpu,
    Ram,
}

#[derive(Default)]
pub(super) struct View {
    rows: Vec<Row>,
    total: Cost,
    partial: bool,
    sort: Sort,
    open: Option<Owner>,
    all: bool,
    details_expanded: bool,
    query: String,
    reset: bool,
    pub inspect: bool,
    pub expected_hosts: Option<usize>,
}

fn share(cpu: bool, t: Cost, total: Cost) -> f32 {
    let (n, d) = if cpu {
        (t.cpu, total.cpu)
    } else {
        (t.memory as f32, total.memory as f32)
    };
    if d > 0. { n / d } else { 0. }
}

fn collect(
    groups: BTreeMap<groups::Id, groups::Branches>,
    machines: &[Machine],
) -> BTreeMap<Owner, Costs> {
    let mut map = BTreeMap::<Owner, Costs>::new();
    let mut claimed = HashSet::new();
    for ((origin, _), group) in groups {
        let mut parts = group.parts;
        let partial =
            !group.missing.is_empty() || parts.iter().any(|p| !p.active || p.forest.partial);
        parts.retain(|p| p.active);
        if parts.is_empty() {
            continue;
        }
        let owner = match &origin {
            Origin::Reported(run) => Owner::Run(run.clone()),
            Origin::Agent(..) => Owner::App(analytics::owner_name(&origin).0.into()),
            Origin::Ssh(_) => Owner::Ssh,
        };
        let costs = map.entry(owner).or_default();
        let run = Run::join(parts);
        for (&machine, n) in run.machine.iter().zip(&run.forest.nodes) {
            claimed.insert((machine, n.task.key()));
        }
        for job in run.assignments(|i| machines[i].capacity.map(|c| c / 100.)) {
            let name = job.label.as_deref().unwrap_or_else(|| {
                if job.background {
                    "App & helpers"
                } else {
                    analytics::activity_name(&job, &origin)
                }
            });
            for (host, t) in job.hosts {
                costs.add(host, name, t, partial);
            }
        }
    }
    // Cover ordinary apps too. Never charge a helper already included in
    // an agent's run a second time via its macOS application bundle.
    for (host, m) in machines.iter().enumerate().filter(|(_, m)| m.contributes) {
        let Some(forest) = &m.forest else {
            continue;
        };
        let factor = m.capacity.map(|c| c / 100.);
        for (i, n) in forest.nodes.iter().enumerate() {
            if claimed.contains(&(host, n.task.key())) {
                continue;
            }
            let app = m
                .apps
                .get(i)
                .and_then(|a| a.as_deref())
                .unwrap_or(&n.task.name);
            let costs = map.entry(Owner::App(app.to_owned())).or_default();
            costs.add(
                host,
                &n.task.name,
                Cost::on_host(n, factor, true),
                forest.partial,
            );
        }
    }
    map
}

impl View {
    pub fn expanded(&self) -> Self {
        Self {
            open: self.open.clone(),
            all: self.all,
            sort: self.sort,
            ..Default::default()
        }
    }

    pub fn refresh(
        &mut self,
        groups: BTreeMap<groups::Id, groups::Branches>,
        machines: &[Machine],
        query: &str,
    ) {
        let changed = self.query != query;
        if changed {
            self.query = query.to_owned();
            self.open = None;
            self.all = false;
            self.details_expanded = false;
        }
        let old = self
            .rows
            .drain(..)
            .map(|r| (r.id, r.score))
            .collect::<BTreeMap<_, _>>();
        self.total = Cost::default();
        self.partial = machines.iter().any(|m| m.contributes && m.forest.is_none())
            || groups
                .values()
                .any(|g| !g.missing.is_empty() || g.parts.iter().any(|p| !p.active));
        for (id, costs) in collect(groups, machines) {
            let title = id.title();
            if !query.is_empty()
                && !title.to_lowercase().contains(query)
                && !costs.details.keys().any(|(i, d)| {
                    d.to_lowercase().contains(query)
                        || machines[*i].title.to_lowercase().contains(query)
                })
            {
                continue;
            }
            let hosts = costs
                .details
                .keys()
                .map(|(i, _)| *i)
                .collect::<BTreeSet<_>>();
            let location = if hosts.len() == 1 {
                machines[*hosts.first().unwrap()].title.clone()
            } else {
                format!("{} hosts", hosts.len())
            };
            self.total.add(costs.total);
            self.partial |= costs.partial;
            self.rows.push(Row {
                id,
                title,
                location,
                costs,
                score: 0.,
            });
        }
        for row in &mut self.rows {
            let impact = share(true, row.costs.total, self.total).max(share(
                false,
                row.costs.total,
                self.total,
            ));
            // Smooth only rank. Missing groups vanish immediately, and values
            // and bar lengths always describe the current observation.
            row.score = if !changed && let Some(prev) = old.get(&row.id) {
                0.6 * prev + 0.4 * impact
            } else {
                impact
            };
        }
        self.sort_rows();
    }

    fn sort_rows(&mut self) {
        self.rows.sort_by(|a, b| {
            let (x, y) = (a.costs.total, b.costs.total);
            match self.sort {
                Sort::Combined => b.score.total_cmp(&a.score),
                Sort::Cpu => y
                    .cpu
                    .total_cmp(&x.cpu)
                    .then_with(|| (y.cpu_count > 0).cmp(&(x.cpu_count > 0))),
                Sort::Ram => y
                    .memory
                    .cmp(&x.memory)
                    .then_with(|| (y.memory_count > 0).cmp(&(x.memory_count > 0))),
            }
            .then_with(|| a.id.cmp(&b.id))
        });
    }

    fn rest(&self, limit: usize) -> Cost {
        let mut rest = Cost::default();
        for row in self.rows.iter().skip(limit) {
            rest.add(row.costs.total);
        }
        rest
    }

    pub fn back(&mut self) -> bool {
        if std::mem::take(&mut self.details_expanded)
            || self.open.take().is_some()
            || std::mem::take(&mut self.all)
        {
            self.reset = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests;
