use super::*;
use crate::{
    process::Identity,
    telemetry::host::ProcessSample,
    ui::tests::{click_label, fixture, key, labels, render},
};
use eframe::egui::Key as K;

fn family() -> (Context, App) {
    let (ctx, mut app) = fixture();
    // This fixture already supplies anonymized samples. Never open a real board.
    app.private = true;
    app.sample.host.processes = [
        (51, 1, "claude"),
        (52, 51, "agent"),
        (53, 52, "bash"),
        (54, 53, "data-loader"),
        (55, 1, "browser"),
    ]
    .into_iter()
    .map(|(pid, parent_pid, name)| ProcessSample {
        pid,
        parent_pid,
        started: u64::from(pid),
        name: name.into(),
        cpu_pct: 3.,
        rates_valid: true,
        memory: 1 << 20,
        ..Default::default()
    })
    .collect();
    app.table.update(&mut app.sample.clone(), false);
    (ctx, app)
}

#[test]
fn a_tree_fits_the_local_table_and_restores_the_users_list_grouping() {
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = family();
        app.table.toggle_grouping();
        click_label(&ctx, &mut app, size, "Tree");
        let frame = render(&ctx, &mut app, size, vec![]);
        assert!(!app.can_mirror());
        assert!(labels(&frame).any(|(s, _)| s == "List"));
        let panel = app.local_tree.as_ref().unwrap();
        assert_eq!(
            panel.machines[0]
                .visible
                .iter()
                .map(|r| r.depth)
                .collect::<Vec<_>>(),
            [0, 1, 2, 3, 0]
        );
        render(&ctx, &mut app, size, vec![key(K::F)]);
        assert!(app.table.expanded);
        let frame = render(&ctx, &mut app, size, vec![key(K::G)]);
        let panel = app.local_tree.as_ref().unwrap();
        assert_eq!(panel.groups.items.len(), 1);
        assert!(labels(&frame).any(|(s, _)| s == "Data load"));
        render(&ctx, &mut app, size, vec![key(K::T)]);
        assert!(app.local_tree.is_none() && app.table.grouped && app.can_mirror());
    }
}

#[test]
fn local_tasks_are_reachable_in_the_compact_process_table() {
    let (ctx, mut app) = family();
    let size = vec2(960., 630.);
    click_label(&ctx, &mut app, size, "Tree");
    render(&ctx, &mut app, size, vec![]);
    // The detached test monitor reports STOPPED. Freeze a synthetic live
    // observation so this exercises the compact task rows as well.
    let panel = app.local_tree.as_mut().unwrap();
    panel.machines[0].contributes = true;
    panel.frozen = true;
    click_label(&ctx, &mut app, size, "Tasks");
    let out = render(&ctx, &mut app, size, vec![]);
    assert!(app.local_tree.as_ref().unwrap().is_tasks());
    assert!(labels(&out).any(|(text, _)| text == "Data load"));
    click_label(&ctx, &mut app, size, "Trees");
    assert!(!app.local_tree.as_ref().unwrap().is_tasks());
    click_label(&ctx, &mut app, size, "List");
    assert!(app.local_tree.is_none());
}

#[test]
fn a_frozen_search_does_not_change_the_table_or_trigger_shortcuts() {
    let (ctx, mut app) = family();
    let size = vec2(1760., 930.);
    app.table.expanded = true;
    render(&ctx, &mut app, size, vec![]);
    render(&ctx, &mut app, size, vec![key(K::T)]);
    click_label(&ctx, &mut app, size, "Agent tools");
    assert_eq!(
        app.local_tree.as_ref().unwrap().machines[0].visible.len(),
        4
    );
    click_label(&ctx, &mut app, size, "Freeze");
    app.sample.host.processes.clear();
    app.table.update(&mut app.sample.clone(), false);
    render(
        &ctx,
        &mut app,
        size,
        vec![key(K::Slash), Event::Text("/".into())],
    );
    render(
        &ctx,
        &mut app,
        size,
        vec![key(K::T), key(K::G), Event::Text("load".into())],
    );
    let panel = app.local_tree.as_ref().unwrap();
    assert!(panel.frozen && !panel.filter.agents && !panel.filter.grouped);
    assert_eq!(panel.filter.query, "load");
    assert_eq!(panel.machines[0].visible.len(), 4);
    click_label(&ctx, &mut app, size, "Resume");
    render(&ctx, &mut app, size, vec![]);
    let m = &app.local_tree.as_ref().unwrap().machines[0];
    assert!(m.visible.is_empty());
    assert_eq!(app.table.filter, "");
}

#[test]
fn process_inspector_focus_cannot_follow_a_reused_pid() {
    let (ctx, mut app) = family();
    let size = vec2(1120., 710.);
    app.dialog = Some(Dialog::Process(Identity::Process(54, 54)));
    click_label(&ctx, &mut app, size, "Show tree");
    assert_eq!(app.dialog, Some(Dialog::Tree));
    render(&ctx, &mut app, size, vec![]);
    assert_eq!(app.tree.as_ref().unwrap().machines[0].visible.len(), 4);
    app.sample.host.processes[3].started = 555;
    app.table.update(&mut app.sample.clone(), false);
    let out = render(&ctx, &mut app, size, vec![]);
    assert!(labels(&out).any(|(s, _)| s == "Focused process no longer present"));
    render(&ctx, &mut app, size, vec![key(K::Slash)]);
    assert!(app.tree.as_ref().unwrap().filter.focus.is_none());
}

#[test]
fn private_parent_aliases_reject_newer_parents_and_missing_processes() {
    assert_eq!(
        masked_parents([(50, 0, 10), (40, 50, 12), (60, 50, 5), (70, 3, 18)].into_iter()),
        [0, 100, 0, 0]
    );
}
