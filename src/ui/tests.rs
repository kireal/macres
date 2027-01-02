//! In-memory egui tests. No window, desktop input or saved preferences.
//! Only the opt-in live benchmark below starts the real macOS collectors.
use super::*;
use crate::telemetry::{
    gpu::Gpu,
    host::{MemorySample, ProcessSample},
};

mod dashboard_controls;
mod end_process;
pub(super) mod guide_navigation;

/// Walk every built-in design and the installable Aurora example.
pub(super) fn designs() -> impl Iterator<Item = std::sync::Arc<theme::Design>> {
    Skin::ALL
        .into_iter()
        .map(Skin::design)
        .chain([guide_navigation::aurora()])
}

#[test]
fn pulse_icon_matches_macos_dock_insets() {
    let master = crate::render::icon_from_png(include_bytes!("../../assets/AppIcon.png"))
        .expect("Dock artwork");
    // Measure the face at the two center lines, away from the rounded corners.
    for (icon, size, inset) in [(master, 1024, 100), (window_icon(), 512, 50)] {
        assert_eq!((icon.width, icon.height), (size, size));
        let solid = |x, y| icon.rgba[((y * size + x) * 4 + 3) as usize] >= 128;
        for i in 0..size {
            let inside = (inset..size - inset).contains(&i);
            assert_eq!(solid(i, size / 2), inside, "{size}px icon at x={i}");
            assert_eq!(solid(size / 2, i), inside, "{size}px icon at y={i}");
        }
    }
}

pub(super) fn fixture() -> (egui::Context, App) {
    fixture_with_still(true)
}

/// Opt into analysis with the panel hidden, like pressing B after opting in.
pub(super) fn advisor_fixture() -> (egui::Context, App) {
    let (ctx, mut app) = fixture();
    app.monitor.set_advisor(true);
    (ctx, app)
}

// Keep the pixel font, Byte's copy and the full five-tile layout stable
// for geometry and interaction tests. launch_fixture uses real defaults.
pub(super) fn fixture_with_still(still: bool) -> (egui::Context, App) {
    let (ctx, mut app) = launch_fixture(still, "");
    app.theme = Skin::Night.design();
    app.theme.install(&ctx);
    app.swarm_tiles.show_processes();
    (ctx, app)
}

pub(super) fn launch_fixture(still: bool, view: &str) -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let opts = Launch {
        theme: None,
        size: [1760., 930.],
        view: view.into(),
        snapshot: Some("unused".into()),
        after: Duration::from_secs(30),
        still,
        counters_only: true,
        private: false,
    };
    let mut app = App::initialize(&ctx, opts, |_, _, _| Ok(Monitor::detached())).unwrap();
    app.capture = None;
    app.waiting_since = None;
    app.last_read = Some(Instant::now());
    let mut data = Sample::default();
    data.host.cpu_name = "Desktop processor".into();
    data.host.physical_cores = 16;
    data.host.cores = (0..32).map(|i| (30 + i * 29 % 70) as f32).collect();
    data.host.cpu_valid = true;
    data.host.cpu_pct = 66.5;
    data.host.uptime_secs = 32250;
    data.host.memory = MemorySample {
        used: 28 << 30,
        total: 64 << 30,
        pressure_pct: Some(35),
        ..Default::default()
    };
    data.host.network.valid = true;
    data.host.disk.valid = true;
    data.host.processes_valid = true;
    data.power.cpu_watts = Some(65.);
    data.gpu = Some(Gpu {
        name: "Desktop GPU".into(),
        usage_pct: Some(66.5),
        vram_used: Some(4 << 30),
        vram_total: 16 << 30,
        power_w: Some(90.),
        ..Default::default()
    });
    data.host.processes = (0..620)
        .map(|i| ProcessSample {
            pid: i + 100,
            name: format!("Worker-{}.exe", i % 88),
            memory: (i as u64 + 1) << 20,
            rates_valid: true,
            cpu_pct: 0.1,
            read_bps: i as u64 * 2048,
            network_bps: Some(4096),
            disk_specific: true,
            threads: 14,
            ..Default::default()
        })
        .collect();
    app.sample = data;
    app.table.update(&mut app.sample.clone(), false);
    (ctx, app)
}

fn populate(app: &mut App, points: u64) {
    let start = app
        .byte
        .journal
        .latest()
        .map_or_else(Instant::now, |last| last + Duration::from_secs(1));
    for i in 0..points {
        let wave = |scale: f32| (i as f32 * scale).sin() * 0.5 + 0.5;
        let sample = &mut app.sample;
        sample.host.cpu_pct = wave(0.32) * 97.;
        sample.host.network.down_bps = (wave(0.12) * 200_000.) as u64;
        sample.host.network.up_bps = (wave(0.45) * 100_000.) as u64;
        sample.host.disk.read_bps = (wave(0.3) * 28_000_000.) as u64;
        sample.host.disk.write_bps = (wave(0.8) * 38_000_000.) as u64;
        sample.power.cpu_watts = Some(35. + 42. * wave(0.07));
        sample.gpu.as_mut().unwrap().usage_pct = Some(wave(0.2) * 81.);
        let at = start + Duration::from_millis(500 * i);
        app.history.push(at, sample);
        if app.monitor.advising() {
            app.byte.journal.push(at, sample, i > 0);
        }
    }
}

pub(super) fn render(ctx: &Context, app: &mut App, size: Vec2, events: Vec<Event>) -> FullOutput {
    render_at_dpi(ctx, app, size, 1., events)
}

fn render_at_dpi(
    ctx: &Context,
    app: &mut App,
    size: Vec2,
    dpi: f32,
    events: Vec<Event>,
) -> FullOutput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    input
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(dpi);
    let mut output = ctx.run_ui(input, |ui| app.ui(ui));
    // This headless harness exercises CPU-side layout and tessellation only.
    output.textures_delta.clear();
    output
}

pub(super) fn click_label(ctx: &Context, app: &mut App, size: Vec2, label: &str) {
    render(ctx, app, size, vec![]);
    render(ctx, app, size, vec![]);
    let out = render(ctx, app, size, vec![]);
    let pos = labels(&out)
        .filter(|(text, _)| *text == label)
        .map(|(_, r)| r.center())
        .last()
        .unwrap_or_else(|| panic!("Missing {label} in {:?}", app.dialog));
    click_at(ctx, app, size, pos);
}

pub(super) fn click_at(ctx: &Context, app: &mut App, size: Vec2, pos: Pos2) {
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

pub(super) fn key(k: Key) -> Event {
    Event::Key {
        key: k,
        physical_key: Some(k),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn workspace_scales_for_snap_and_4k_without_double_applying_dpi() {
    for (w, h) in [
        (740., 480.),
        (960., 540.),
        (970., 650.),
        (1440., 930.),
        (3440., 1392.),
        (3840., 2160.),
    ] {
        let size = vec2(w, h);
        let scale = zoom::scale(size, None);
        let (ctx, mut app) = fixture();
        let first = render(&ctx, &mut app, size, vec![]);
        assert!(labels(&first).any(|(text, _)| text == "Processes"));
        assert_eq!(ctx.zoom_factor(), scale);
        assert!(w / scale >= 950. && h / scale >= 620.);
        if w >= 3440. {
            assert!(scale >= 1.375);
        }
    }
    assert_eq!(zoom::scale(vec2(1760., 930.), None), 1.);
}

#[test]
fn footer_zoom_fits_more_rows_and_the_percentage_restores_auto() {
    let (ctx, mut app) = fixture();
    let window = vec2(740., 480.);
    let settle = |app: &mut App| {
        for _ in 0..2 {
            render(&ctx, app, window / ctx.zoom_factor(), vec![]);
        }
        let frame = render(&ctx, app, window / ctx.zoom_factor(), vec![]);
        labels(&frame)
            .filter(|(s, _)| s.starts_with("Worker-"))
            .count()
    };
    let target = |id| {
        ctx.read_response(ViewportId::ROOT.root_ui_id().with(id))
            .unwrap()
            .rect
    };
    let click = |app: &mut App, pos: Pos2| {
        let zoom = ctx.zoom_factor();
        click_at(&ctx, app, window / zoom, pos / zoom);
        settle(app)
    };
    let rows = settle(&mut app);
    assert_eq!(ctx.zoom_factor(), 0.75);
    let minus = target("zoom-out").center() * ctx.zoom_factor();
    let plus = target("zoom-in").center() * ctx.zoom_factor();
    let reset = target("zoom-auto").center() * ctx.zoom_factor();
    click(&mut app, plus);
    assert_eq!(app.zoom_eighths, None);
    for expected in [0.625, 0.5, 0.5] {
        assert!(click(&mut app, minus) > rows);
        assert_eq!(ctx.zoom_factor(), expected);
    }
    click(&mut app, plus);
    assert_eq!(ctx.zoom_factor(), 0.625);
    assert_eq!(click(&mut app, reset), rows);
    assert_eq!(ctx.zoom_factor(), 0.75);
    assert_eq!(app.zoom_eighths, None);
    assert_eq!(app.window, 60);
}

#[test]
fn monitor_dpi_and_window_size_changes_settle_after_one_zoom_pass() {
    let (ctx, mut app) = fixture();
    let uhd = vec2(3840., 2160.);
    for (physical, dpi) in [
        (vec2(1760., 930.), 1.),
        (uhd, 1.),
        (uhd, 1.5),
        (uhd, 2.),
        (vec2(740., 480.), 1.),
    ] {
        let logical = physical / dpi;
        for _ in 0..3 {
            let measured = logical / ctx.zoom_factor();
            let _ = render_at_dpi(&ctx, &mut app, measured, dpi, vec![]);
        }
        let scale = zoom::scale(logical, None);
        assert!((ctx.zoom_factor() - scale).abs() < 0.01);
        assert!((ctx.pixels_per_point() - dpi * scale).abs() < 0.01);
        assert!((ctx.content_rect().size() * ctx.pixels_per_point() - physical).length() < 1.);
    }
    // The same user setting fits the large window before and after a snap.
    app.zoom_eighths = Some(10);
    for (size, dpi, expected) in [
        (vec2(1440., 900.), 1., 1.25),
        (vec2(740., 480.), 2., 0.75),
        (vec2(1440., 900.), 2., 1.25),
    ] {
        for _ in 0..3 {
            render_at_dpi(&ctx, &mut app, size / ctx.zoom_factor(), dpi, vec![]);
        }
        assert_eq!(ctx.zoom_factor(), expected);
        assert_eq!(ctx.pixels_per_point(), expected * dpi);
        assert_eq!(app.zoom_eighths, Some(10));
    }
}

#[test]
fn light_desktops_keep_readable_popups_and_exports_ignore_desktop_input() {
    let pal = Skin::Night.palette();
    let (ctx, mut app) = fixture();
    let mut raw = RawInput {
        system_theme: Some(Theme::Light),
        events: vec![Event::PointerMoved(pos2(700., 140.)), key(Key::G)],
        ..Default::default()
    };
    app.raw_input_hook(&ctx, &mut raw);
    assert_eq!(raw.events.len(), 2);
    app.capture = Some(Capture {
        deadline: Instant::now() + Duration::from_secs(30),
        destination: Some("unused".into()),
    });
    app.raw_input_hook(&ctx, &mut raw);
    assert!(raw.events.is_empty());
    ctx.run_ui(raw, |ui| {
        assert_eq!(ui.ctx().theme(), Theme::Dark);
        assert_eq!(ui.visuals().window_fill, pal.raised);
        assert_eq!(ui.visuals().weak_text_color(), pal.dim);
        assert!(ui.ctx().pointer_hover_pos().is_none());
    })
    .textures_delta
    .clear();
}

#[test]
fn covered_export_requests_one_screenshot_at_its_deadline_and_ignores_late_input() {
    let (ctx, mut app) = fixture();
    let mut raw = RawInput::default();
    raw.viewports.entry(ViewportId::ROOT).or_default().occluded = Some(true);
    let tick = |app: &mut App| {
        let out = ctx.run_logic(&raw, |ctx| app.logic(ctx));
        let mut commands = out.viewport_commands.values().flatten();
        let screenshot = match commands.next() {
            Some(ViewportCommand::Screenshot(_)) => true,
            None => false,
            Some(other) => panic!("unexpected viewport command: {other:?}"),
        };
        assert!(commands.next().is_none());
        screenshot
    };
    assert!(!tick(&mut app));
    app.capture = Some(Capture {
        deadline: Instant::now() + Duration::from_secs(30),
        destination: Some("unused".into()),
    });
    assert!(!tick(&mut app));
    app.capture.as_mut().unwrap().deadline = Instant::now();
    assert!(tick(&mut app));
    assert!(!tick(&mut app));
    raw.events.push(Event::PointerMoved(pos2(123., 456.)));
    app.raw_input_hook(&ctx, &mut raw);
    assert!(raw.events.is_empty());
}

// Exercise only the covered window's logic, and drop the callback without
// delivering a real image or creating a file.
pub(super) fn check_delayed_snapshot(ctx: &Context, app: &mut App, finish: impl FnOnce()) {
    let mut raw = RawInput::default();
    raw.viewports.entry(ViewportId::ROOT).or_default().occluded = Some(true);
    app.capture = Some(Capture {
        deadline: Instant::now(),
        destination: Some("unused".into()),
    });
    let mut tick = || {
        let out = ctx.run_logic(&raw, |ctx| app.screenshot(ctx));
        out.viewport_commands
            .values()
            .flatten()
            .filter(|cmd| matches!(cmd, ViewportCommand::Screenshot(_)))
            .count()
    };
    assert_eq!(tick(), 0);
    finish();
    assert_eq!(tick(), 1);
    assert_eq!(tick(), 0);
}

#[test]
fn a_swarm_draft_pasted_and_submitted_in_one_frame_stays_private() {
    let (ctx, mut app) = launch_fixture(true, "swarm-overview");
    app.set_advisor(&ctx, true);
    let size = vec2(1760., 930.);
    render(&ctx, &mut app, size, vec![]);
    assert!(app.can_mirror());
    ctx.memory_mut(|m| m.request_focus(byte::input_id()));
    render(
        &ctx,
        &mut app,
        size,
        vec![Event::Paste("headroom".into()), key(Key::Enter)],
    );
    assert!(!app.byte.archive_visible());
    assert!(!app.can_mirror());
    render(&ctx, &mut app, size, vec![]);
    assert!(app.can_mirror());
}

#[test]
fn byte_handles_a_live_app_question_without_waiting_for_another_frame_of_telemetry() {
    let (ctx, mut app) = launch_fixture(true, "swarm-overview");
    app.set_advisor(&ctx, true);
    let size = vec2(1760., 930.);
    render(&ctx, &mut app, size, vec![]);
    ctx.memory_mut(|m| m.request_focus(byte::input_id()));
    render(
        &ctx,
        &mut app,
        size,
        vec![Event::Paste("CPU for Python now".into()), key(Key::Enter)],
    );
    let result = render(&ctx, &mut app, size, vec![]);
    assert!(app.byte.archive_visible());
    assert!(!app.can_mirror());
    assert!(
        labels(&result).any(|(s, _)| s.contains("No live leaders") && s.contains("wider window"))
    );
}

#[test]
fn hidden_advisor_receives_samples_and_filters_private_processes() {
    use crate::patterns::{Finding, Kind, Reports};
    for private in [false, true] {
        let (ctx, mut app) = advisor_fixture();
        app.private = private;
        let mut reports = Reports::default();
        for report in &mut reports {
            report.findings.push(Finding {
                pid: 100,
                started: 0,
                name: "Compiler".into(),
                observed: 60.,
                kind: Kind::SustainedCpu { mean: 30. },
            });
        }
        let now = Instant::now();
        let mut advice = crate::telemetry::Advice {
            patterns: Some(reports),
            ..Default::default()
        };
        advice.journal.push(now, &app.sample, true);
        app.monitor.send_test_advice(advice);
        app.logic(&ctx);
        assert!(!app.byte.panel_open);
        assert_eq!(app.byte.journal.latest(), Some(now));
        assert_eq!(app.byte.process_note(100, 0).is_some(), !private);
        app.set_advisor(&ctx, false);
        assert!(app.byte.process_note(100, 0).is_none());
    }
}

#[test]
fn advisor_opt_in_is_separate_from_visibility_and_chart_history() {
    for skin in Skin::ALL {
        let (ctx, mut app) = fixture();
        app.theme = skin.design();
        app.theme.install(&ctx);
        let wide = vec2(1440., 840.);
        let narrow = vec2(960., 630.);
        let button = || ctx.read_response(ViewportId::ROOT.root_ui_id().with("toggle-byte"));
        for size in [wide, narrow] {
            render(&ctx, &mut app, size, vec![key(Key::B)]);
            assert!(!app.monitor.advising() && !app.byte.panel_open);
            assert!(button().is_none() && app.dialog.is_none());
        }
        app.dialog = Some(Dialog::Settings);
        click_label(&ctx, &mut app, narrow, "Advisor");
        assert!(app.monitor.advising());
        render(&ctx, &mut app, narrow, vec![key(Key::Escape)]);
        render(&ctx, &mut app, wide, vec![]);
        assert!(app.byte_docked(&ctx) && button().is_some());
        populate(&mut app, 30);
        let stamp = app.byte.journal.latest().unwrap();
        let elapsed = app.history.elapsed_seconds();
        let recording = app.recorder.mode;
        render(&ctx, &mut app, wide, vec![key(Key::B)]);
        assert!(!app.byte_docked(&ctx) && app.monitor.advising());
        assert_eq!(app.byte.journal.latest(), Some(stamp));
        assert!(egui::text_edit::TextEditState::load(&ctx, byte::input_id()).is_some());
        app.schedule.paused = true;
        app.dialog = Some(Dialog::Settings);
        click_label(&ctx, &mut app, wide, "Advisor");
        assert!(!app.monitor.advising() && app.byte.journal.latest().is_none());
        assert!(egui::text_edit::TextEditState::load(&ctx, byte::input_id()).is_none());
        render(&ctx, &mut app, wide, vec![key(Key::Escape)]);
        render(&ctx, &mut app, wide, vec![key(Key::B)]);
        assert!(!app.byte.panel_open && button().is_none() && app.dialog.is_none());
        assert!(app.schedule.paused && elapsed > 0);
        assert_eq!(app.history.elapsed_seconds(), elapsed);
        assert_eq!(app.recorder.mode, recording);
        app.set_advisor(&ctx, true);
        assert!(app.byte.journal.latest().is_none());
    }
}

#[test]
fn guide_docks_or_overlays_and_does_not_capture_search_shortcuts() {
    let (ctx, mut app) = advisor_fixture();
    let size = vec2(1760., 930.);
    populate(&mut app, 25);
    let _ = render(&ctx, &mut app, size, vec![]);
    assert!(!app.byte_docked(&ctx));
    let _ = render(&ctx, &mut app, size, vec![key(Key::B)]);
    assert!(app.byte_docked(&ctx));
    let _ = render(&ctx, &mut app, size, vec![key(Key::B)]);
    assert!(!app.byte_docked(&ctx));
    let _ = render(&ctx, &mut app, vec2(1050., 680.), vec![key(Key::B)]);
    assert_eq!(app.dialog, Some(Dialog::Guide));
    let _ = render(&ctx, &mut app, vec2(1050., 680.), vec![key(Key::B)]);
    assert_eq!(app.dialog, None);
    app.byte.panel_open = true;
    app.table.search("Worker".into());
    let _ = render(&ctx, &mut app, size, vec![]);
    ctx.memory_mut(|m| m.request_focus(byte::input_id()));
    let _ = render(&ctx, &mut app, size, vec![Event::Text("CPU 30m".into())]);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Enter)]);
    assert_eq!(app.byte.window, 1800);
    assert_eq!(app.dialog, None);
    ctx.memory_mut(|m| m.request_focus(byte::input_id()));
    let _ = render(&ctx, &mut app, size, vec![Event::Text("test".into())]);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert_eq!(app.table.filter, "Worker");
}

#[test]
fn container_shortcuts_are_scoped_and_leave_process_state_intact() {
    let (ctx, mut app) = fixture();
    let size = vec2(1390., 800.);
    app.table.search("Worker".into());
    let sort = app.table.sort;
    let grouped = app.table.grouped;
    let _ = render(&ctx, &mut app, size, vec![]);
    let _ = render(&ctx, &mut app, size, vec![key(Key::C)]);
    assert!(app.table.pane == Pane::Containers);
    for k in [Key::S, Key::R, Key::G, Key::W, Key::ArrowDown, Key::Enter] {
        let _ = render(&ctx, &mut app, size, vec![key(k)]);
    }
    assert_eq!(app.dialog, None);
    assert_eq!(app.table.sort, sort);
    assert_eq!(app.table.grouped, grouped);
    let _ = render(
        &ctx,
        &mut app,
        size,
        vec![key(Key::Slash), Event::Text("/".into())],
    );
    assert!(ctx.memory(|m| m.has_focus(containers::search_id())));
    let _ = render(
        &ctx,
        &mut app,
        size,
        vec![key(Key::C), Event::Text("cache".into())],
    );
    assert!(app.table.pane == Pane::Containers && app.containers.clear_filter());
    let _ = render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    let _ = render(&ctx, &mut app, size, vec![]);
    let _ = render(&ctx, &mut app, size, vec![key(Key::F)]);
    assert!(app.table.expanded);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert!(!app.table.expanded && app.table.pane == Pane::Containers);
    let _ = render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert!(app.table.pane == Pane::Processes);
    assert_eq!(app.table.filter, "Worker");
}

#[test]
fn instrument_headers_and_footer_accept_half_hour_and_hour_clicks() {
    let (ctx, mut app) = fixture();
    app.byte.panel_open = false;
    let size = vec2(1180., 766.);
    populate(&mut app, 64);
    app.sample.gpu.as_mut().unwrap().name =
        "Graphics processor with an unusually long display name".into();
    for dialog in Instrument::ALL
        .into_iter()
        .map(|k| Some(Dialog::Instrument(k)))
        .chain([None])
    {
        app.dialog = dialog.clone();
        let _ = render(&ctx, &mut app, size, vec![]);
        let _ = render(&ctx, &mut app, size, vec![]);
        for (label, seconds) in [("30m", 1800), ("1h", 3600)] {
            let out = render(&ctx, &mut app, size, vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|shape| {
                    let Shape::Text(text) = &shape.shape else {
                        return None;
                    };
                    let center = text.pos + text.galley.size() * 0.5;
                    (text.galley.text() == label && (center.y < size.y * 0.5) == dialog.is_some())
                        .then_some(center)
                })
                .unwrap_or_else(|| panic!("Missing range {label} in {dialog:?}"));
            for pressed in [true, false] {
                let _ = render(
                    &ctx,
                    &mut app,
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
            assert_eq!(app.window, seconds, "Could not click {label} in {dialog:?}");
            assert_eq!(app.dialog, dialog);
            assert_eq!(app.byte.window, 900);
        }
    }
}

#[test]
fn grouped_launch_selects_the_dashboard_and_leaves_byte_closed() {
    let (_, app) = launch_fixture(false, "groups");
    assert!(app.table.grouped && !app.table.expanded);
    assert!(app.table.pane == Pane::Processes);
    assert!(!app.byte.panel_open);
    assert!(!saves_view_preferences("groups"));
    assert!(saves_view_preferences(""));
}

#[test]
fn grouped_detail_opens_live_members_including_child_commands() {
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = fixture();
        let mut sample = Sample::default();
        sample.host.processes_valid = true;
        sample.host.cores = vec![0.; 8];
        sample.power.cpu_watts = Some(10.);
        for (pid, name, owned) in [
            (110, "codex", true),
            (111, "Codex (Aperitif Renderer)", true),
            (112, "zsh", true),
            (113, "zsh", false),
        ] {
            sample.host.processes.push(ProcessSample {
                pid,
                name: name.into(),
                application: owned.then(|| "Codex".into()),
                memory: 1024,
                cpu_pct: 10.,
                rates_valid: true,
                disk_specific: true,
                read_bps: 1024,
                ..Default::default()
            });
        }
        app.table.update(&mut sample.clone(), false);
        let _ = render(&ctx, &mut app, size, vec![key(Key::G)]);
        assert!(app.table.grouped);
        app.dialog = Some(Dialog::Process(Identity::Group("codex".into())));
        for _ in 0..3 {
            let _ = render(&ctx, &mut app, size, vec![]);
        }
        let frame = render(&ctx, &mut app, size, vec![]);
        for label in [
            "3 processes",
            "2.40 cores",
            "3.0 KiB",
            "3.0 KiB/s",
            "3.00 W",
        ] {
            assert!(
                labels(&frame).any(|(s, _)| s == label),
                "missing {label} at {size:?}"
            );
        }
        let pos = labels(&frame)
            .find(|(s, _)| *s == "Show processes")
            .unwrap()
            .1
            .center();
        for pressed in [true, false] {
            let _ = render(
                &ctx,
                &mut app,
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
        assert!(!app.table.grouped && app.dialog.is_none());
        assert_eq!(app.table.filter, "app:Codex");
        // A newly launched command appears under the live app filter.
        sample.host.processes[2].name = "cargo".into();
        app.table.update(&mut sample, false);
        let frame = render(&ctx, &mut app, size, vec![]);
        assert!(labels(&frame).any(|(s, _)| s == "cargo"));
        assert!(!labels(&frame).any(|(s, _)| s == "zsh"));
    }
}

#[test]
fn theme_switches_apply_while_paused_without_resetting_the_window_or_other_contexts() {
    let (other, _app) = fixture();
    let (ctx, mut app) = advisor_fixture();
    app.schedule.paused = true;
    app.table.filter = "Worker-1".into();
    app.window = 900;
    populate(&mut app, 30);
    let last = app.byte.journal.latest();
    assert!(last.is_some());
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        app.dialog = Some(Dialog::Settings);
        for theme in [
            Skin::Expanse,
            Skin::Winamp,
            Skin::MacOS,
            Skin::Studio,
            Skin::Night,
        ] {
            click_label(&ctx, &mut app, size, theme.name());
            assert_eq!(app.theme.key, theme.into());
            assert_eq!(palette(&ctx).id, theme);
            assert_eq!(palette(&other).id, Skin::Night);
            assert_eq!(app.dialog, Some(Dialog::Settings));
            assert_eq!(ctx.theme() == Theme::Light, theme.light());
            assert_eq!(ctx.global_style().visuals.panel_fill, theme.palette().base);
            assert!(app.schedule.paused && !app.motion && !app.byte_reactions);
            assert_eq!(app.table.filter, "Worker-1");
            assert_eq!(app.window, 900);
            assert_eq!(app.byte.journal.latest(), last);
        }
    }
}

#[test]
fn switching_theme_repaints_every_dashboard_trace_on_the_same_history() {
    let (ctx, mut app) = fixture();
    populate(&mut app, 121);
    app.schedule.paused = true;
    let pal = Skin::Winamp.palette();
    // Six panels, with two directions on Network and Disk. Power and
    // disk writes both use gold, and need their own separate LED meshes.
    let peaks = [
        pal.accent,
        pal.secondary,
        pal.memory,
        pal.warning,
        pal.network,
        pal.upload,
        pal.danger,
        pal.warning,
    ]
    .map(analyzer::peak_color);
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        for skin in [
            Skin::Winamp,
            Skin::Studio,
            Skin::MacOS,
            Skin::Expanse,
            Skin::Night,
        ] {
            app.theme = skin.design();
            skin.install(&ctx);
            let frame = render(&ctx, &mut app, size, vec![]);
            let mut expected = if skin == Skin::Winamp {
                peaks.to_vec()
            } else {
                vec![]
            };
            for shape in frame.shapes {
                if let Shape::Mesh(mesh) = shape.shape
                    && let Some(v) = mesh.vertices.iter().find(|v| peaks.contains(&v.color))
                {
                    let index = expected
                        .iter()
                        .position(|c| *c == v.color)
                        .unwrap_or_else(|| panic!("unexpected LED peak in {skin:?}"));
                    expected.swap_remove(index);
                }
            }
            assert!(
                expected.is_empty(),
                "missing {skin:?} peaks at {size:?}: {expected:?}"
            );
        }
    }
}

#[test]
fn all_dialogs_and_empty_frames_generate_finite_geometry() {
    for theme in Skin::ALL {
        check_geometry(theme);
    }
}

fn check_geometry(theme: Skin) {
    let (ctx, mut app) = advisor_fixture();
    app.theme = theme.design();
    theme.install(&ctx);
    for size in [vec2(960., 630.), vec2(1350., 790.), vec2(1760., 930.)] {
        for dialog in [
            None,
            Some(Dialog::Settings),
            Some(Dialog::Guide),
            Some(Dialog::Shortcuts),
            Some(Dialog::Licenses),
            Some(Dialog::Recording {
                from_settings: false,
            }),
            Some(Dialog::Viewer),
        ]
        .into_iter()
        .chain(
            Instrument::ALL
                .into_iter()
                .map(|i| Some(Dialog::Instrument(i))),
        ) {
            app.dialog = dialog;
            let output = render(&ctx, &mut app, size, vec![]);
            let mesh = ctx.tessellate(output.shapes, output.pixels_per_point);
            assert!(!mesh.is_empty());
            for item in mesh {
                if let epaint::Primitive::Mesh(m) = item.primitive {
                    assert!(m.is_valid());
                    assert!(
                        m.vertices
                            .iter()
                            .all(|v| v.pos.is_finite() && v.uv.is_finite())
                    );
                }
            }
        }
        populate(&mut app, 4);
    }
}

#[test]
fn privacy_mask_preserves_gpu_and_power_totals() {
    let (_, app) = fixture();
    let mut sample = app.sample;
    sample.host.processes[0].pid = 7722;
    sample.host.processes[0].application = Some("Private app".into());
    sample.host.processes[1].application = Some("Private App".into());
    let gpu = sample.gpu.as_mut().unwrap();
    gpu.processes.insert(7722, 8.0);
    let before = crate::process::take_rows(&mut sample.clone());
    anonymize(&mut sample);
    let after = crate::process::take_rows(&mut sample);
    assert_eq!(before[0].gpu, after[0].gpu);
    assert_eq!(before[0].cpu_watts, after[0].cpu_watts);
    assert_eq!(before[0].gpu_watts, after[0].gpu_watts);
    assert_ne!(before[0].name, after[0].name);
    assert_eq!(after[0].app_name(), "App 001");
    assert_eq!(after[0].app_name(), after[1].app_name());
    assert_ne!(after[0].app_name(), after[2].app_name());
    let before_groups = crate::process::group(&before);
    let after_groups = crate::process::group(&after);
    assert_eq!(before_groups.len(), after_groups.len());
    for (original, masked) in before_groups.iter().zip(after_groups) {
        assert_ne!(original.name, masked.name);
        assert_eq!(original.members, masked.members);
        assert_eq!(original.memory, masked.memory);
    }
    assert_ne!(before[0].pid, after[0].pid);
}

#[test]
#[ignore = "Run optimized with --ignored --nocapture to measure CPU-side UI work"]
fn measure_dashboard_frames() {
    let (ctx, mut app) = launch_fixture(true, "");
    populate(&mut app, 7204);
    for (w, h) in [(1760., 930.), (3840., 2160.)] {
        let physical = vec2(w, h);
        let scale = zoom::scale(physical, None);
        let size = physical / scale;
        // The backend sends a size measured at the previous pass's zoom.
        for _ in 0..3 {
            let measured = physical / ctx.zoom_factor();
            let _ = render(&ctx, &mut app, measured, vec![]);
        }
        for (seconds, animate) in [
            (60, false),
            (60, true),
            (900, false),
            (900, true),
            (1800, true),
            (3600, false),
            (3600, true),
        ] {
            app.window = seconds;
            app.motion_override = if animate { Motion::Smooth } else { Motion::Off };
            app.motion = animate;
            let mut time = vec![];
            let mut shape_count = 0;
            let mut vertices = 0;
            let mut batches = 0;
            for i in 0..112 {
                app.last_read = Some(Instant::now() - Duration::from_millis(20 + (i % 7) * 29));
                let begin = Instant::now();
                let result = render(&ctx, &mut app, size, vec![]);
                assert!((result.pixels_per_point - scale).abs() < 0.01);
                shape_count = result.shapes.len();
                let output = ctx.tessellate(result.shapes, result.pixels_per_point);
                let elapsed = begin.elapsed().as_micros();
                if i >= 12 {
                    time.push(elapsed);
                }
                vertices = output
                    .iter()
                    .map(|item| match &item.primitive {
                        epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
                        _ => 0,
                    })
                    .sum::<usize>();
                batches = output.len();
            }
            time.sort_unstable();
            eprintln!(
                "{w}x{h} {seconds:>3}s animate={animate} CPU prepare + tessellate · median {} us · p95 {} us · {shape_count} shapes · {vertices} vertices · {batches} batches",
                time[50], time[95]
            );
        }
    }
}

/// Count CPU seconds for this process, including all sampler and worker threads.
fn process_seconds() -> f64 {
    // SAFETY: getrusage initializes the entire struct on success.
    unsafe {
        let mut ru: libc::rusage = std::mem::zeroed();
        assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut ru), 0);
        let seconds = |v: libc::timeval| v.tv_sec as f64 + v.tv_usec as f64 / 1e6;
        seconds(ru.ru_utime) + seconds(ru.ru_stime)
    }
}

#[test]
fn rate_labels_hold_still_as_values_and_units_change() {
    for skin in Skin::ALL {
        for width in [1000., 1370., 1760.] {
            let (ctx, mut app) = fixture();
            app.theme = skin.design();
            app.theme.install(&ctx);
            let size = vec2(width, 930.);
            let mut seen: Option<Vec<Rect>> = None;
            for bytes in [
                0,
                11 << 10,
                720 << 10,
                1023 << 10,
                6 << 20,
                11_639_194,
                111 << 20,
            ] {
                app.sample.host.disk.read_bps = bytes;
                app.sample.host.disk.write_bps = bytes;
                for _ in 0..2 {
                    render(&ctx, &mut app, size, vec![]);
                }
                let out = render(&ctx, &mut app, size, vec![]);
                // Table headings share these names. The tiles come above them.
                let at: Vec<_> = labels(&out)
                    .filter(|(text, r)| {
                        ["Read", "Write", "R", "W"].contains(text) && r.top() < size.y * 0.5
                    })
                    .map(|(_, r)| r)
                    .collect();
                assert!(at.len() >= 2, "{skin:?} {width} {at:?}");
                assert_eq!(
                    seen.get_or_insert_with(|| at.clone()),
                    &at,
                    "{skin:?} {width}"
                );
            }
        }
    }
}

#[test]
fn interface_digits_share_one_width() {
    let (ctx, mut app) = fixture();
    render(&ctx, &mut app, vec2(1370., 840.), vec![]);
    let width = |text: &str| {
        ctx.fonts_mut(|f| {
            f.layout_no_wrap(text.into(), sans(28.), Color32::WHITE)
                .size()
                .x
        })
    };
    for digit in '0'..='9' {
        let text = digit.to_string().repeat(4);
        assert!((width(&text) - width("0000")).abs() < 0.01, "{digit}");
    }
}

#[test]
#[ignore = "Run by itself in release mode to measure headless CPU use with live counters"]
fn measure_live_monitor() {
    let ctx = egui::Context::default();
    let opts = Launch {
        theme: None,
        size: [1760., 930.],
        view: "byte".into(),
        snapshot: Some("unused".into()),
        after: Duration::from_secs(100),
        still: false,
        counters_only: false,
        private: false,
    };
    let mut app = App::new(&ctx, opts).unwrap();
    app.capture = None;
    let size = vec2(1760., 930.);
    let threads = std::thread::available_parallelism().unwrap().get();
    // Run the same sensors and 29 ms paint schedule without a native
    // window or presentation.
    for (motion, duration, warm_up) in [
        (Motion::Smooth, 4, true),
        (Motion::Smooth, 20, false),
        (Motion::Glide, 20, false),
        (Motion::Off, 20, false),
    ] {
        app.motion_override = motion;
        app.motion = motion.enabled();
        let mut last = app.last_read;
        let mut frames = 0;
        let mut ticks = 0;
        let mut collection = 0.;
        let mut drawing = false;
        let start = Instant::now();
        let cpu = process_seconds();
        while start.elapsed() < Duration::from_secs(duration) {
            app.logic(&ctx);
            if last != app.last_read {
                last = app.last_read;
                ticks += 1;
                collection += app.sample.collection_ms;
                drawing = true;
            }
            if drawing {
                let o = render(&ctx, &mut app, size, vec![]);
                let meshes = ctx.tessellate(o.shapes, o.pixels_per_point);
                assert!(!meshes.is_empty());
                frames += 1;
                drawing = app.transition < 1. || app.glide < 1.;
            }
            std::thread::sleep(Duration::from_millis(29));
        }
        let used = process_seconds() - cpu;
        let elapsed = start.elapsed().as_secs_f64();
        if warm_up {
            continue;
        }
        assert!(ticks > 0 && !app.table.rows.is_empty());
        if motion == Motion::Off {
            assert_eq!(frames, ticks, "still mode must draw once per sample");
        }
        assert!(app.byte_docked(&ctx) && app.byte.journal.report(900).covered > 0.);
        assert!(app.table.rows.iter().any(|r| r.pid == std::process::id()));
        let machine = 100. * used / elapsed / threads as f64;
        let rows = app.table.rows.len();
        let sensors = collection / ticks as f32;
        eprintln!(
            "live motion={motion:?} {elapsed:.2}s · {ticks} ticks · {frames} frames · {rows} processes · {sensors:.2} ms collection elapsed · {used:.4} CPU seconds · {machine:.3}% of {threads} logical CPUs"
        );
    }
}

#[test]
#[ignore = "Opt in to live read-only container and hardware sampling without a desktop window"]
fn live_container_view() {
    let ctx = egui::Context::default();
    let mut app = App::new(
        &ctx,
        Launch {
            theme: None,
            size: [1760., 930.],
            view: "containers".into(),
            snapshot: Some("unused".into()),
            after: Duration::from_secs(100),
            still: true,
            counters_only: false,
            private: true,
        },
    )
    .unwrap();
    app.capture = None;
    let start = Instant::now();
    let mut last = None;
    let mut observed = false;
    while start.elapsed() < Duration::from_secs(12) {
        app.logic(&ctx);
        if last != app.last_read {
            last = app.last_read;
            let size = vec2(1760., 930.);
            let out = render(&ctx, &mut app, size, vec![]);
            assert!(!ctx.tessellate(out.shapes, out.pixels_per_point).is_empty());
            let (rows, rates) = app.containers.snapshot_counts();
            let p = &app.sample.power;
            eprintln!(
                "Rows={rows} · CPU+IO rates={rates} · macmon={} · CPU °C={:?} · system W={:?} · source={:?}",
                p.sensors, p.cpu_temp_c, p.total_watts, p.total_source
            );
            if !app.container_feed.loading() {
                observed = true;
            }
            if observed && (rows == 0 || rates > 0) {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    assert!(app.table.pane == Pane::Containers && observed);
    app.schedule.paused = true;
    app.logic(&ctx);
    assert!(app.container_feed.loading());
}

#[test]
fn bottom_charts_use_the_panel_width_and_header_values_do_not_collide() {
    for theme in Skin::ALL {
        check_chart_headers(theme);
    }
}

fn check_chart_headers(theme: Skin) {
    let pal = theme.palette();
    let (ctx, mut app) = fixture();
    app.theme = theme.design();
    theme.install(&ctx);
    populate(&mut app, 60);
    app.sample.power.cpu_watts = Some(153.7);
    app.sample.gpu.as_mut().unwrap().power_w = Some(528.6);
    app.sample.host.network.down_bps = (1 << 30) - 1;
    app.sample.host.network.up_bps = 103 << 20;
    app.sample.host.disk.read_bps = 1023 << 20;
    app.sample.host.disk.write_bps = 12 << 30;
    for width in [913., 940., 975., 1120., 1240., 1394., 1500., 1720., 2060.] {
        let size = vec2(width, 329.);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut result = ctx.run_ui(input, |ui| {
            app.show_tiles(ui, Rect::from_min_size(Pos2::ZERO, size), 190., 130., 9.);
        });
        result.textures_delta.clear();
        let mut plots = vec![];
        let mut labels = vec![];
        for item in result.shapes {
            match item.shape {
                Shape::Rect(rect) if rect.fill == pal.inset && rect.rect.top() >= 235. => {
                    plots.push(rect.rect)
                }
                Shape::Text(text)
                    if (201.0..236.0).contains(&text.pos.y) && !text.galley.text().is_empty() =>
                {
                    let r = Rect::from_min_size(text.pos, text.galley.size());
                    assert!(
                        r.left() >= 0. && r.right() <= width,
                        "{} clipped at {width}",
                        text.galley.text()
                    );
                    for (other, name) in &labels {
                        assert!(
                            !r.shrink2(vec2(0.6, 3.)).intersects(*other),
                            "{name} and {} overlap at {width} in {theme:?}",
                            text.galley.text()
                        );
                    }
                    labels.push((r.shrink2(vec2(0.6, 3.)), text.galley.text().to_owned()));
                }
                _ => {}
            }
        }
        assert_eq!(plots.len(), 3);
        assert!(
            labels.iter().any(|(_, s)| s == "CPU + GPU"),
            "Power scope missing at {width}"
        );
        let total: f32 = plots.iter().map(Rect::width).sum();
        assert!(total >= width - 115., "Lost plot width at {width}");
        assert!(
            plots
                .iter()
                .all(|p| p.top() == plots[0].top() && p.bottom() == plots[0].bottom())
        );
    }
}

#[test]
fn changing_to_processes_while_paused_clears_the_container_snapshot() {
    let (ctx, mut app) = fixture();
    app.containers.set(vec![crate::containers::Engine {
        rows: vec![crate::containers::Container::default()],
        ..Default::default()
    }]);
    app.schedule.paused = true;
    app.table.pane = Pane::Containers;
    app.logic(&ctx);
    assert_eq!(app.containers.snapshot_counts(), (1, 0));
    app.table.pane = Pane::Processes;
    app.logic(&ctx);
    assert_eq!(app.containers.snapshot_counts(), (0, 0));
}

// Inspect the actual painted geometry. A helper that changes size one pass
// after a width change would be missed by testing the layout function alone.
fn readout_bounds(frame: &FullOutput) -> Rect {
    let pal = Skin::Night.palette();
    frame
        .shapes
        .iter()
        .fold(Rect::NOTHING, |bounds, item| match &item.shape {
            Shape::Rect(s) if s.fill == pal.readout_edge => bounds.union(s.rect),
            _ => bounds,
        })
}

pub(super) fn labels(frame: &FullOutput) -> impl Iterator<Item = (&str, Rect)> {
    text_in(&frame.shapes)
}

// Inspect the rendered sprite and its overlay in the full window. A test of
// the portrait alone would miss a switch disabled by the enclosing panel.
fn portrait(frame: &FullOutput) -> (Rect, usize, usize) {
    let (area, pose) = frame
        .shapes
        .iter()
        .find_map(|item| {
            let Shape::Mesh(mesh) = &item.shape else {
                return None;
            };
            if mesh.texture_id == TextureId::default() || mesh.vertices.len() != 4 {
                return None;
            }
            let r = mesh.calc_bounds();
            (r.width() >= 280. && (r.height() - r.width() * 56. / 160.).abs() < 1.)
                .then(|| (r, (mesh.vertices[0].uv.y * 5.).round() as usize))
        })
        .expect("Byte's portrait should be on screen");
    let overlay = frame
        .shapes
        .iter()
        .filter_map(|item| match &item.shape {
            Shape::Mesh(m) if item.clip_rect == area && m.texture_id == TextureId::default() => {
                Some(m.vertices.len())
            }
            _ => None,
        })
        .sum();
    (area, pose, overlay)
}

#[test]
fn portraits_introduce_each_guide_and_return_to_updates_with_motion_off() {
    for size in [vec2(1510., 930.), vec2(960., 680.)] {
        let (ctx, mut app) = launch_fixture(true, "byte");
        if size.x < 1300. {
            app.dialog = Some(Dialog::Guide);
        }
        // The compact guide spends its first frame measuring the modal.
        render(&ctx, &mut app, size, vec![]);
        for theme in Skin::ALL {
            app.theme = theme.design();
            theme.install(&ctx);
            let guide = theme.guide();
            let idle = render(&ctx, &mut app, size, vec![]);
            let area = portrait(&idle).0;
            click_at(&ctx, &mut app, size, area.center());
            let greeting = render(&ctx, &mut app, size, vec![]);
            assert!(
                labels(&greeting).any(|(s, _)| s == guide.hello()),
                "{theme:?} at {size:?}"
            );
            assert_eq!(portrait(&greeting).1, 0);
            click_at(&ctx, &mut app, size, area.center());
            let resumed = render(&ctx, &mut app, size, vec![]);
            assert!(!labels(&resumed).any(|(s, _)| s == guide.hello()));
        }
    }
}

#[test]
fn byte_reacts_independently_of_smooth_charts_in_both_layouts() {
    for size in [vec2(1510., 1220.), vec2(960., 630.)] {
        let (ctx, mut app) = fixture_with_still(false);
        app.motion = false;
        app.byte_reactions = true;
        app.schedule.millis = 5000;
        app.window = 3600;
        app.set_advisor(&ctx, true);
        if size.x < 1300. {
            app.dialog = Some(Dialog::Guide);
        }
        for _ in 0..3 {
            let _ = render(&ctx, &mut app, size, vec![Event::PointerGone]);
        }
        let (area, _, idle) = portrait(&render(&ctx, &mut app, size, vec![]));
        let pos = area.center();
        let moved = |p| vec![Event::PointerMoved(p)];
        let (_, pose, waving) = portrait(&render(&ctx, &mut app, size, moved(pos)));
        assert_eq!(pose, 1, "Byte should wave at {size:?}");
        assert!(waving > idle);
        let press = |pressed| {
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]
        };
        let _ = render(&ctx, &mut app, size, press(true));
        let (_, pose, greeting) = portrait(&render(&ctx, &mut app, size, press(false)));
        assert_eq!(pose, 1);
        assert!(greeting > waving, "click should add the heart");
        assert_eq!(app.transition, 1.);
        assert_eq!(app.schedule.millis, 5000);
    }
}

#[test]
fn byte_reactions_can_be_switched_off_without_changing_charts() {
    let (ctx, mut app) = fixture_with_still(false);
    app.monitor.set_advisor(true);
    let size = vec2(960., 630.);
    app.motion = true;
    app.byte_reactions = true;
    app.dialog = Some(Dialog::Settings);
    for _ in 0..3 {
        let _ = render(&ctx, &mut app, size, vec![]);
    }
    let settings = render(&ctx, &mut app, size, vec![]);
    let line = labels(&settings)
        .find(|(s, _)| *s == "Byte reactions")
        .unwrap()
        .1
        .center()
        .y;
    let pos = labels(&settings)
        .find(|(s, r)| *s == "Off" && (r.center().y - line).abs() < 2.)
        .unwrap()
        .1
        .center();
    assert!(app.byte_reactions);
    for pressed in [true, false] {
        let _ = render(
            &ctx,
            &mut app,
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
    assert!(app.motion && !app.byte_reactions);
    app.dialog = Some(Dialog::Guide);
    for _ in 0..3 {
        let _ = render(&ctx, &mut app, size, vec![]);
    }
    let (area, _, _) = portrait(&render(&ctx, &mut app, size, vec![]));
    let (_, pose, overlay) = portrait(&render(
        &ctx,
        &mut app,
        size,
        vec![Event::PointerMoved(area.center())],
    ));
    assert_eq!((pose, overlay), (0, 0));
    let (_, still) = fixture_with_still(true);
    assert!(!still.motion && !still.byte_reactions);
}

#[test]
fn byte_keeps_the_selected_app_when_greeted_and_can_return_to_highlights() {
    use crate::patterns::{Finding, Kind, Reports};
    let (ctx, mut app) = fixture();
    let size = vec2(1300., 630.);
    app.motion = true;
    app.byte_reactions = true;
    app.set_advisor(&ctx, true);
    populate(&mut app, 122);
    let mut reports = Reports::default();
    for report in &mut reports {
        report.covered = 60.;
        for (pid, name, mean) in [(122, "Render.exe", 30.), (123, "PaintBox.exe", 19.)] {
            report.findings.push(Finding {
                name: name.into(),
                pid,
                started: 1,
                observed: 60.,
                kind: Kind::SustainedCpu { mean },
            });
        }
    }
    app.byte.set_patterns(reports);
    let _ = render(&ctx, &mut app, size, vec![]);
    let idle = render(&ctx, &mut app, size, vec![]);
    let at = |frame: &FullOutput, label: &str| {
        labels(frame)
            .find(|(s, _)| *s == label)
            .unwrap_or_else(|| panic!("missing {label}"))
            .1
            .center()
    };
    let mut click = |pos| {
        for pressed in [true, false] {
            let _ = render(
                &ctx,
                &mut app,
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
        render(&ctx, &mut app, size, vec![Event::PointerGone])
    };
    let patterns = click(at(&idle, "APP PATTERNS"));
    assert!(labels(&patterns).any(|(s, _)| s.starts_with("Running apps only")));
    let selected = click(at(&patterns, "PaintBox.exe"));
    let shows_choice = |frame: &FullOutput| {
        labels(frame).any(|(s, _)| s.contains("PaintBox.exe (123)") && s.contains("19.0%"))
    };
    assert!(shows_choice(&selected));
    let greeted = click(pos2(1145., 155.));
    assert!(shows_choice(&greeted));
    let highlights = click(at(&greeted, "HIGHLIGHTS"));
    assert!(labels(&highlights).any(|(s, _)| s == "Avg load"));
    assert!(!shows_choice(&highlights));
}

fn readout_labels(frame: &FullOutput, card: Rect) -> Vec<(&str, Rect)> {
    let pal = Skin::Night.palette();
    // Discard text painted under the card, e.g. a neighbouring graph's scale.
    let first = frame
        .shapes
        .iter()
        .position(|item| {
            matches!(
                &item.shape, Shape::Rect(s) if s.fill == pal.readout_edge
            )
        })
        .unwrap();
    text_in(&frame.shapes[first..])
        .filter(|(_, r)| card.contains(r.center()))
        .collect()
}

fn text_in(shapes: &[epaint::ClippedShape]) -> impl Iterator<Item = (&str, Rect)> {
    shapes.iter().filter_map(|item| {
        let Shape::Text(s) = &item.shape else {
            return None;
        };
        Some((s.galley.text(), Rect::from_min_size(s.pos, s.galley.size())))
    })
}

#[test]
fn readout_stays_fixed_across_units_gaps_and_latest_sample() {
    let pal = Skin::Night.palette();
    let (ctx, mut app) = fixture();
    let t = Instant::now();
    for (sec, rate) in [
        (0, Some(0)),
        (1, Some(0)),
        (2, Some(12 << 10)),
        (3, None),
        (4, Some(103 << 20)),
        (5, Some(8 << 30)),
    ] {
        let net = &mut app.sample.host.network;
        net.valid = rate.is_some();
        net.down_bps = rate.unwrap_or(0);
        app.history.push(t + Duration::from_secs(sec), &app.sample);
    }
    let size = vec2(960., 630.);
    let _ = render(&ctx, &mut app, size, vec![]);
    let initial = render(&ctx, &mut app, size, vec![]);
    let graph = initial
        .shapes
        .iter()
        .find_map(|item| match &item.shape {
            Shape::Rect(s) if s.fill == pal.inset && s.rect.contains(pos2(540., 346.)) => {
                Some(s.rect)
            }
            _ => None,
        })
        .unwrap();
    let mut bounds = None;
    for (fraction, expected) in [
        (0.1, "0 B/s"),
        (0.3, "12.0 KiB/s"),
        (0.54, "No sample"),
        (0.7, "103.0 MiB/s"),
        (0.97, "8.00 GiB/s"),
        (0.12, "0 B/s"),
    ] {
        let cursor = pos2(graph.left() + fraction * graph.width(), graph.center().y);
        let frame = render(&ctx, &mut app, size, vec![Event::PointerMoved(cursor)]);
        let card = readout_bounds(&frame);
        assert!(card.is_positive() && !card.intersects(graph));
        assert_eq!(card, *bounds.get_or_insert(card));
        let readings = readout_labels(&frame, card);
        assert!(
            readings.iter().any(|(s, _)| *s == expected),
            "{expected} missing: {readings:?}"
        );
        assert!(readings.iter().all(|(_, r)| card.contains_rect(*r)));
        assert_eq!(readings.len(), 5);
        if expected == "No sample" {
            assert_eq!(
                readings.iter().filter(|(s, _)| *s == format::DASH).count(),
                2
            );
        }
    }
    let gone = render(&ctx, &mut app, size, vec![Event::PointerGone]);
    assert_eq!(readout_bounds(&gone), Rect::NOTHING);
    let pos = graph.center();
    for pressed in [true, false] {
        let frame = render(
            &ctx,
            &mut app,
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
        assert_eq!(readout_bounds(&frame), Rect::NOTHING);
    }
    assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Network)));
}

#[test]
fn detail_readouts_keep_stats_in_place_for_all_instruments() {
    let (ctx, mut app) = fixture();
    ctx.global_style_mut(|s| s.animation_time = 0.);
    app.sample.power.cpu_temp_c = Some(64.);
    app.sample.power.temp_source = Some("Sensor");
    populate(&mut app, 122);
    let size = vec2(960., 630.);
    for kind in Instrument::ALL {
        app.dialog = Some(Dialog::Instrument(kind));
        for _ in 0..3 {
            let _ = render(&ctx, &mut app, size, vec![Event::PointerGone]);
        }
        let columns = |output: &FullOutput| {
            labels(output)
                .filter(|(s, _)| matches!(*s, "Current" | "Minimum" | "Average" | "Peak"))
                .map(|(_, r)| r)
                .collect::<Vec<_>>()
        };
        let idle = render(&ctx, &mut app, size, vec![]);
        let stats = columns(&idle);
        assert_eq!(stats.len(), 4);
        let mut previous = None;
        for x in [69., 197., 704., 893.] {
            let pos = pos2(x, 154.);
            let output = render(&ctx, &mut app, size, vec![Event::PointerMoved(pos)]);
            let slot = readout_bounds(&output);
            assert!(
                slot.is_positive() && !slot.contains(pos),
                "Missing readout for {kind:?} at {pos:?}"
            );
            assert_eq!(slot, *previous.get_or_insert(slot));
            assert_eq!(columns(&output), stats);
            assert!(stats.iter().all(|r| !r.intersects(slot)));
            let rows = readout_labels(&output, slot);
            assert_eq!(
                rows.len(),
                if kind == Instrument::Power { 4 } else { 3 },
                "{kind:?}: {rows:?}"
            );
            assert!(rows.iter().all(|(_, r)| slot.contains_rect(*r)));
        }
    }
}

#[test]
fn core_readout_stays_in_its_header_and_detail_scrubbing_works() {
    let (ctx, mut app) = fixture();
    ctx.global_style_mut(|s| s.animation_time = 0.);
    populate(&mut app, 122);
    let size = vec2(960., 630.);
    app.dialog = Some(Dialog::Instrument(Instrument::Cpu));
    let _ = render(&ctx, &mut app, size, vec![]);
    let idle = render(&ctx, &mut app, size, vec![]);
    let core = labels(&idle)
        .find(|(s, r)| *s == "00" && r.center().y > 400.)
        .unwrap()
        .1;
    let frame = render(
        &ctx,
        &mut app,
        size,
        vec![Event::PointerMoved(core.center())],
    );
    let header = readout_bounds(&frame);
    assert!(header.is_positive() && header.height() <= 26. && header.bottom() <= core.top());
    assert!(
        readout_labels(&frame, header)
            .iter()
            .any(|(s, _)| *s == "Core 00")
    );
    for (s, r) in labels(&idle) {
        assert!(!r.intersects(header), "core readout covers {s}");
    }
    let pos = pos2(330., 154.);
    let pressed = render(
        &ctx,
        &mut app,
        size,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
    );
    let dragged = render(
        &ctx,
        &mut app,
        size,
        vec![Event::PointerMoved(pos2(730., 154.))],
    );
    let column = readout_bounds(&pressed);
    assert!(column.is_positive());
    assert_eq!(column, readout_bounds(&dragged));
    assert_ne!(
        readout_labels(&pressed, column)[0].0,
        readout_labels(&dragged, column)[0].0
    );
}

#[test]
fn cpu_and_power_graphs_share_width_above_and_below_the_core_strip() {
    let pal = Skin::Night.palette();
    let (ctx, mut app) = fixture();
    populate(&mut app, 12);
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        let idle = render(&ctx, &mut app, size, vec![Event::PointerGone]);
        let graphs: Vec<_> = idle
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                Shape::Rect(s)
                    if s.fill == pal.inset
                        && s.rect.left() < 40.
                        && s.rect.width() > 350.
                        && s.rect.height() > 40. =>
                {
                    Some(s.rect)
                }
                _ => None,
            })
            .collect();
        let [cpu, power] = graphs.as_slice() else {
            panic!("Expected two full-width graphs, got {graphs:?}");
        };
        assert_eq!(cpu.x_range(), power.x_range());
        let (_, title) = labels(&idle).find(|(s, _)| *s == "Load per core").unwrap();
        let y = title.center().y + 17.;
        assert!(cpu.bottom() < title.top() && y < power.top());
        let mut value_edge = None;
        for (i, pct) in [(0, 0.), (15, 9.2), (16, 86.), (31, 100.)] {
            app.sample.host.cores[i] = pct;
            let x = cpu.left() + cpu.width() * (i as f32 + 0.5) / 32.;
            let frame = render(&ctx, &mut app, size, vec![Event::PointerMoved(pos2(x, y))]);
            assert_eq!(readout_bounds(&frame), Rect::NOTHING);
            let row: Vec<_> = labels(&frame)
                .filter(|(_, r)| {
                    cpu.x_range().contains(r.center().x)
                        && (r.center().y - title.center().y).abs() < 2.
                })
                .collect();
            let (_, id) = row
                .iter()
                .find(|(s, _)| *s == format!("Core {i:02}"))
                .unwrap();
            let (_, value) = row
                .iter()
                .find(|(s, _)| *s == format!("{pct:.1}%"))
                .unwrap();
            assert_eq!(value.right(), *value_edge.get_or_insert(value.right()));
            assert!(id.right() < value.left());
            assert!(
                row.iter()
                    .filter(|(s, _)| s.starts_with("Avg") || s.starts_with("Peak"))
                    .all(|(_, r)| r.left() > value.right())
            );
        }
    }
}

#[test]
fn missing_cpu_temperature_keeps_layout_for_one_poll_only() {
    let (_, mut app) = fixture();
    let start = Instant::now();
    for (second, temp, visible) in [
        (0, Some(40.), true),
        (1, None, true),
        (2, None, false),
        (3, Some(41.), true),
        (30, None, false),
    ] {
        app.sample.power.temp_source = temp.map(|_| "CPU probe");
        app.sample.power.cpu_temp_c = temp;
        app.history
            .push(start + Duration::from_secs(second), &app.sample);
        assert_eq!(
            app.history.recent_temperature_source(),
            visible.then_some("CPU probe")
        );
    }
}

#[test]
fn missing_cpu_temperature_removes_the_plot_row_and_instructions() {
    let pal = Skin::Night.palette();
    let (ctx, mut app) = fixture();
    ctx.global_style_mut(|s| s.animation_time = 0.);
    let size = vec2(1350., 790.);
    app.sample.power.temp_source = Some("CPU probe");
    for temperature in [None, Some(65.), None] {
        app.sample.power.cpu_temp_c = temperature;
        populate(&mut app, 6);
        app.dialog = None;
        let home = render(&ctx, &mut app, size, vec![]);
        assert!(!labels(&home).any(|(s, _)| s == "—°C"));
        assert_eq!(
            labels(&home).any(|(s, _)| s == "65°C"),
            temperature.is_some()
        );
        app.dialog = Some(Dialog::Instrument(Instrument::Cpu));
        let _ = render(&ctx, &mut app, size, vec![]);
        let detail = render(&ctx, &mut app, size, vec![]);
        assert!(
            !labels(&detail)
                .any(|(s, _)| s.contains("Shared Memory") || s.contains("No CPU temperature"))
        );
        assert_eq!(
            labels(&detail).any(|(s, _)| s == "CPU temperature"),
            temperature.is_some()
        );
        assert_eq!(
            labels(&detail).any(|(s, _)| s.contains("CPU probe")),
            temperature.is_some()
        );
        let wide = detail.shapes.iter().any(|s| {
            matches!(&s.shape, Shape::Rect(r)
            if r.fill == pal.inset && r.rect.width() > 800. && r.rect.height() > 140.)
        });
        assert_eq!(wide, temperature.is_none());
    }
}

#[test]
fn isolated_peak_speaks_in_dock_and_in_compact_card_without_changing_conversation() {
    use crate::history::Metric;
    use chart::marker::{self, Scope};
    for width in [960., 1760.] {
        let (ctx, mut app) = advisor_fixture();
        let size = vec2(width, if width > 1000. { 930. } else { 630. });
        let start = Instant::now();
        for i in 0..=60 {
            let sample = &mut app.sample;
            let peak = i == 41;
            sample.host.cpu_pct = if peak { 82.7 } else { 4. };
            sample.host.processes[0].cpu_pct = if peak { 65.3 } else { 0.1 };
            sample.host.processes[0].name = if peak {
                "Compile".into()
            } else {
                "Other".into()
            };
            sample.host.network.down_bps = if i == 30 { 33 << 20 } else { 0 };
            sample.host.disk.write_bps = if i == 34 { 450 << 20 } else { 0 };
            sample.gpu.as_mut().unwrap().usage_pct = Some(if i == 25 { 92.3 } else { 0. });
            let at = start + Duration::from_secs(i);
            app.history.push(at, sample);
            app.byte.journal.push(at, sample, i > 0);
        }
        let _ = render(&ctx, &mut app, size, vec![]);
        let initial = render(&ctx, &mut app, size, vec![]);
        let inspect = |s: &str| {
            labels(&initial)
                .find(|(t, _)| *t == s)
                .unwrap_or_else(|| panic!("no {s} label at {width}"))
                .1
                .center()
        };
        for (label, metric, needle) in [
            ("82.7%", Metric::Cpu, "Compile led"),
            ("92.3%", Metric::Gpu, "GPU hit"),
            ("33.0 MiB/s", Metric::Download, "received"),
            ("450.0 MiB/s", Metric::Write, "written"),
        ] {
            let center = inspect(label);
            let shown = render(&ctx, &mut app, size, vec![Event::PointerMoved(center)]);
            let hover = marker::current(&ctx)
                .unwrap_or_else(|| panic!("no hover at {center:?} for {label}"));
            assert_eq!(hover.spike.metric, metric);
            assert!(hover.scope == Scope::Local);
            assert!(
                labels(&shown).any(|(s, _)| s.contains(needle)),
                "no {needle} at {width}"
            );
            let description = app.byte.describe(hover);
            assert!(description.contains("Quiet periods"));
            assert_eq!(description.contains("Compile"), metric == Metric::Cpu);
            for scope in [Scope::Swarm, Scope::Remote] {
                let foreign = app.byte.describe(marker::Highlight { scope, ..hover });
                assert!(!foreign.contains("Compile"));
            }
            if metric == Metric::Cpu {
                let mut moved = hover;
                moved.spike.at += Duration::from_millis(1);
                assert!(!app.byte.describe(moved).contains("Compile"));
                // A long paused timestamp needs its own line in the compact card.
                let paused = marker::Highlight {
                    scope: Scope::Swarm,
                    age: 3599.,
                    ..hover
                };
                let mut out = ctx.run_ui(RawInput::default(), |ui| {
                    app.byte.spike_card(ui.ctx(), paused, true);
                });
                out.textures_delta.clear();
                let name = labels(&out).find(|(s, _)| *s == "BYTE").unwrap().1;
                let time = labels(&out)
                    .find(|(s, _)| *s == "Swarm · 59m 59s before pause")
                    .unwrap()
                    .1;
                assert!(name.bottom() < time.top());
            }
            let gone = render(&ctx, &mut app, size, vec![Event::PointerGone]);
            assert!(marker::current(&ctx).is_none());
            assert!(!labels(&gone).any(|(s, _)| s.contains("Quiet periods")));
        }
        // The marker still selects its exact sample without an Advisor.
        app.set_advisor(&ctx, false);
        render(&ctx, &mut app, size, vec![]);
        let plain = render(&ctx, &mut app, size, vec![]);
        for (label, age) in [
            ("82.7%", 19.),
            ("92.3%", 35.),
            ("33.0 MiB/s", 30.),
            ("450.0 MiB/s", 26.),
        ] {
            let point = labels(&plain)
                .find(|(s, _)| *s == label)
                .unwrap()
                .1
                .center();
            let shown = render(&ctx, &mut app, size, vec![Event::PointerMoved(point)]);
            assert!(
                labels(&shown).any(|(s, _)| s == chart::hover_age(age)),
                "no readout for {label} at {width}"
            );
            // Check the value in the readout as well as the existing badge.
            assert!(
                labels(&shown).filter(|(s, _)| *s == label).count()
                    > labels(&plain).filter(|(s, _)| *s == label).count()
            );
            assert!(marker::current(&ctx).is_none());
            assert!(!labels(&shown).any(|(s, _)| s.contains("Quiet periods")));
        }
    }
}

#[test]
fn a_second_click_in_the_clear_history_slot_is_safe() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.dialog = Some(Dialog::Recording {
        from_settings: false,
    });
    render(&ctx, &mut app, size, vec![]);
    let out = render(&ctx, &mut app, size, vec![]);
    let pos = labels(&out)
        .find(|(s, _)| *s == "Clear history")
        .unwrap()
        .1
        .center();
    click_at(&ctx, &mut app, size, pos);
    let out = render(&ctx, &mut app, size, vec![]);
    assert!(app.confirm_clear);
    assert!(labels(&out).any(|(s, r)| s == "Delete all" && r.right() < pos.x - 70.));
    click_at(&ctx, &mut app, size, pos);
    assert!(!app.confirm_clear && app.recorder.clear_status().is_none());
}

#[test]
fn byte_input_and_quick_questions_stay_put_while_the_answer_changes() {
    let (ctx, mut app) = fixture();
    let size = vec2(1440., 900.);
    app.private = true;
    app.set_advisor(&ctx, true);
    let positions = |app: &mut App| {
        let out = render(&ctx, app, size, vec![]);
        let input = ctx.read_response(byte::input_id()).unwrap().rect;
        let prompts = ["Recap", "Task CPU", "Task RAM", "By agent", "Full list"].map(|name| {
            labels(&out)
                .find(|(s, _)| *s == name)
                .unwrap_or_else(|| panic!("missing {name}"))
                .1
        });
        (input, prompts)
    };
    render(&ctx, &mut app, size, vec![]);
    let fixed = positions(&mut app);
    for i in [1, 2, 3, 0] {
        click_at(&ctx, &mut app, size, fixed.1[i].center());
        assert_eq!(positions(&mut app), fixed);
        assert_eq!(app.byte.wants_tasks(), i != 0);
    }
    render(&ctx, &mut app, size, vec![key(Key::Space)]);
    assert!(app.schedule.paused);
    assert_eq!(positions(&mut app), fixed);
}

#[test]
fn closing_the_window_keeps_the_app_running_but_a_snapshot_still_exits() {
    for capturing in [false, true] {
        let (ctx, mut app) = fixture();
        if capturing {
            app.capture = Some(crate::ui::Capture {
                deadline: Instant::now() + Duration::from_secs(30),
                destination: None,
            });
        }
        let mut input = RawInput::default();
        input
            .viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .events
            .push(ViewportEvent::Close);
        let mut out = ctx.run_ui(input, |ui| app.logic(ui.ctx()));
        out.textures_delta.clear();
        let canceled = out.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::CancelClose);
        assert_eq!(canceled, !capturing);
    }
}

#[test]
fn a_chart_opens_the_whole_process_list_ranked_by_its_resource() {
    use crate::process::Column;
    for size in [vec2(960., 630.), vec2(1300., 720.), vec2(1760., 930.)] {
        for (kind, column) in [
            (Instrument::Cpu, Column::Cpu),
            (Instrument::Gpu, Column::Gpu),
            (Instrument::Memory, Column::Ram),
            (Instrument::Power, Column::Power),
            (Instrument::Network, Column::Net),
            (Instrument::Disk, Column::Read),
        ] {
            let (ctx, mut app) = fixture();
            app.local_tree = Some(crate::ui::tree::Panel::usage());
            app.table.search("nothing-matches".into());
            app.table.sort.desc = false;
            app.dialog = Some(Dialog::Instrument(kind));
            render(&ctx, &mut app, size, vec![]);
            render(&ctx, &mut app, size, vec![]);
            let out = render(&ctx, &mut app, size, vec![]);
            let bounds = |s: &str| {
                labels(&out)
                    .filter(|(t, _)| *t == s)
                    .last()
                    .unwrap_or_else(|| panic!("missing {s} for {column:?} at {size:?}"))
                    .1
            };
            let title = bounds(kind.style(Skin::Night.palette()).0);
            assert!(title.right() + 8. < bounds("Top processes").left());
            assert!(bounds("Top processes").right() < bounds("30s").left());
            click_label(&ctx, &mut app, size, "Top processes");
            assert!(app.dialog.is_none() && app.local_tree.is_none());
            assert_eq!(app.table.pane, Pane::Processes);
            assert_eq!((app.table.sort.column, app.table.sort.desc), (column, true));
            assert!(app.table.filter.is_empty());
        }
    }
}

#[test]
fn a_chart_opened_over_swarm_returns_to_this_macs_processes() {
    let (ctx, mut app) = fixture();
    let size = vec2(1440., 800.);
    app.set_dashboard(true);
    app.dialog = Some(Dialog::Instrument(Instrument::Memory));
    click_label(&ctx, &mut app, size, "Top processes");
    assert!(!app.swarm.combined());
    assert_eq!(app.table.pane, Pane::Processes);
}

#[test]
fn byte_opens_the_process_it_names() {
    use crate::patterns::{Finding, Kind, Reports};
    for size in [vec2(960., 630.), vec2(1300., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = fixture();
        app.set_advisor(&ctx, true);
        if size.x < 1300. {
            app.dialog = Some(Dialog::Guide);
        }
        populate(&mut app, 122);
        let mut reports = Reports::default();
        for report in &mut reports {
            report.covered = 60.;
            report.findings.push(Finding {
                name: "Render.exe".into(),
                pid: 122,
                started: 1,
                observed: 60.,
                kind: Kind::SustainedCpu { mean: 30. },
            });
        }
        app.byte.set_patterns(reports);
        app.byte.open_patterns();
        render(&ctx, &mut app, size, vec![]);
        let out = render(&ctx, &mut app, size, vec![]);
        let (_, name) = labels(&out)
            .filter(|(s, _)| *s == "Render.exe")
            .last()
            .unwrap();
        let (_, detail) = labels(&out)
            .find(|(s, r)| s.contains("  ·  ") && r.left() == name.left() && r.top() > name.top())
            .unwrap();
        let (_, value) = labels(&out)
            .find(|(_, r)| r.left() > name.right() && (r.center().y - name.center().y).abs() < 3.)
            .unwrap();
        assert!(detail.right() < value.right() - 17.);
        click_at(
            &ctx,
            &mut app,
            size,
            pos2(value.right() - 5., detail.center().y),
        );
        assert_eq!(app.dialog, Some(Dialog::Process(Identity::Process(122, 1))));
    }
}

#[test]
fn a_named_highlight_opens_one_match_or_filters_to_every_instance() {
    let (_, mut app) = fixture();
    populate(&mut app, 122);
    let name = app.table.active()[0].name.clone();
    let shared = app.table.active().iter().filter(|r| r.name == name).count() > 1;
    app.dialog = Some(Dialog::Guide);
    app.follow(crate::ui::byte::Lead::Name(name.clone()));
    assert_eq!(matches!(app.dialog, Some(Dialog::Process(_))), !shared);
    app.dialog = Some(Dialog::Guide);
    app.follow(crate::ui::byte::Lead::Name("Closed app".into()));
    assert!(app.dialog.is_none());
    assert_eq!(app.table.filter, "Closed app");
}

#[test]
fn glide_moves_charts_for_the_whole_interval_but_settles_readouts() {
    let (ctx, mut app) = fixture_with_still(false);
    let now = Instant::now();
    app.history = History::default();
    for age in [2000, 1000, 0] {
        let at = now - Duration::from_millis(age);
        app.history.push(at, &app.sample);
    }
    let progress = |app: &mut App, ms| {
        app.last_read = Some(now);
        app.transition(
            &ctx,
            now + Duration::from_millis(ms),
            app.chart_motion(&ctx),
        )
    };
    app.motion = true;
    app.motion_override = Motion::Smooth;
    assert_eq!(progress(&mut app, 500), (1., 1.));

    app.motion_override = Motion::Glide;
    let (early, readout) = progress(&mut app, 100);
    assert_eq!(early, 0.1);
    assert!(readout < 1.);
    let (middle, readout) = progress(&mut app, 500);
    assert_eq!(middle, 0.5);
    assert_eq!(readout, 1.);
    app.schedule.paused = true;
    assert_eq!(progress(&mut app, 500), (1., 1.));
    app.schedule.paused = false;

    app.dialog = Some(Dialog::Settings);
    assert_eq!(progress(&mut app, 500), (0.5, 1.));
    app.dialog = None;
    app.table.expanded = true;
    assert_eq!(progress(&mut app, 500), (1., 1.));
    app.table.expanded = false;

    // A late reading must not push the curve beyond its resting place.
    assert_eq!(progress(&mut app, 1500), (1., 1.));
    // There is no interval to scroll across after a gap in sampling.
    app.history.push(now + Duration::from_secs(60), &app.sample);
    assert_eq!(progress(&mut app, 500), (1., 1.));
}

#[test]
fn opening_a_panel_keeps_the_visible_dashboard_moving() {
    let (ctx, mut app) = fixture_with_still(false);
    let now = Instant::now();
    app.motion = true;
    app.motion_override = Motion::Glide;
    app.set_interval(&ctx, 5000);
    app.last_read = Some(now);
    for age in [10, 5, 0] {
        app.history
            .push(now - Duration::from_secs(age), &app.sample);
    }
    let check_glide = |app: &App, ms| {
        let at = app.last_read.unwrap() + Duration::from_millis(ms);
        let (position, _) = app.transition(&ctx, at, app.chart_motion(&ctx));
        let expected = ms as f32 / 5000.;
        assert!(
            (position - expected).abs() < 1e-5,
            "{:?}: {position} at {ms} ms",
            app.dialog
        );
    };
    let size = vec2(1370., 840.);
    render(&ctx, &mut app, size, vec![]);
    let frame = render(&ctx, &mut app, size, vec![]);
    let (_, cpu) = labels(&frame)
        .find(|(name, r)| *name == "CPU" && r.center().y > 80.)
        .unwrap();
    check_glide(&app, 1250);
    click_at(&ctx, &mut app, size, cpu.center());
    assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Cpu)));
    check_glide(&app, 1250);
    check_glide(&app, 2500);
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert_eq!(app.dialog, None);
    check_glide(&app, 2500);

    let check_frame = |app: &mut App| {
        app.last_read = Some(Instant::now());
        render(&ctx, app, size, vec![]);
        assert!(app.glide < 1.);
        check_glide(app, 2500);
    };
    click_label(&ctx, &mut app, size, "Worker-0.exe");
    assert_eq!(app.dialog, Some(Dialog::Process(Identity::Process(100, 0))));
    check_frame(&mut app);
    for dialog in [Dialog::Mac(0), Dialog::Settings, Dialog::Tree] {
        app.dialog = Some(dialog);
        check_glide(&app, 2500);
    }

    app.dialog = Some(Dialog::Report);
    check_glide(&app, 2500);
    // Freezing a task snapshot stops only the foreground charts.
    app.private = true;
    app.report.open_tasks();
    click_label(&ctx, &mut app, size, "Freeze");
    check_frame(&mut app);
    assert!(!app.report.tasks_live());
    assert_eq!(Motion::for_frame(&ctx), Motion::Glide);
    click_label(&ctx, &mut app, size, "Resume");
    check_frame(&mut app);
    assert!(app.report.tasks_live());
    assert_eq!(Motion::for_frame(&ctx), Motion::Glide);
    app.motion = false;
    assert_eq!(app.chart_motion(&ctx), Motion::Off);
    app.motion = true;
    app.schedule.paused = true;
    assert_eq!(app.chart_motion(&ctx), Motion::Off);
}

#[test]
fn meter_fills_ease_separately_from_the_plot_and_finish_before_the_next_sample() {
    for cadence in CADENCES {
        let (ctx, mut app) = fixture_with_still(false);
        let now = Instant::now();
        app.set_interval(&ctx, cadence);
        app.last_read = Some(now);
        app.history
            .push(now - Duration::from_millis(cadence), &app.sample);
        app.history.push(now, &app.sample);
        let progress =
            |app: &App, ms, mode| app.transition(&ctx, now + Duration::from_millis(ms), mode);
        assert_eq!(progress(&app, 100, Motion::Off), (1., 1.));
        assert_eq!(progress(&app, 225, Motion::Smooth), (1., 0.5));
        let (chart, meter) = progress(&app, 225, Motion::Glide);
        assert!(chart > 0. && chart < 1.);
        assert_eq!(meter, 0.5);
        for mode in [Motion::Smooth, Motion::Glide] {
            assert_eq!(progress(&app, 450, mode).1, 1.);
        }
        app.history.push(now + Duration::from_secs(60), &app.sample);
        for mode in [Motion::Smooth, Motion::Glide] {
            assert_eq!(progress(&app, 100, mode), (1., 1.));
        }
    }
}

#[test]
fn core_bars_only_connect_consecutive_readings_of_the_same_cores() {
    let (ctx, mut app) = fixture_with_still(false);
    let start = Instant::now();
    let send = |app: &App, tick, ready, cores: &[f32]| {
        let at = start + Duration::from_millis(tick * 500u64);
        let mut data = Sample::default();
        data.host.cpu_valid = ready;
        data.host.cores = cores.to_vec();
        app.monitor.send_test_sample(
            at,
            crate::telemetry::Update {
                data,
                at,
                time: SystemTime::now(),
                ready,
            },
        );
    };
    send(&app, 0, true, &[20., 50.]);
    app.logic(&ctx);
    // A quick pause/resume adds an unmeasured baseline inside the normal gap limit.
    send(&app, 1, false, &[]);
    app.logic(&ctx);
    send(&app, 2, true, &[25., 55.]);
    app.logic(&ctx);
    assert!(app.prior_cores.is_empty());
    send(&app, 3, true, &[30., 60.]);
    app.logic(&ctx);
    assert_eq!(app.prior_cores, [25., 55.]);
    send(&app, 4, true, &[35., 65.]);
    send(&app, 5, true, &[40., 70.]);
    app.logic(&ctx);
    assert!(app.prior_cores.is_empty());
    send(&app, 6, true, &[45.]);
    app.logic(&ctx);
    assert!(app.prior_cores.is_empty());
}

#[test]
fn glide_keeps_moving_when_the_refresh_interval_changes() {
    let (ctx, mut app) = fixture_with_still(false);
    let read = Instant::now();
    for at in [read - Duration::from_secs(1), read] {
        app.history.push(at, &app.sample);
    }
    app.last_read = Some(read);
    let progress = |app: &App, ms| {
        app.transition(&ctx, read + Duration::from_millis(ms), Motion::Glide)
            .0
    };
    assert_eq!(progress(&app, 250), 0.25);
    app.dialog = Some(Dialog::Instrument(Instrument::Cpu));
    app.set_interval(&ctx, 5000);
    assert_eq!(progress(&app, 250), 0.25);
    // Halfway from the switch to the new deadline, half the remaining
    // distance has scrolled. The old one-second deadline must not stop it.
    assert_eq!(progress(&app, 2625), 0.625);
    // A row may have drawn after the dialog captured its frame time.
    // Reading that earlier time must not undo the interval change.
    assert_eq!(progress(&app, 2624), 0.625);
    assert_eq!(progress(&app, 5000), 1.);

    let next = read + Duration::from_secs(5);
    app.history.push(next, &app.sample);
    app.last_read = Some(next);
    assert_eq!(progress(&app, 5250), 0.05);
    app.set_interval(&ctx, 500);
    assert_eq!(progress(&app, 5250), 0.05);
    assert_eq!(progress(&app, 5500), 1.);
}

#[test]
fn settings_offer_glide_without_changing_guide_reactions() {
    let (ctx, mut app) = fixture_with_still(false);
    let size = vec2(1370., 840.);
    let reactions = app.reactions_override;
    assert_eq!(app.motion_override, Motion::Glide);
    app.dialog = Some(Dialog::Settings);
    render(&ctx, &mut app, size, vec![]);
    let out = render(&ctx, &mut app, size, vec![]);
    assert!(!labels(&out).any(|(s, _)| matches!(
        s,
        "Refresh all hosts"
            | "History window"
            | "Edit Layout"
            | "Always on top"
            | "Apple silicon sensors"
            | "System"
            | "On"
    ) || s.ends_with(" reactions")));
    click_label(&ctx, &mut app, size, "Off");
    assert_eq!(app.motion_override, Motion::Off);
    assert!(!app.motion);
    click_label(&ctx, &mut app, size, "Smooth");
    assert_eq!(app.motion_override, Motion::Smooth);
    assert_eq!(app.motion, preferences::system_motion());
    click_label(&ctx, &mut app, size, "Glide");
    assert_eq!(app.motion_override, Motion::Glide);
    assert_eq!(app.motion, preferences::system_motion());
    assert_eq!(app.reactions_override, reactions);
}
