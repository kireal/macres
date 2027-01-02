//! Follow dashboard actions through the actual hit targets, including a local pack.
use super::*;

#[test]
fn compact_guide_escape_clears_the_question_before_closing() {
    let (ctx, mut app) = advisor_fixture();
    let size = vec2(960., 630.);
    app.private = true;
    for design in designs() {
        app.theme = design.clone();
        design.install(&ctx);
        click_label(&ctx, &mut app, size, design.guide.name());
        assert_eq!(app.dialog, Some(Dialog::Guide));
        click_label(&ctx, &mut app, size, "30 min");
        assert_eq!(app.byte.window, 1800);
        let input = ctx.read_response(byte::input_id()).unwrap().rect;
        click_at(&ctx, &mut app, size, input.center());
        render(
            &ctx,
            &mut app,
            size,
            vec![Event::Text("unfinished question".into())],
        );
        render(&ctx, &mut app, size, vec![key(Key::Escape)]);
        assert_eq!(app.dialog, Some(Dialog::Guide));
        assert!(!ctx.memory(|m| m.has_focus(byte::input_id())));
        let out = render(&ctx, &mut app, size, vec![]);
        assert!(
            labels(&out).any(|(s, _)| s.starts_with("Ask ") && s.contains(design.guide.name()))
        );
        click_label(&ctx, &mut app, size, "Task RAM");
        let out = render(&ctx, &mut app, size, vec![]);
        assert!(labels(&out).any(|(s, _)| s == "TASKS BY AGENT"));
        click_label(&ctx, &mut app, size, design.guide.recap());
        let out = render(&ctx, &mut app, size, vec![]);
        assert!(labels(&out).any(|(s, _)| s == "HIGHLIGHTS"));
        render(&ctx, &mut app, size, vec![key(Key::Escape)]);
        assert!(app.dialog.is_none());
    }
}

#[test]
fn empty_charts_keep_grid_lines_clear_of_the_waiting_message() {
    let (ctx, mut app) = fixture();
    app.sample = Sample::default();
    app.table = Table::default();
    app.table.update(&mut app.sample, false);
    for design in designs() {
        app.theme = design.clone();
        design.install(&ctx);
        for size in [vec2(960., 630.), vec2(1300., 810.), vec2(1760., 930.)] {
            let out = render(&ctx, &mut app, size, vec![]);
            assert!(labels(&out).any(|(s, _)| s == "Process counters unavailable"));
            let mut count = 0;
            for (_, r) in labels(&out).filter(|(s, _)| *s == "Waiting for data") {
                count += 1;
                assert!(
                    !out.shapes.iter().any(|item| {
                        let Shape::Rect(line) = &item.shape else {
                            return false;
                        };
                        [design.axis, design.grid_x, design.grid_y].contains(&line.fill)
                            && line.rect.intersects(r)
                    }),
                    "line across {r:?} at {size:?} in {:?}",
                    design.key
                );
            }
            // The GPU tile displays a dedicated no-hardware message.
            assert_eq!(count, 5);
        }
    }
}

#[test]
fn local_tree_opens_with_whole_rows_and_keeps_the_process_sort() {
    use crate::process::Column;
    let (ctx, mut app) = fixture();
    app.private = true;
    app.set_advisor(&ctx, true);
    for design in designs() {
        app.theme = design.clone();
        design.install(&ctx);
        for size in [vec2(960., 630.), vec2(1300., 810.), vec2(1760., 930.)] {
            let click = |app: &mut App, label| click_label(&ctx, app, size, label);
            click(&mut app, "Write");
            assert_eq!(app.table.sort.column, Column::Write);
            let sort = app.table.sort;
            click(&mut app, "Tree");
            click(&mut app, "Branch RAM");
            let out = render(&ctx, &mut app, size, vec![]);
            let mut rows = 0;
            for item in &out.shapes {
                let Shape::Text(text) = &item.shape else {
                    continue;
                };
                // The branch totals sit above the name to make room for meters.
                // A sliver of the next total can appear even when its name is hidden.
                let label = text.galley.text();
                let worker = label.starts_with("Worker-");
                if !worker && !label.ends_with(" MiB") {
                    continue;
                }
                let r = Rect::from_min_size(text.pos, text.galley.size());
                if r.intersects(item.clip_rect) {
                    assert!(
                        item.clip_rect.contains_rect(r),
                        "partial row {r:?} at {size:?} in {:?}",
                        design.key
                    );
                    rows += usize::from(worker);
                }
            }
            assert!(rows >= 3);
            click(&mut app, "Usage");
            assert!(app.local_tree.as_ref().unwrap().is_usage());
            click(&mut app, "Tasks");
            assert!(app.local_tree.as_ref().unwrap().is_tasks());
            click(&mut app, "Process");
            assert!(app.local_tree.is_none());
            assert_eq!(app.table.sort, sort);
        }
    }
}

#[test]
fn percentage_tiles_keep_the_reading_right_and_the_facts_clear() {
    let (ctx, mut app) = fixture();
    let host = &mut app.sample.host;
    host.cpu_name = "Apple M4".into();
    host.topology = "6E + 4P".into();
    app.sample.power.cpu_temp_c = Some(69.);
    let gpu = app.sample.gpu.as_mut().unwrap();
    gpu.name = "Apple M4 · 10 cores".into();
    gpu.temp_c = Some(62.);
    for design in designs() {
        app.theme = design.clone();
        design.install(&ctx);
        for size in [
            vec2(740., 480.),
            vec2(960., 630.),
            vec2(1040., 760.),
            vec2(1480., 930.),
            vec2(2200., 1100.),
        ] {
            // The page follows the zoom that the app picks for the window.
            let frame = |app: &mut App| render(&ctx, app, size / ctx.zoom_factor(), vec![]);
            for _ in 0..4 {
                frame(&mut app);
            }
            let mut previous: Option<Vec<(String, f32)>> = None;
            for (pct, mhz) in [(100., 802), (9.9, 4460)] {
                app.sample.host.cpu_pct = pct;
                app.sample.host.freq_mhz = mhz;
                let gpu = app.sample.gpu.as_mut().unwrap();
                gpu.usage_pct = Some(pct);
                gpu.clock_mhz = Some(mhz);
                frame(&mut app);
                let out = frame(&mut app);
                let labels: Vec<_> = labels(&out).collect();
                // The Studio sidebar and process table repeat these names.
                let named = |name: &'static str| {
                    let same = move |s: &str| s.eq_ignore_ascii_case(name);
                    labels.iter().filter(move |(s, _)| same(s)).map(|(_, r)| *r)
                };
                let (y, starts) = named("cpu")
                    .find_map(|cpu| {
                        let y = cpu.center().y;
                        let beside = |name| {
                            named(name)
                                .find(|r| (r.center().y - y).abs() < 1. && r.left() > cpu.left())
                        };
                        Some((
                            y,
                            [cpu.left(), beside("gpu")?.left(), beside("memory")?.left()],
                        ))
                    })
                    .unwrap();
                let mut facts = vec![];
                for (i, start) in starts.into_iter().enumerate() {
                    let end = starts.get(i + 1).copied().unwrap_or(f32::INFINITY);
                    let mut row: Vec<_> = labels
                        .iter()
                        .filter(|(_, r)| (r.center().y - y).abs() < 8.)
                        .filter(|(_, r)| r.left() >= start && r.left() < end)
                        .collect();
                    row.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
                    let context = format!("{} {size:?} {row:?}", design.name);
                    for pair in row.windows(2) {
                        assert!(pair[0].1.right() <= pair[1].1.left() + 0.5, "{context}");
                    }
                    let last = row.last().unwrap();
                    assert!(last.0.ends_with('%') && last.1.right() < end, "{context}");
                    // The number grows leftward from a fixed edge.
                    facts.push(("%".into(), last.1.right().round()));
                    facts.extend(
                        row.iter()
                            .filter(|(s, _)| s.contains("°C") || s.contains("used"))
                            .map(|(s, r)| (s.to_string(), r.left())),
                    );
                }
                // Digits change every second. The details must not move with them.
                if let Some(previous) = &previous {
                    assert_eq!(previous, &facts, "{} {size:?}", design.name);
                }
                previous = Some(facts);
            }
        }
    }
}

#[test]
fn a_percentage_tile_lists_dropped_facts_in_its_tooltip() {
    let (ctx, mut app) = fixture();
    ctx.global_style_mut(|s| s.interaction.tooltip_delay = 0.);
    let size = vec2(960., 630.);
    app.sample.host.memory.used = 16 << 30;
    app.sample.host.memory.total = 24 << 30;
    let out = render(&ctx, &mut app, size, vec![]);
    let title = labels(&out)
        .filter(|(s, _)| s.eq_ignore_ascii_case("memory"))
        .map(|(_, r)| r)
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .unwrap();
    assert!(!labels(&out).any(|(s, _)| s.contains("unified")));
    let at = vec![Event::PointerMoved(title.center())];
    render(&ctx, &mut app, size, at);
    // egui waits for the pointer to come to rest.
    let mut shown = false;
    for _ in 0..30 {
        let out = render(&ctx, &mut app, size, vec![]);
        shown |= labels(&out).any(|(s, _)| s == "24.0 GiB unified   ·   16.0 GiB used");
    }
    assert!(shown);
}
