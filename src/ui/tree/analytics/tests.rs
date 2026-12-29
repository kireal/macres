use super::*;
use crate::process::tree::{Launcher, Part};

fn sample(reported: bool) -> (Machine, BTreeMap<groups::Id, groups::Branches>) {
    let mut tasks: Vec<Task> = serde_json::from_value(serde_json::json!([
        {"name":"claude", "pid":1,"ppid":0,"start_ticks":1,"cpu_pct":5,"memory_bytes":250},
        {"name":"pytest", "pid":2,"ppid":1,"start_ticks":2,"cpu_pct":25,"memory_bytes":500},
        {"name":"cargo", "pid":3,"ppid":1,"start_ticks":3,"cpu_pct":50,"memory_bytes":1000}
    ]))
    .unwrap();
    if reported {
        tasks[2].launcher = Some(Launcher {
            agent: "Claude".into(),
            session: "run-9".into(),
        });
        tasks[2].task_label = Some("Compile".into());
    }
    let mut m = Machine::new(Source::Peer(11));
    m.title = "Linux".into();
    m.capacity = Some(8.);
    m.contributes = true;
    let forest = Arc::new(Forest::new(tasks, false));
    let mut groups = BTreeMap::new();
    for (origin, forest) in forest.by_launcher(&Default::default()) {
        let source = (!matches!(origin, Origin::Reported(_))).then_some(m.id.clone());
        let mut branches = groups::Branches::default();
        branches.parts.push(Part {
            machine: 0,
            forest,
            active: true,
            factor: Some(0.08),
        });
        if reported {
            branches.missing.insert(Some("Compile".into()));
        }
        groups.insert((origin, source), branches);
    }
    m.forest = Some(forest);
    (m, groups)
}

#[test]
fn reporting_a_sibling_keeps_the_open_command_and_marks_only_the_affected_task_partial() {
    let mut view = View::default();
    let (m, groups) = sample(false);
    view.refresh(groups, &[m], "", Order::Cpu, None);
    assert_eq!(view.count(), 2);
    assert_eq!(view.rows.len(), 3);
    let test = view.rows.iter().find(|r| r.title == "Test").unwrap();
    let initial = test.run.clone();
    view.open = Some(test.id.clone());
    for reported in [true, false] {
        let (m, groups) = sample(reported);
        view.refresh(groups, &[m], "", Order::Cpu, None);
        let test = view
            .rows
            .iter()
            .find(|r| Some(&r.id) == view.open.as_ref())
            .unwrap();
        assert!(!test.partial);
        assert_eq!(test.title, "Test");
        assert_eq!(test.run != initial, reported);
        assert_eq!(view.partial, reported);
        assert_eq!(view.unavailable, 0);
        if reported {
            assert!(
                view.rows
                    .iter()
                    .find(|r| r.title == "Compile")
                    .unwrap()
                    .partial
            );
        }
        assert_eq!(view.total.memory, 1750);
        assert_eq!(view.total.count, 3);
    }
}

#[test]
fn a_disconnected_host_loses_its_charges_and_recovers_on_the_next_live_tree() {
    let mut view = View::default();
    let (mut m, groups) = sample(false);
    view.refresh(groups, std::slice::from_ref(&m), "", Order::Cpu, None);
    m.contributes = false;
    m.forest = None;
    view.refresh(BTreeMap::new(), &[m], "", Order::Cpu, None);
    assert_eq!(
        (view.count(), view.total.memory, view.lost_hosts),
        (0, 0, 1)
    );
    assert!(view.partial);
    let (m, groups) = sample(false);
    view.refresh(groups, &[m], "", Order::Cpu, None);
    assert_eq!(
        (view.count(), view.total.memory, view.lost_hosts),
        (2, 1750, 0)
    );
    assert!(!view.partial);
}
