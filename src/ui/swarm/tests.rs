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
        platform: Platform::Mac,
        capacity: Some(10.),
        system_space: Some([64 << 30, 256 << 30]),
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
    v.sync(&ctx, true, false, 2000, None);
    let now = Instant::now();
    let live = Status::Live(now, reading(42.));
    let late = Status::Live(now - STALE, reading(91.));
    v.peers[0].watch.send_test_status(live);
    v.peers[1].watch.send_test_status(late);
    v.sync(&ctx, true, false, 2000, None);
    assert_eq!(v.peers[0].data(now, false), Some(reading(42.)));
    assert_eq!(v.peers[1].state(now, false).0, "Delayed");
    assert!(v.peers[1].data(now, false).is_none());
    let previous = v.peers[0].watch.clone();
    v.sync(&ctx, true, true, 2000, None);
    previous.send_test_status(late);
    v.sync(&ctx, true, true, 2000, None);
    assert_eq!(v.peers[0].data(now + STALE, true), Some(reading(42.)));
    assert!(v.peers[1].data(now, true).is_none());
    v.sync(&ctx, true, false, 2000, None);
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
    v.sync(&ctx, true, false, 2000, None);
    v.sync(&ctx, false, false, 2000, None);
    assert!(v.peers[0].history.series(Metric::Cpu, 60).points.is_empty());
    v.sync(&ctx, true, true, 2000, None);
    assert_eq!(v.peers[0].data(now, true), None);
}

#[test]
fn switching_views_does_not_restart_a_held_or_declined_connection() {
    let ctx = Context::default();
    let mut v = View::new(false);
    v.peers = vec![host("desk", ""), host("laptop", "")];
    v.sync(&ctx, true, false, 2000, None);
    let denied = Status::Trouble(Failure::Agent, None);
    v.peers[0].watch.send_test_status(denied);
    v.disconnect(1);
    v.sync(&ctx, true, false, 2000, None);
    v.sync(&ctx, true, true, 2000, None);
    assert_eq!(v.peers[0].state(Instant::now(), true).0, "Key locked");
    assert!(v.peers[0].hint(true).contains("agent"));
    v.sync(&ctx, false, false, 2000, None);
    v.sync(&ctx, true, false, 2000, None);
    assert_eq!(v.peers[0].status, denied);
    assert_eq!(v.peers[1].state(Instant::now(), false).0, "Disconnected");
    v.retry(0);
    v.retry(1);
    v.sync(&ctx, true, false, 2000, None);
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
fn tabs_stay_in_place_across_clicks_grouping_and_filtered_counts() {
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = fixture();
        app.byte.enabled = true;
        app.table.filter = "Worker".into();
        let positions = |app: &mut App| {
            let out = render(&ctx, app, size, vec![]);
            ["Processes", "Containers", "Swarm"].map(|label| {
                labels(&out)
                    .filter(|(s, _)| *s == label)
                    .map(|(_, r)| r.center())
                    .last()
                    .unwrap()
            })
        };
        for _ in 0..3 {
            positions(&mut app);
        }
        let initial = positions(&mut app);
        assert!(initial[0].x < initial[1].x && initial[1].x < initial[2].x);
        assert!(initial.iter().all(|p| (p.y - initial[0].y).abs() < 1.));
        app.table.toggle_grouping();
        for (label, pane) in [
            ("Containers", Pane::Containers),
            ("Containers", Pane::Containers),
            ("Swarm", Pane::Swarm),
            ("Processes", Pane::Processes),
            ("Swarm", Pane::Swarm),
            ("Containers", Pane::Containers),
            ("Processes", Pane::Processes),
        ] {
            click_label(&ctx, &mut app, size, label);
            assert_eq!(app.table.pane, pane);
            assert_eq!(positions(&mut app), initial);
        }
        assert!(app.table.grouped);
        assert_eq!(app.table.filter, "Worker");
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
    click_label(&ctx, &mut app, size, "Remove Host");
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
            "13",
            "This Mac",
            "Add Host",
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
    app.swarm.sync(&ctx, true, false, 2000, None);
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

fn scope_click(ctx: &Context, app: &mut App, size: Vec2, caption: &str) {
    for _ in 0..2 {
        render(ctx, app, size / ctx.zoom_factor(), vec![]);
    }
    let frame = render(ctx, app, size / ctx.zoom_factor(), vec![]);
    let pos = labels(&frame)
        .find(|(s, r)| *s == caption && r.center().y < 75.)
        .unwrap_or_else(|| {
            panic!(
                "No {caption} in header at {size:?} zoom {}",
                ctx.zoom_factor()
            )
        })
        .1
        .center();
    for pressed in [true, false] {
        render(
            ctx,
            app,
            size / ctx.zoom_factor(),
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
fn top_switch_works_in_small_and_large_windows_and_restores_prior_pane() {
    for size in [vec2(740., 480.), vec2(960., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = fixture();
        app.table.expanded = true;
        app.swarm.peers.push(host("test", "Lab"));
        scope_click(&ctx, &mut app, size, "Swarm");
        assert!(!app.table.expanded && app.swarm.combined());
        assert!(app.swarm.board.ranking_enabled);
        assert_eq!(app.table.pane, Pane::Swarm);
        let frame = render(&ctx, &mut app, size / ctx.zoom_factor(), vec![]);
        for expected in ["TOP PROCESSES", "CPU", "MEMORY", "NETWORK", "DISK I/O"] {
            assert!(
                labels(&frame).any(|(s, r)| s == expected && r.is_finite()),
                "{expected} at {size:?}"
            );
        }
        app.table.expanded = true;
        scope_click(&ctx, &mut app, size, "Swarm");
        assert!(app.swarm.combined() && !app.table.expanded);
        scope_click(&ctx, &mut app, size, "This Mac");
        assert_eq!(app.table.pane, Pane::Processes);
        assert!(!app.swarm.combined() && !app.swarm.active);
    }
}
#[test]
fn background_opt_in_preserves_connections_across_views_until_pause() {
    let (ctx, mut app) = fixture();
    let size = vec2(1320., 820.);
    app.swarm.peers = vec![host("desk", "Office")];
    app.dialog = Some(Dialog::Recording);
    assert!(!app.swarm.background);
    click_label(&ctx, &mut app, size, "While MacRes is open");
    click_label(&ctx, &mut app, size, "Load + processes");
    assert!(app.swarm.background);
    assert_eq!(app.recorder.mode, crate::archive::Mode::Processes);
    assert!(app.swarm.monitoring_in_background());
    app.dialog = None;
    let watch = app.swarm.peers[0].watch.clone();
    watch.send_test_status(Status::Live(Instant::now(), reading(28.)));
    scope_click(&ctx, &mut app, size, "Swarm");
    scope_click(&ctx, &mut app, size, "This Mac");
    assert!(app.swarm.active && !app.swarm.board.ranking_enabled);
    assert!(matches!(app.swarm.peers[0].status, Status::Live(..)));
    watch.send_test_status(Status::Live(Instant::now(), reading(38.)));
    app.sync_swarm(&ctx);
    assert_eq!(
        app.swarm.peers[0].data(Instant::now(), false),
        Some(reading(38.))
    );
    app.schedule.paused = true;
    app.sync_swarm(&ctx);
    assert!(!app.swarm.active);
    app.schedule.paused = false;
    app.sync_swarm(&ctx);
    assert_eq!(app.swarm.peers[0].status, Status::Connecting);
    app.dialog = Some(Dialog::Recording);
    click_label(&ctx, &mut app, size, "Only in Swarm");
    assert!(!app.swarm.active && !app.swarm.background);
}

#[test]
fn nested_guests_and_disconnected_hosts_stay_in_list_but_not_in_totals() {
    let ctx = Context::default();
    let mut view = View::new(false);
    view.peers = vec![
        host("dev@orb", ""),
        host("dev@work", "Guest"),
        host("work", "PC"),
        host("other", ""),
    ];
    view.peers[2].watch.host.source = config::Source::WindowsWsl;
    view.peers[3].held = true;
    view.sync(&ctx, true, true, 500, None);
    assert_eq!(view.coverage(), (0, 2));
    assert_eq!(view.contributors(0b1001), "This Mac  ·  PC");
    view.enter_combined(Pane::Processes);
    view.rankings(true);
    view.sync(&ctx, true, false, 500, None);
    let now = Instant::now();
    for p in &view.peers {
        p.watch.send_test_status(Status::Live(now, reading(95.)));
    }
    view.record_intervals([(history_time(), Some(reading(5.)))].into());
    view.sync(&ctx, true, false, 500, None);
    assert_eq!(view.coverage(), (2, 2));
    assert_eq!(view.peers.len(), 4);
    assert!(
        view.peers[0].watch.nested && view.peers[1].watch.nested && !view.peers[2].watch.nested
    );
    assert!(view.peers[0].hint(false).contains("excluded"));
    assert_eq!(view.peers[1].data(now, false), Some(reading(95.)));
    view.disconnect(2);
    view.sync(&ctx, true, false, 500, None);
    assert_eq!(view.coverage(), (1, 1));
}

#[test]
fn editing_while_paused_drops_coverage_for_the_old_host_slots() {
    let ctx = Context::default();
    let mut view = View::new(false);
    view.peers = vec![host("one", ""), host("two", "")];
    view.enter_combined(Pane::Processes);
    view.sync(&ctx, true, false, 500, None);
    for peer in &view.peers {
        peer.watch
            .send_test_status(Status::Live(Instant::now(), reading(70.)));
    }
    view.record_intervals([(history_time(), Some(reading(5.)))].into());
    view.sync(&ctx, true, false, 500, None);
    assert_eq!(view.coverage(), (3, 3));
    view.sync(&ctx, true, true, 500, None);
    assert_eq!(view.coverage(), (3, 3));
    view.remove(0).unwrap();
    view.sync(&ctx, true, true, 500, None);
    assert_eq!(view.coverage(), (0, 2));
    view.sync(&ctx, true, false, 500, None);
    view.record_intervals([(history_time(), Some(reading(8.)))].into());
    view.sync(&ctx, true, false, 500, None);
    assert_eq!(view.coverage(), (1, 2));
}

#[test]
fn combined_ranking_sees_local_processes_before_the_table_takes_ownership() {
    use crate::swarm::TopProcess;
    use crate::telemetry::Update;
    use eframe::App as _;
    for private in [false, true] {
        let (ctx, mut app) = fixture();
        app.private = private;
        app.swarm.enter_combined(Pane::Processes);
        app.table.pane = Pane::Swarm;
        if !private {
            app.swarm.peers.push(host("test", "Lab"));
        }
        app.sync_swarm(&ctx);
        let mut sample = app.sample.clone();
        sample.host.processes.truncate(1);
        sample.host.processes[0].name = "Compiler".into();
        sample.host.processes[0].pid = 7890;
        sample.host.processes[0].cpu_pct = 55.;
        app.monitor.send_test_sample(
            history_time(),
            Update {
                data: sample,
                at: Instant::now(),
                time: std::time::SystemTime::now(),
                ready: true,
            },
        );
        if !private {
            app.swarm.peers[0].watch.send_test_ranking(
                Status::Live(Instant::now(), reading(32.)),
                TopProcess {
                    pid: 34,
                    name: "Remote task".into(),
                    cpu: 30.,
                    rss: 1024,
                },
            );
        }
        app.logic(&ctx, &mut eframe::Frame::_new_kittest());
        // The table still owns the complete sample after the ranking is taken.
        assert!(app.sample.host.processes.is_empty());
        let frame = render(&ctx, &mut app, vec2(1760., 930.), vec![]);
        let y = |label: &str| {
            labels(&frame)
                .find(|(s, _)| *s == label)
                .map(|(_, r)| r.top())
        };
        if private {
            assert!(y("Process 001").is_some());
            assert!(y("Compiler").is_none());
            assert!(!labels(&frame).any(|(s, _)| s.contains("7890")));
        } else {
            let local = y("Compiler").expect("local leader absent from Swarm");
            assert!(local < y("Remote task").expect("remote leader missing"));
        }
    }
}

#[test]
fn external_edits_keep_existing_sessions_and_never_reassign_a_saved_slot() {
    let mut view = View::new(false);
    view.peers = vec![host("one", "A"), host("two", "B"), host("third", "C")];
    view.disconnect(2);
    let original = view.peers[1].watch.clone();
    view.edit(Some(1));
    let mut hosts = view.hosts();
    hosts.remove(0);
    hosts.push(Host::new("fourth", "D").unwrap());
    assert!(view.replace_hosts(hosts.clone()));
    assert!(view.peers[1].held);
    original.send_test_status(Status::Live(Instant::now(), reading(28.)));
    view.peers[0].receive();
    assert!(matches!(view.peers[0].status, Status::Live(..)));
    assert!(!view.replace_hosts(hosts.clone()));
    // The in-progress edit still addresses "two" in its new position.
    view.commit().unwrap();
    assert_eq!(view.hosts(), hosts);
    view.edit(Some(0));
    hosts.remove(0);
    assert!(view.replace_hosts(hosts.clone()));
    assert!(view.commit().is_err());
    assert_eq!(view.hosts(), hosts);
}
