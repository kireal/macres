use super::*;
use crate::ui::{
    Dialog, Pane,
    tests::{check_delayed_snapshot, click_label, fixture, key, labels, render},
};
use serde_json::json;
use std::sync::mpsc;

fn samples() -> Fleets {
    let now = fleets::now_ms();
    serde_json::from_value(json!({
        "batch":{"schema_version":1,"observed_ms":now-1000,"workers":[{"id":"no-metrics","state":"running"}]},
        "night":{"schema_version":1,"observed_ms":now-400000,"workers":[{"id":"old","state":"running","cpu_pct":100,"cpus":2}]},
        "spot":{"schema_version":1,"label":"Training","observed_ms":now,"workers":[
            {"id":"i-alpha","label":"Shard A","state":"running","cpus":4,"cpu_pct":25},
            {"id":"i-beta","label":"Shard B","state":"running","cpus":4,"cpu_pct":100,"observed_ms":now-310000},
            {"id":"i-gamma","label":"Shard C","state":"pending"}
        ]}
    })).unwrap()
}

#[test]
fn export_waits_for_reports_and_redacts_all_display_names() {
    let (ctx, mut app) = fixture();
    let (tx, rx) = mpsc::channel();
    app.dialog = Some(Dialog::Fleets);
    app.fleets = Some(Panel {
        reader: Reader::pending(rx),
        ..Default::default()
    });
    let masked = mask(samples());
    let data = serde_json::to_string(&masked).unwrap();
    for word in [
        "batch",
        "spot",
        "Training",
        "i-alpha",
        "Shard",
        "no-metrics",
    ] {
        assert!(!data.contains(word));
    }
    assert_eq!(masked["Fleet 3"].workers[0].id, "Worker 01");
    check_delayed_snapshot(&ctx, &mut app, || tx.send(Ok(masked)).unwrap());
}

#[test]
fn filters_sort_and_selection_stay_inside_the_private_sheet() {
    for size in [vec2(960., 630.), vec2(1760., 930.)] {
        let (ctx, mut app) = fixture();
        app.dialog = Some(Dialog::Fleets);
        app.fleets = Some(Panel {
            reader: Reader::fixture(samples()),
            ..Default::default()
        });
        render(&ctx, &mut app, size, vec![]);
        let frame = render(&ctx, &mut app, size, vec![]);
        let has = |f: &FullOutput, expected: &str| labels(f).any(|(s, _)| s == expected);
        for word in [
            "Training",
            "Running 2",
            "1 fresh",
            "25.0%",
            "Stale 1",
            "i-alpha",
            "i-beta",
        ] {
            assert!(has(&frame, word), "missing {word} at {size:?}");
        }
        assert!(!app.can_mirror());
        click_label(&ctx, &mut app, size, "Stale 1");
        let frame = render(&ctx, &mut app, size, vec![]);
        assert!(has(&frame, "i-beta") && !has(&frame, "i-alpha"));
        click_label(&ctx, &mut app, size, "Running 2");
        click_label(&ctx, &mut app, size, "Age");
        let frame = render(&ctx, &mut app, size, vec![]);
        let y = |id: &str| labels(&frame).find(|(s, _)| *s == id).unwrap().1.top();
        assert!(y("i-beta") < y("i-alpha"));
        assert!(!has(&frame, "i-gamma"));
        click_label(&ctx, &mut app, size, "batch");
        let frame = render(&ctx, &mut app, size, vec![]);
        assert!(has(&frame, "no-metrics") && has(&frame, "No readings"));
        click_label(&ctx, &mut app, size, "night");
        let frame = render(&ctx, &mut app, size, vec![]);
        assert!(has(&frame, "old") && has(&frame, "0 fresh"));
        assert!(!app.swarm.combined());
        assert!(!app.can_mirror());
        click_label(&ctx, &mut app, size, "Personal");
        assert!(app.swarm.combined() && app.table.pane == Pane::Swarm);
        assert!(app.dialog.is_none() && app.fleets.is_none());
    }
}

#[test]
fn removal_or_first_open_shows_how_to_submit_a_report() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.dialog = Some(Dialog::Fleets);
    app.fleets = Some(Panel::empty_fixture());
    render(&ctx, &mut app, size, vec![]);
    let frame = render(&ctx, &mut app, size, vec![]);
    assert!(labels(&frame).any(|(s, _)| s.starts_with("macres swarm sync ")));
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert!(app.dialog.is_none() && app.fleets.is_none());
}

#[test]
fn refresh_preserves_the_selected_fleet_and_handles_renumbered_private_exports() {
    let size = vec2(960., 630.);
    for private in [false, true] {
        let (ctx, mut app) = fixture();
        app.dialog = Some(Dialog::Fleets);
        app.private = private;
        let reports = samples();
        let view = |data| Reader::fixture(if private { mask(data) } else { data });
        app.fleets = Some(Panel {
            reader: view(reports.clone()),
            ..Panel::default()
        });
        render(&ctx, &mut app, size, vec![]);
        let selected = |app: &crate::ui::App| app.fleets.as_ref().unwrap().selected.clone();
        assert_eq!(selected(&app), if private { "Fleet 3" } else { "spot" });
        if !private {
            click_label(&ctx, &mut app, size, "night");
        }
        let mut next = reports.clone();
        next.insert("aaa".to_owned(), reports["batch"].clone());
        app.fleets.as_mut().unwrap().reader = view(next.clone());
        render(&ctx, &mut app, size, vec![]);
        assert_eq!(selected(&app), if private { "Fleet 4" } else { "night" });
        next.remove("night");
        app.fleets.as_mut().unwrap().reader = view(next);
        render(&ctx, &mut app, size, vec![]);
        assert_eq!(selected(&app), if private { "Fleet 3" } else { "spot" });
    }
}
