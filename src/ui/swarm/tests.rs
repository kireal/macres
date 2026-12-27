//! In-memory exercises. No SSH, preferences or saved machine names.
use super::*;
use crate::ui::{
    App, Dialog,
    tests::{fixture, key, labels, render},
};

fn host(name: &str, label: &str) -> Peer {
    Peer::new(Host::new(name, label).unwrap())
}
fn reading(cpu: f32) -> Reading {
    Reading {
        cpu: Some(cpu),
        memory: Some([6 << 30, 8 << 30]),
        disk: Some([7612, 42]),
        network: Some([741, 0]),
    }
}

#[test]
fn leaving_pausing_and_resuming_cannot_mix_measurements_or_restore_stale_data() {
    let ctx = Context::default();
    let mut v = View::new(false);
    v.peers = vec![host("desk", ""), host("laptop", "")];
    v.sync(&ctx, true, false);
    let now = Instant::now();
    let live = Status::Live(now, reading(42.));
    let late = Status::Live(now - STALE, reading(91.));
    v.peers[0].watch.send_test_status(live);
    v.peers[1].watch.send_test_status(late);
    v.sync(&ctx, true, false);
    assert_eq!(v.peers[0].data(now, false), Some(reading(42.)));
    assert_eq!(v.peers[1].state(now, false).0, "Delayed");
    assert!(v.peers[1].data(now, false).is_none());
    let previous = v.peers[0].watch.clone();
    v.sync(&ctx, true, true);
    previous.send_test_status(late);
    v.sync(&ctx, true, true);
    assert_eq!(v.peers[0].data(now + STALE, true), Some(reading(42.)));
    assert!(v.peers[1].data(now, true).is_none());
    v.sync(&ctx, true, false);
    assert_eq!(v.peers[0].status, Status::Connecting);
    assert_eq!(
        v.peers[0]
            .history
            .series(Metric::Cpu, 60)
            .points
            .last()
            .unwrap()
            .1,
        None
    );
    v.peers[0].watch.send_test_status(live);
    v.sync(&ctx, true, false);
    v.sync(&ctx, false, false);
    assert!(v.peers[0].history.series(Metric::Cpu, 60).points.is_empty());
    v.sync(&ctx, true, true);
    assert_eq!(v.peers[0].data(now, true), None);
}

#[test]
fn switching_views_does_not_restart_a_held_or_declined_connection() {
    let ctx = Context::default();
    let mut v = View::new(false);
    v.peers = vec![host("desk", ""), host("laptop", "")];
    v.sync(&ctx, true, false);
    let denied = Status::Trouble(Failure::Agent, None);
    v.peers[0].watch.send_test_status(denied);
    v.disconnect(1);
    v.sync(&ctx, true, false);
    v.sync(&ctx, true, true);
    assert_eq!(v.peers[0].state(Instant::now(), true).0, "Key locked");
    assert!(v.peers[0].hint(true).contains("agent"));
    v.sync(&ctx, false, false);
    v.sync(&ctx, true, false);
    assert_eq!(v.peers[0].status, denied);
    assert_eq!(v.peers[1].state(Instant::now(), false).0, "Disconnected");
    v.retry(0);
    v.retry(1);
    v.sync(&ctx, true, false);
    assert!(
        v.peers
            .iter()
            .all(|p| !p.held && p.status == Status::Connecting)
    );
}

#[test]
fn this_mac_stays_first_and_missing_values_sort_last_in_both_directions() {
    let mut v = View::new(false);
    v.peers = vec![host("studio", "B"), host("air", "A"), host("lab", "C")];
    let now = Instant::now();
    v.peers[0].status = Status::Live(now, reading(12.));
    v.peers[1].status = Status::Live(now, reading(77.));
    v.rebuild();
    assert_eq!(v.order, [0, 2, 1, 3]);
    v.cycle_sort(false);
    assert_eq!(v.column, list::Column::Cpu);
    v.rebuild();
    assert_eq!(v.order, [0, 2, 1, 3]);
    v.cycle_sort(true);
    v.rebuild();
    assert_eq!(v.order, [0, 1, 2, 3]);
    v.navigate(1);
    v.navigate(1);
    assert_eq!(v.selection(), Some(1));
    v.filter = "AIR".into();
    v.rebuild();
    assert_eq!(v.order, [0, 2]);
    assert_eq!(v.selection(), None);
    v.filter = "missing".into();
    v.rebuild();
    assert_eq!(v.order, [0]);
}

#[test]
fn keyboard_changes_panes_and_never_toggles_swarm_while_typing() {
    let (ctx, mut app) = fixture();
    let size = vec2(1180., 766.);
    let frame = |app: &mut App, events| render(&ctx, app, size, events);
    frame(&mut app, vec![]);
    frame(&mut app, vec![key(Key::M)]);
    assert_eq!(app.table.pane, Pane::Swarm);
    frame(&mut app, vec![key(Key::Slash)]);
    frame(
        &mut app,
        vec![key(Key::M), key(Key::C), Event::Text("mc".into())],
    );
    assert_eq!(app.table.pane, Pane::Swarm);
    assert_eq!(app.swarm.filter, "mc");
    frame(&mut app, vec![key(Key::Escape)]);
    frame(&mut app, vec![]);
    assert!(app.swarm.filter.is_empty());
    frame(&mut app, vec![key(Key::ArrowDown)]);
    frame(&mut app, vec![key(Key::Enter)]);
    assert_eq!(app.dialog, Some(Dialog::Mac(0)));
    frame(&mut app, vec![]);
    frame(&mut app, vec![key(Key::Escape)]);
    frame(&mut app, vec![key(Key::C)]);
    assert_eq!(app.table.pane, Pane::Containers);
    frame(&mut app, vec![key(Key::M)]);
    frame(&mut app, vec![key(Key::M)]);
    assert_eq!(app.table.pane, Pane::Processes);
}

fn click_label(ctx: &Context, app: &mut App, size: Vec2, label: &str) {
    render(ctx, app, size, vec![]);
    render(ctx, app, size, vec![]);
    let out = render(ctx, app, size, vec![]);
    let pos = labels(&out)
        .filter(|(text, _)| *text == label)
        .map(|(_, r)| r.center())
        .last()
        .unwrap_or_else(|| panic!("Missing {label} in {:?}", app.dialog));
    for pressed in [true, false] {
        render(
            ctx,
            app,
            size,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
}

#[test]
fn settings_add_by_enter_open_a_row_and_remove_only_after_confirmation() {
    let (ctx, mut app) = fixture();
    let size = vec2(1180., 766.);
    app.dialog = Some(Dialog::Settings);
    click_label(&ctx, &mut app, size, "Swarm");
    assert_eq!(app.dialog, Some(Dialog::Swarm));
    for _ in 0..3 {
        render(&ctx, &mut app, size, vec![]);
    }
    assert!(ctx.memory(|m| m.has_focus(address_id())));
    render(
        &ctx,
        &mut app,
        size,
        vec![Event::Text("studio.local".into())],
    );
    render(&ctx, &mut app, size, vec![key(Key::Enter)]);
    assert_eq!(app.dialog, None);
    assert_eq!(app.table.pane, Pane::Swarm);
    assert_eq!(
        app.swarm.hosts(),
        vec![Host::new("studio.local", "").unwrap()]
    );
    assert!(!app.swarm.persist);
    click_label(&ctx, &mut app, size, "studio.local");
    assert_eq!(app.dialog, Some(Dialog::Mac(1)));
    click_label(&ctx, &mut app, size, "Edit");
    assert_eq!(app.dialog, Some(Dialog::Swarm));
    click_label(&ctx, &mut app, size, "Remove");
    assert_eq!(app.swarm.peers.len(), 1);
    click_label(&ctx, &mut app, size, "Remove Mac");
    assert!(app.swarm.peers.is_empty());
    click_label(&ctx, &mut app, size, "Open Swarm");
    assert_eq!(app.dialog, None);
}

#[test]
fn small_and_large_windows_keep_the_actions_and_metrics_visible() {
    for size in [
        vec2(960., 630.),
        vec2(1300., 800.),
        vec2(1760., 930.),
        vec2(3440., 1392.),
    ] {
        let (ctx, mut app) = fixture();
        app.table.pane = Pane::Swarm;
        app.byte.enabled = true;
        app.swarm.record_local(&app.sample.host, true);
        app.swarm.peers = (0..config::MAX_HOSTS)
            .map(|n| host(&format!("studio-{n}"), "Long display name with many spaces"))
            .collect();
        for _ in 0..3 {
            render(&ctx, &mut app, size, vec![]);
        }
        let out = render(&ctx, &mut app, size, vec![]);
        for expected in [
            "SWARM",
            "This Mac",
            "Add Mac",
            "Processes",
            "Containers",
            "Machine",
            "CPU",
            "Memory",
            "Disk I/O",
            "Network",
        ] {
            assert!(
                labels(&out).any(|(name, r)| name == expected && r.is_finite()),
                "missing {expected} at {size:?}"
            );
        }
    }
}

#[test]
fn sleep_inclusive_remote_history_cannot_treat_pre_sleep_values_as_recent() {
    let start = Instant::now();
    let mut peer = host("studio", "");
    peer.record(start, Status::Live(start, reading(90.)));
    peer.record(start + Duration::from_secs(1800), Status::Connecting);
    peer.record(
        start + Duration::from_secs(1802),
        Status::Live(start + Duration::from_secs(3), reading(10.)),
    );
    let recent = peer.history.series(Metric::Cpu, 60);
    assert_eq!(recent.stats.count, 1);
    assert_eq!(recent.points.last().unwrap().1, Some(10.));
    assert_eq!(peer.history.series(Metric::Cpu, 3600).stats.count, 2);
}

#[test]
fn a_single_late_ack_holds_the_row_but_does_not_invent_a_graph_value() {
    let mut peer = host("studio", "");
    let at = Instant::now();
    assert!(peer.hint(true).contains("Resume to connect"));
    peer.record(at, Status::Live(at, reading(18.)));
    peer.record(at + Duration::from_secs(4), Status::Measuring);
    assert_eq!(
        peer.data(at + Duration::from_secs(6), false),
        Some(reading(18.))
    );
    assert_eq!(peer.data(at + STALE, false), None);
    assert_eq!(
        peer.history
            .series(Metric::Cpu, 60)
            .points
            .last()
            .unwrap()
            .1,
        None
    );
}

#[test]
fn a_covered_view_drains_every_worker_sample_once_and_drops_disconnected_backlogs() {
    let mut peer = host("studio", "");
    let at = Instant::now();
    for i in 0..60 {
        peer.watch.send_test_status(Status::Live(
            at + Duration::from_secs(i * 2),
            reading(i as f32),
        ));
    }
    peer.receive();
    peer.receive();
    let cpu = peer.history.series(Metric::Cpu, 300);
    assert_eq!(cpu.stats.count, 60);
    assert_eq!(cpu.points.last().unwrap().1, Some(59.));
    let mut view = View::new(false);
    view.peers.push(peer);
    let previous = view.peers[0].watch.clone();
    previous.send_test_status(Status::Measuring);
    view.disconnect(0);
    previous.send_test_status(Status::Live(at, reading(11.)));
    view.retry(0);
    view.peers[0].receive();
    assert!(
        view.peers[0]
            .history
            .series(Metric::Cpu, 300)
            .points
            .is_empty()
    );
}

#[test]
fn a_held_reading_matches_the_row_in_the_machine_dialog_without_filling_chart_gaps() {
    let (ctx, mut app) = fixture();
    let size = vec2(1180., 766.);
    app.table.pane = Pane::Swarm;
    app.swarm.peers = vec![host("studio", "Studio")];
    app.swarm.sync(&ctx, true, false);
    let watch = app.swarm.peers[0].watch.clone();
    watch.send_test_status(Status::Live(Instant::now(), reading(47.5)));
    watch.send_test_status(Status::Measuring);
    app.dialog = Some(Dialog::Mac(1));
    for _ in 0..3 {
        render(&ctx, &mut app, size, vec![]);
    }
    let out = render(&ctx, &mut app, size, vec![]);
    let expected = fmt::percent(Some(47.5));
    let cpu_card = Rect::from_min_max(pos2(150., 180.), pos2(585., 430.));
    assert!(labels(&out).any(|(name, r)| name == expected && cpu_card.contains(r.center())));
    assert!(labels(&out).any(|(name, r)| name == expected && r.center().y > 430.));
    let history = app.swarm.peers[0].history.series(Metric::Cpu, 60);
    assert_eq!(history.points.last().unwrap().1, None);
}

#[test]
fn a_stopped_local_sampler_cannot_show_old_values_as_latest_in_its_dialog() {
    let (ctx, mut app) = fixture();
    let size = vec2(1180., 766.);
    app.table.pane = Pane::Swarm;
    app.swarm.local = reading(47.5);
    for status in ["STOPPED", "STARTING", "DELAYED", "RESUMING"] {
        assert!(app.swarm.local_data(status).is_none());
    }
    for status in ["LIVE", "PAUSED"] {
        assert_eq!(app.swarm.local_data(status), Some(reading(47.5)));
    }
    app.dialog = Some(Dialog::Mac(0));
    for _ in 0..3 {
        render(&ctx, &mut app, size, vec![]);
    }
    let out = render(&ctx, &mut app, size, vec![]);
    assert_eq!(app.status(&ctx).1, "STOPPED");
    assert_eq!(labels(&out).filter(|(s, _)| *s == "Waiting").count(), 4);
    assert!(!labels(&out).any(|(s, _)| s == fmt::percent(Some(47.5))));
}
