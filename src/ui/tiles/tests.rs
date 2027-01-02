use super::*;
use crate::ui::{
    App, Dialog, split,
    tests::{click_at, click_label, fixture, key, labels, render},
};

#[test]
fn validated_layout_round_trip_and_damage_rejection() {
    let layout = "disk:S,-network:M,-cpu:L,memory:L,power:S,gpu:M";
    assert_eq!(Tiles::parse(layout).unwrap().encode(), layout);
    for bad in [
        layout.replace("disk", "cpu"),
        layout.replace("memory", "ram"),
        layout.replace("network:M", "network:X"),
        layout.replace(",gpu:M", ""),
        format!("{layout},gpu:L"),
    ] {
        assert!(Tiles::parse(&bad).is_none());
    }
}

#[test]
fn sizes_keep_headers_visible_and_reclaim_unused_rows() {
    let mut tiles = Tiles::default();
    for width in [913., 940., 968., 1370., 2100.] {
        let area = rect(10., 69., width, 329.);
        let default = Tiles::default().cells(area, 190., 9.);
        let cpu = ((width - 18.) * 0.4375).round();
        assert_eq!(default[0].1.width(), cpu);
        assert_eq!(default[1].1.width(), ((width - 18. - cpu) * 0.5).round());
        for i in 0..3 {
            assert_eq!(default[i].1.x_range(), default[i + 3].1.x_range());
        }
        for n in 0..=6 {
            for (i, tile) in tiles.iter_mut().enumerate() {
                tile.visible = i < n;
            }
            for a in Size::ALL {
                for b in Size::ALL {
                    tiles[1].size = a;
                    tiles[2].size = b;
                    let mut previous = 0.;
                    for size in Size::ALL {
                        tiles[0].size = size;
                        let height = tiles.height(190., 130., 9.);
                        assert_eq!(height < 329., n < 4);
                        let area = area.with_max_y(area.top() + height);
                        let cells = tiles.cells(area, 190., 9.);
                        assert_eq!(cells.len(), n);
                        for (i, &(_, r)) in cells.iter().enumerate() {
                            assert!(area.contains_rect(r));
                            assert!(r.width() >= 230. && r.height() >= 130.);
                            assert!(cells[..i].iter().all(|(_, other)| !r.intersects(*other)));
                        }
                        if n != 0 {
                            let measure = cells[0].1.area();
                            assert!(measure > previous, "{width} {n} {a:?} {b:?} {size:?}");
                            previous = measure;
                            assert_eq!(cells.last().unwrap().1.max, area.max);
                        }
                    }
                }
            }
        }
    }
}

fn draft(app: &App) -> Tiles {
    app.tile_editor.as_ref().unwrap().layout()
}

fn pointer(pos: Pos2, button: PointerButton, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}

// Read hit targets from the frame just painted, even during a drag.
fn divider(ctx: &Context) -> Option<Rect> {
    ctx.interactive_rects_last_pass()
        .into_iter()
        .find(|r| r.width() > 880. && r.height() == 12.)
}

fn chart_dividers(ctx: &Context) -> Vec<Rect> {
    let bottom = divider(ctx).unwrap().center().y;
    ctx.interactive_rects_last_pass()
        .into_iter()
        .filter(|r| r.bottom() <= bottom && r.height() >= 130. && r.width() == 12.)
        .collect()
}

#[test]
fn dashboard_drag_previews_the_move_and_only_a_drop_commits() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    app.tiles[1].visible = false;
    app.table.search("Worker".into());
    let initial = app.tiles;
    render(&ctx, &mut app, size, vec![]);
    let chart = |i: Instrument| {
        ctx.read_response(initial.chart_id(Kind::Chart(i)))
            .unwrap()
            .rect
    };
    let from = chart(Instrument::Cpu).center();
    let disk = chart(Instrument::Disk);
    let to = disk.center();
    let list = divider(&ctx);
    let press = |pos, down| pointer(pos, PointerButton::Primary, down);
    for cancel in [true, false] {
        render(&ctx, &mut app, size, press(from, true));
        let preview = render(&ctx, &mut app, size, vec![Event::PointerMoved(to)]);
        assert_eq!(preview.platform_output.cursor_icon, CursorIcon::Grabbing);
        assert_eq!(app.tiles, initial);
        // The title moved into the bottom row, above the pointer's drag label.
        assert!(
            labels(&preview).any(|(s, r)| s == "CPU" && (disk.top()..to.y).contains(&r.center().y))
        );
        if cancel {
            render(&ctx, &mut app, size, vec![key(Key::Escape)]);
        }
        render(&ctx, &mut app, size, press(to, false));
        assert!(app.dialog.is_none() && app.tile_editor.is_none());
        assert_eq!(divider(&ctx), list);
        assert_eq!(app.table.filter, "Worker");
        if cancel {
            assert_eq!(app.tiles, initial);
        }
    }
    assert_eq!(
        app.tiles.encode(),
        "memory:M,-gpu:M,power:L,network:M,disk:M,cpu:L"
    );
    click_at(&ctx, &mut app, size, chart(Instrument::Cpu).center());
    assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Cpu)));
}

#[test]
fn chart_sizes_keep_order_hidden_presets_and_list_height_and_support_undo() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    app.tiles = Tiles::parse("disk:L,-gpu:S,power:S,memory:S,cpu:M,network:L").unwrap();
    for (tile, width) in app.tiles.iter_mut().zip([410, 0, 400, 416, 600, 638]) {
        tile.width = width;
    }
    app.list_height_delta = 31;
    let original = app.tiles;
    let expected = Tiles::parse("disk:M,-gpu:S,power:L,memory:M,cpu:L,network:M").unwrap();
    render(&ctx, &mut app, size, vec![]);
    let list = divider(&ctx);
    let reset = ctx
        .read_response(ViewportId::ROOT.root_ui_id().with("chart-sizes"))
        .unwrap()
        .rect
        .center();
    app.edit_layout();
    render(&ctx, &mut app, size, vec![]);
    click_at(&ctx, &mut app, size, reset);
    assert_eq!(draft(&app), expected);
    assert_eq!(app.tiles, original);
    click_label(&ctx, &mut app, size, "Undo");
    assert_eq!(draft(&app), original);
    click_label(&ctx, &mut app, size, "Cancel");
    click_at(&ctx, &mut app, size, reset);
    assert_eq!(app.tiles, expected);
    assert_eq!(divider(&ctx), list);
    assert_eq!(app.list_height_delta, 31);
}

#[test]
fn swarm_chart_drops_leave_the_process_card_and_local_layout_alone() {
    let (ctx, mut app) = fixture();
    app.set_dashboard(true);
    let size = vec2(960., 630.);
    app.swarm_tiles = Tiles::parse_swarm("processes:L,cpu:S,memory:L,disk:M,network:S").unwrap();
    let initial = app.swarm_tiles;
    render(&ctx, &mut app, size, vec![]);
    let center = |i| {
        ctx.read_response(initial.chart_id(Kind::Chart(i)))
            .unwrap()
            .rect
            .center()
    };
    let from = center(Instrument::Memory);
    let to = center(Instrument::Network);
    for dest in [pos2(85., 134.), pos2(500., 506.), to] {
        render(
            &ctx,
            &mut app,
            size,
            pointer(from, PointerButton::Primary, true),
        );
        render(&ctx, &mut app, size, vec![Event::PointerMoved(to)]);
        render(
            &ctx,
            &mut app,
            size,
            pointer(dest, PointerButton::Primary, false),
        );
        if dest != to {
            assert_eq!(app.swarm_tiles, initial);
        }
    }
    assert_eq!(
        app.swarm_tiles.encode(),
        "processes:L,cpu:S,disk:M,network:S,memory:L"
    );
    let reset = ctx
        .read_response(ViewportId::ROOT.root_ui_id().with("chart-sizes"))
        .unwrap();
    click_at(&ctx, &mut app, size, reset.rect.center());
    assert_eq!(
        app.swarm_tiles.encode(),
        "processes:L,cpu:M,disk:M,network:M,memory:M"
    );
    assert_eq!(app.tiles, Tiles::default());
}

#[test]
fn swarm_dividers_follow_chart_rows_and_the_docked_card() {
    let size = vec2(960., 630.);
    for layout in [
        "cpu:M,memory:M,disk:M,network:M,-processes:M",
        "cpu:M,memory:M,disk:M,network:M,processes:M",
        "processes:M,cpu:M,memory:M,disk:M,-network:M",
        "processes:M,cpu:M,-memory:M,-disk:M,-network:M",
    ] {
        let (ctx, mut app) = fixture();
        app.set_dashboard(true);
        let original = Tiles::parse_swarm(layout).unwrap();
        app.swarm_tiles = original;
        let drag = |app: &mut App, start: Pos2, offset: Vec2| {
            let end = start + offset;
            render(
                &ctx,
                app,
                size,
                pointer(start, PointerButton::Primary, true),
            );
            render(&ctx, app, size, vec![Event::PointerMoved(end)]);
            render(&ctx, app, size, pointer(end, PointerButton::Primary, false));
            render(&ctx, app, size, vec![]);
        };
        render(&ctx, &mut app, size, vec![]);
        let edges = chart_dividers(&ctx);
        let charts = original.shown_charts().len();
        assert_eq!(edges.len(), charts / 2 + usize::from(original.processes()));
        let list = divider(&ctx).unwrap().center();
        for edge in edges {
            drag(&mut app, edge.center(), vec2(13., 0.));
            let moved = edge.translate(vec2(13., 0.));
            assert!(chart_dividers(&ctx).contains(&moved), "{layout}");
            assert_ne!(app.swarm_tiles, original);
            assert_eq!(divider(&ctx).unwrap().center(), list);
            click_at(&ctx, &mut app, size, moved.center());
            render(&ctx, &mut app, size, vec![key(Key::Enter)]);
            assert_eq!(app.swarm_tiles, original);
        }
        if let Some(card) = original.card() {
            let border = chart_dividers(&ctx)
                .into_iter()
                .find(|r| r.height() >= 300.)
                .unwrap();
            drag(
                &mut app,
                border.center(),
                vec2(if card == 0 { 1000. } else { -1000. }, 0.),
            );
            let first = original.shown_charts()[0];
            let chart = ctx
                .read_response(original.chart_id(original[first].kind))
                .unwrap()
                .rect;
            assert_eq!(chart.width(), MIN_CHART_WIDTH, "{layout}");
            if charts == 1 {
                let mut resized = app.swarm_tiles;
                resized.preset(first, Size::Large);
                assert_eq!(resized[card].width, 0);
            }
        }
        drag(&mut app, list, vec2(0., -500.));
        let height = divider(&ctx).unwrap().center().y - 69. - CHART_GAP;
        assert_eq!(height, if original.processes() { 300. } else { 264. });
        for i in original.shown_charts() {
            let panel = ctx
                .read_response(original.chart_id(original[i].kind))
                .unwrap()
                .rect;
            assert!(panel.height() >= MIN_ROW && panel.width() >= MIN_CHART_WIDTH);
        }
        assert_eq!(app.list_height_delta, 0);
        assert_eq!(app.tiles, Tiles::default());
    }
}

#[test]
fn swarm_editor_paints_custom_card_steps_in_the_same_frame() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.set_dashboard(true);
    app.schedule.paused = true;
    app.swarm_tiles[4].width = 4000;
    app.edit_layout();
    app.swarm_editor.as_mut().unwrap().draft.selected = 4;
    let title_x = |out: FullOutput| {
        labels(&out)
            .find(|(s, _)| *s == "PROCESSES")
            .unwrap()
            .1
            .left()
    };
    let start = title_x(render(&ctx, &mut app, size, vec![]));
    let wider = title_x(render(&ctx, &mut app, size, vec![key(Key::Plus)]));
    assert_eq!(wider, start - WIDTH_STEP);
    assert_eq!(
        title_x(render(&ctx, &mut app, size, vec![key(Key::Minus)])),
        start
    );
}

#[test]
fn swarm_card_title_docks_without_reordering_or_resizing_charts() {
    let (ctx, mut app) = fixture();
    app.set_dashboard(true);
    let size = vec2(1280., 840.);
    render(&ctx, &mut app, size, vec![]);
    let grip = chart_dividers(&ctx)
        .into_iter()
        .find(|r| r.height() < 300.)
        .unwrap();
    click_at(&ctx, &mut app, size, grip.center());
    render(&ctx, &mut app, size, vec![key(Key::ArrowRight)]);
    let mut expected = app.swarm_tiles;
    assert_ne!(expected[0].width, 0);
    let start = ctx
        .read_response(expected.chart_id(Kind::Processes))
        .unwrap()
        .rect
        .center();
    let dest = ctx
        .read_response(expected.chart_id(Kind::Chart(Instrument::Cpu)))
        .unwrap()
        .rect
        .center();
    render(
        &ctx,
        &mut app,
        size,
        pointer(start, PointerButton::Primary, true),
    );
    render(&ctx, &mut app, size, vec![Event::PointerMoved(dest)]);
    assert_eq!(app.swarm_tiles, expected);
    render(
        &ctx,
        &mut app,
        size,
        pointer(dest, PointerButton::Primary, false),
    );
    expected.rotate_right(1);
    assert_eq!(app.swarm_tiles, expected);
    assert!(app.dialog.is_none());
}

#[test]
fn dragging_a_chart_divider_only_changes_its_two_neighbors() {
    let size = vec2(1280., 840.);
    for index in 0..4 {
        let (ctx, mut app) = fixture();
        render(&ctx, &mut app, size, vec![]);
        let before = chart_dividers(&ctx);
        assert_eq!(before.len(), 4);
        let list = divider(&ctx);
        let edge = before[index].center();
        // The same wide target covers both sides of the visible border.
        let start = edge + vec2([0., -5., 5., 0.][index], 0.);
        let press = |x, down| pointer(start + vec2(x, 0.), PointerButton::Primary, down);
        render(&ctx, &mut app, size, press(0., true));
        let i = index + index / 2;
        let panel = |i: usize| {
            ctx.read_response(app.tiles.chart_id(app.tiles[i].kind))
                .unwrap()
                .rect
        };
        let (left, right) = (panel(i), panel(i + 1));
        assert_eq!(edge, left.right_center());
        assert_eq!(right.left() - left.right(), CHART_GAP);
        assert_eq!(before[index].width(), 12.);
        for (travel, change) in [
            (-800., MIN_CHART_WIDTH - left.width()),
            (800., right.width() - MIN_CHART_WIDTH),
            (-41., -41.),
        ] {
            let out = render(
                &ctx,
                &mut app,
                size,
                vec![Event::PointerMoved(start + vec2(travel, 0.))],
            );
            assert_eq!(
                out.platform_output.cursor_icon,
                CursorIcon::ResizeHorizontal
            );
            let mut expected = before.clone();
            expected[index] = expected[index].translate(vec2(change, 0.));
            assert_eq!(chart_dividers(&ctx), expected);
            assert_eq!(divider(&ctx), list);
            assert_eq!(app.tiles, Tiles::default());
        }
        render(&ctx, &mut app, size, press(56., false));
        render(&ctx, &mut app, size, vec![]);
        let moved = chart_dividers(&ctx)[index].center();
        assert_eq!(moved, edge + vec2(56., 0.));
        assert_ne!(app.tiles, Tiles::default());
        assert!(app.dialog.is_none());
        for _ in 0..2 {
            click_at(&ctx, &mut app, size, moved);
        }
        assert_eq!(app.tiles, Tiles::default());
    }
}

#[test]
fn two_column_layout_keeps_widths_on_escape_and_supports_keyboard_reset() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    app.tiles[1].visible = false;
    app.tiles[4].visible = false;
    app.table.search("Worker".into());
    let original = app.tiles;
    render(&ctx, &mut app, size, vec![]);
    let grip = || chart_dividers(&ctx)[0].center();
    let start = grip();
    click_at(&ctx, &mut app, size, start);
    render(&ctx, &mut app, size, vec![key(Key::ArrowLeft)]);
    assert_eq!(grip(), start - vec2(16., 0.));
    let saved = app.tiles;
    render(
        &ctx,
        &mut app,
        size,
        pointer(grip(), PointerButton::Primary, true),
    );
    let moved = start + vec2(80., 0.);
    render(&ctx, &mut app, size, vec![Event::PointerMoved(moved)]);
    assert_eq!(grip(), moved);
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    render(
        &ctx,
        &mut app,
        size,
        pointer(moved, PointerButton::Primary, false),
    );
    assert_eq!(app.tiles, saved);
    assert_eq!(app.table.filter, "Worker");
    click_at(&ctx, &mut app, size, grip());
    render(&ctx, &mut app, size, vec![key(Key::Enter)]);
    assert_eq!(app.tiles, original);
    assert_eq!(grip(), start);
}

#[test]
fn saved_proportions_survive_a_narrow_window_and_yield_to_presets() {
    let mut tiles = Tiles::default();
    for (tile, width) in tiles.iter_mut().zip([800, 230, 230]) {
        tile.width = width;
    }
    let row = &[0, 1, 2];
    assert_eq!(tiles.row_widths(row, 900.), [440., 230., 230.]);
    assert_eq!(tiles.row_widths(row, 2520.), [1600., 460., 460.]);
    tiles[1].set_size(Size::Medium);
    assert_eq!(
        tiles.row_widths(row, 1260.),
        Tiles::default().row_widths(row, 1260.)
    );
}

#[test]
fn keyboard_steps_use_the_displayed_width_after_a_drag() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    render(&ctx, &mut app, size, vec![]);
    let start = chart_dividers(&ctx)[0].center();
    let end = pos2(40., start.y);
    render(
        &ctx,
        &mut app,
        size,
        pointer(start, PointerButton::Primary, true),
    );
    render(&ctx, &mut app, size, vec![Event::PointerMoved(end)]);
    render(
        &ctx,
        &mut app,
        size,
        pointer(end, PointerButton::Primary, false),
    );
    let custom = app.tiles;
    assert_eq!(custom[0].width, 230);
    app.edit_layout();
    let press = |app: &mut App, k| {
        render(&ctx, app, size, vec![key(k)]);
        draft(app)[0].width
    };
    assert_eq!(press(&mut app, Key::Minus), 230);
    assert_eq!(press(&mut app, Key::Plus), 246);
    assert_eq!(press(&mut app, Key::Minus), 230);
    assert_eq!(draft(&app), custom);
    render(
        &ctx,
        &mut app,
        size,
        vec![shortcut(Key::Z, Modifiers::COMMAND)],
    );
    assert_eq!(draft(&app)[0].width, 246);
    assert_eq!(app.tiles, custom);
}

#[test]
fn a_minimum_width_neighbor_does_not_block_the_resize_key() {
    let (ctx, mut app) = fixture();
    for (tile, width) in app.tiles.iter_mut().zip([230, 230, 782]) {
        tile.width = width;
    }
    app.edit_layout();
    render(&ctx, &mut app, vec2(1280., 840.), vec![key(Key::Plus)]);
    let row = draft(&app);
    assert_eq!([row[0].width, row[1].width, row[2].width], [246, 230, 766]);
}

#[test]
fn layout_changes_only_reset_rows_that_changed() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    for (tile, width) in app.tiles.iter_mut().zip([436, 330, 460, 651, 230, 345]) {
        tile.width = width;
    }
    let original = app.tiles;
    let apply = |edit| {
        let mut editor = Editor::new(original);
        editor.change(edit);
        editor.layout()
    };
    let mut edit = editor::Draft::new(original);
    edit.move_to(0, 1);
    let moved = apply(edit);
    assert!(moved[..3].iter().all(|t| t.width == 0));
    assert_eq!(moved[3..], original[3..]);
    edit = editor::Draft::new(original);
    edit.move_to(0, 3);
    assert!(apply(edit).iter().all(|t| t.width == 0));
    edit = editor::Draft::new(original);
    edit.layout[0].set_size(Size::Medium);
    let preset = apply(edit);
    assert!(preset[..3].iter().all(|t| t.width == 0));
    assert_eq!(preset[3..], original[3..]);
    edit = editor::Draft::new(original);
    edit.hide(5);
    let mut hidden = apply(edit);
    assert_eq!(hidden[..3], original[..3]);
    assert!(hidden[3..].iter().all(|t| t.width == 0));
    hidden[3].width = 700;
    hidden[4].width = 538;
    app.tile_editor = Some(Editor::new(hidden));
    render(&ctx, &mut app, size, vec![]);
    click_label(&ctx, &mut app, size, "DISK I/O");
    assert!(draft(&app)[5].visible);
    assert_eq!(draft(&app)[..3], original[..3]);
    assert!(draft(&app)[3..].iter().all(|t| t.width == 0));
}

#[test]
fn only_the_active_resize_edge_shows_a_grip() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    let idle = render(&ctx, &mut app, size, vec![]);
    let chart = chart_dividers(&ctx)[0].center();
    let list = divider(&ctx).unwrap().center();
    let grips = |frame: &FullOutput| {
        frame
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                Shape::Rect(r) if [vec2(3., 34.), vec2(56., 4.)].contains(&r.rect.size()) => {
                    Some(r.rect.center())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(grips(&idle).is_empty());
    for (edge, offset, cursor) in [
        (chart, vec2(-5., 40.), CursorIcon::ResizeHorizontal),
        (list, vec2(80., 5.), CursorIcon::ResizeVertical),
    ] {
        let pos = edge + offset;
        let hover = render(&ctx, &mut app, size, vec![Event::PointerMoved(pos)]);
        assert_eq!(hover.platform_output.cursor_icon, cursor);
        assert_eq!(grips(&hover), [edge]);
        let exit = render(&ctx, &mut app, size, vec![Event::PointerGone]);
        assert!(grips(&exit).is_empty());
        click_at(&ctx, &mut app, size, pos);
        let away = render(
            &ctx,
            &mut app,
            size,
            vec![Event::PointerMoved(pos2(160., 160.))],
        );
        assert!(grips(&away).is_empty());
    }
}

#[test]
fn list_divider_resizes_both_rows_live_and_commits_the_release_position() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    render(&ctx, &mut app, size, vec![]);
    let grip = || divider(&ctx).unwrap();
    let initial = grip();
    let start = initial.left_center() + vec2(72., 3.);
    let press = |pos, down| pointer(pos, PointerButton::Primary, down);
    render(&ctx, &mut app, size, press(start, true));
    for (travel, change) in [(-500., -118.), (500., 142.), (52., 52.), (-43., -43.)] {
        let p = start + vec2(0., travel);
        let out = render(&ctx, &mut app, size, vec![Event::PointerMoved(p)]);
        assert_eq!(out.platform_output.cursor_icon, CursorIcon::ResizeVertical);
        let left = ctx
            .interactive_rects_last_pass()
            .into_iter()
            .filter(|r| {
                r.left() == 15. && r.width() > 500. && r.width() < 600. && r.height() >= 130.
            })
            .collect::<Vec<_>>();
        let [cpu, power] = left[..] else {
            panic!("Unexpected chart targets {left:?}")
        };
        assert_eq!(grip().center().y, initial.center().y + change);
        assert_eq!(grip().center().y - power.bottom(), CHART_GAP);
        assert_eq!(power.top() - cpu.bottom(), CHART_GAP);
        assert!(cpu.height() >= 130. && power.height() >= 130.);
        assert_eq!(app.list_height_delta, 0);
    }
    render(&ctx, &mut app, size, press(start - vec2(0., 55.), false));
    assert_eq!(app.list_height_delta, 55);
    assert!(app.dialog.is_none());
    render(&ctx, &mut app, size, vec![]);
    let moved = grip();
    assert_eq!(moved.top(), initial.top() - 55.);
    for _ in 0..2 {
        click_at(&ctx, &mut app, size, moved.center());
    }
    assert_eq!(app.list_height_delta, 0);
}

#[test]
fn plots_never_shrink_as_taller_tiles_gain_axis_labels_and_meters() {
    let (ctx, mut app) = fixture();
    let mut previous = [0.; 6];
    let mut axes = 0;
    for height in 130..=225 {
        let h = height as f32;
        let area = rect(0., 0., 940., 2. * h + 9. + 300.);
        let mut frame = ctx.run_ui(RawInput::default(), |ui| {
            app.show_tiles(ui, area, h, h, 9.);
        });
        frame.textures_delta.clear();
        let visible = labels(&frame)
            .filter(|(text, r)| *text == "Now" && r.center().y < h)
            .count();
        assert!(visible >= axes, "Time labels vanished at {h} pt");
        axes = visible;
        let inset = palette(&ctx).inset;
        let mut plots = frame.shapes.iter().filter_map(|item| match &item.shape {
            Shape::Rect(shape)
                if shape.fill == inset
                    && shape.rect.width() > 200.
                    && shape.rect.height() > 35. =>
            {
                Some(shape.rect.height())
            }
            _ => None,
        });
        for last in &mut previous {
            let current = plots.next().unwrap();
            assert!(
                current >= *last,
                "Plot shrank from {last} to {current} at {h} pt"
            );
            *last = current;
        }
        assert!(plots.next().is_none());
    }
    assert_eq!(axes, 3);
}

#[test]
fn resizing_a_scrolled_list_keeps_the_first_process_in_view() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    app.table.navigate(1);
    app.table.navigate(300);
    render(&ctx, &mut app, size, vec![]);
    let mut first = None;
    for (delta, count) in [
        (-142, 3),
        (-81, 5),
        (-33, 7),
        (0, 8),
        (34, 9),
        (76, 10),
        (110, 11),
    ] {
        app.list_height_delta = delta;
        let frame = render(&ctx, &mut app, size, vec![]);
        let mut rows =
            labels(&frame).filter(|(s, r)| s.starts_with("Worker-") && r.center().y < 800.);
        let name = rows.next().unwrap().0;
        assert_eq!(name, first.get_or_insert_with(|| name.to_owned()));
        assert_eq!(rows.count() + 1, count);
    }
    // At the end of the list, expanding should reveal earlier processes immediately.
    app.table.navigate(1000);
    app.list_height_delta = -142;
    render(&ctx, &mut app, size, vec![]);
    app.list_height_delta = 110;
    let frame = render(&ctx, &mut app, size, vec![]);
    assert_eq!(
        labels(&frame)
            .filter(|(s, r)| s.starts_with("Worker-") && (461.0..798.).contains(&r.center().y))
            .count(),
        11
    );
}

#[test]
fn canceling_a_resize_keeps_the_filter_and_the_saved_height() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.table.search("Worker".into());
    app.list_height_delta = 120;
    render(&ctx, &mut app, size, vec![]);
    let start = divider(&ctx).unwrap().center();
    render(
        &ctx,
        &mut app,
        size,
        pointer(start, PointerButton::Primary, true),
    );
    render(
        &ctx,
        &mut app,
        size,
        vec![Event::PointerMoved(start + vec2(0., 120.))],
    );
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    render(
        &ctx,
        &mut app,
        size,
        pointer(start, PointerButton::Primary, false),
    );
    assert_eq!(app.table.filter, "Worker");
    assert_eq!(app.list_height_delta, 120);
    assert_eq!(divider(&ctx).unwrap().center(), start);
    // At this window size the saved adjustment is temporarily clamped.
    render(&ctx, &mut app, vec2(1760., 930.), vec![]);
    assert_eq!(
        divider(&ctx).unwrap().center().y,
        92. + 422. - 120. + CHART_GAP
    );
}

#[test]
fn keyboard_split_keeps_tab_controls_aligned_and_stays_out_of_other_layouts() {
    let (ctx, mut app) = fixture();
    let size = vec2(1280., 840.);
    let draw = |app: &mut App, keys| {
        render(&ctx, app, size, keys);
        divider(&ctx).map(|r| r.center().y)
    };
    let start = draw(&mut app, vec![]).unwrap();
    click_at(&ctx, &mut app, size, divider(&ctx).unwrap().center());
    assert!(ctx.memory(|m| m.has_focus(split::Divider::List.id())));
    for _ in 0..2 {
        draw(&mut app, vec![key(Key::ArrowUp)]);
    }
    assert!(app.table.selected().is_none());
    assert_eq!(app.list_height_delta, 62);
    draw(&mut app, vec![key(Key::ArrowDown)]);
    assert_eq!(app.list_height_delta, 31);
    assert_eq!(draw(&mut app, vec![key(Key::Enter)]), Some(start));
    draw(&mut app, vec![key(Key::ArrowUp)]);
    let saved = Some(start - 31.);
    assert_eq!(draw(&mut app, vec![key(Key::C)]), saved);
    assert_eq!(draw(&mut app, vec![key(Key::F)]), None);
    assert_eq!(draw(&mut app, vec![key(Key::F)]), saved);
    app.set_dashboard(true);
    assert_eq!(draw(&mut app, vec![]), Some(start));
    click_at(&ctx, &mut app, size, divider(&ctx).unwrap().center());
    assert_eq!(draw(&mut app, vec![key(Key::ArrowDown)]), Some(start + 31.));
    assert_eq!(app.swarm_list_height_delta, -31);
    assert_eq!(app.list_height_delta, 31);
    app.set_dashboard(false);
    app.edit_layout();
    assert_eq!(draw(&mut app, vec![]), None);
    app.finish_layout(Finish::Cancel);
    assert_eq!(draw(&mut app, vec![]), saved);
    for tile in app.tiles.iter_mut() {
        tile.visible = false;
    }
    assert_eq!(draw(&mut app, vec![]), None);
    app.tiles[0].visible = true;
    let single = app.tiles.height(225., 145., 12.);
    assert_eq!(draw(&mut app, vec![]), Some(92. + single - 31. + CHART_GAP));
}

#[test]
fn footer_drag_resize_hide_restore_and_reset_at_small_size() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.schedule.paused = true;
    app.table.expanded = true;
    click_label(&ctx, &mut app, size, "Layout");
    assert!(app.tile_editor.is_some() && !app.table.expanded && app.dialog.is_none());
    let frame = render(&ctx, &mut app, size, vec![]);
    let at = |s| {
        labels(&frame)
            .find(|(name, _)| *name == s)
            .unwrap()
            .1
            .center()
    };
    let from = at("CPU");
    let to = at("NETWORK");
    render(
        &ctx,
        &mut app,
        size,
        pointer(from, PointerButton::Primary, true),
    );
    let moving = render(&ctx, &mut app, size, vec![Event::PointerMoved(to)]);
    assert!(labels(&moving).any(|(s, _)| s == "Position 5 of 6"));
    assert_eq!(draft(&app), Tiles::default());
    assert_eq!(app.tiles, Tiles::default());
    render(
        &ctx,
        &mut app,
        size,
        pointer(to, PointerButton::Primary, false),
    );
    assert_eq!(draft(&app)[4].kind, Kind::Chart(Instrument::Cpu));
    assert_eq!(draft(&app)[0].kind, Kind::Chart(Instrument::Gpu));
    let frame = render(&ctx, &mut app, size, vec![]);
    let small = labels(&frame)
        .find(|(name, _)| *name == "S")
        .unwrap()
        .1
        .center();
    click_at(&ctx, &mut app, size, small);
    assert_eq!(draft(&app)[0].size, Size::Small);
    render(&ctx, &mut app, size, vec![]);
    let gpu = draft(&app).cells(rect(10., 112., 940., 286.), 147., CHART_GAP)[0].1;
    click_at(
        &ctx,
        &mut app,
        size,
        pos2(gpu.right() - 23., gpu.bottom() - 23.),
    );
    assert!(!draft(&app)[0].visible);
    let frame = render(&ctx, &mut app, size, vec![]);
    let add_gpu = labels(&frame)
        .find(|(s, r)| *s == "GPU" && r.top() < 140.)
        .unwrap()
        .1;
    click_at(&ctx, &mut app, size, add_gpu.center());
    assert!(draft(&app)[0].visible);
    assert_eq!(draft(&app)[0].size, Size::Small);
    click_label(&ctx, &mut app, size, "Done");
    assert!(app.tile_editor.is_none() && app.schedule.paused);
    render(&ctx, &mut app, size, vec![]);
    click_at(&ctx, &mut app, size, pos2(60., 110.));
    assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Gpu)));
    app.dialog = None;
    app.edit_layout();
    click_label(&ctx, &mut app, size, "Presets");
    click_label(&ctx, &mut app, size, "Reset");
    assert_eq!(draft(&app), Tiles::default());
    assert_eq!(app.tiles[0].kind, Kind::Chart(Instrument::Gpu));
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    assert!(app.tile_editor.is_none() && app.schedule.paused);
}

#[test]
fn move_controls_skip_hidden_tiles_and_themes_preserve_the_order_and_sizes() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.tiles = Tiles::parse("network:L,-cpu:M,gpu:S,memory:M,disk:L,-power:S").unwrap();
    app.edit_layout();
    let area = rect(10., 148., 940., 250.);
    for theme in Skin::ALL {
        app.dialog = Some(Dialog::Settings);
        click_label(&ctx, &mut app, size, theme.name());
        assert_eq!(app.theme.key, theme.into());
        app.dialog = None;
        let frame = render(&ctx, &mut app, size, vec![]);
        assert_eq!(labels(&frame).filter(|(s, _)| *s == "Size").count(), 4);
        assert!(app.tile_editor.is_some());
        assert_eq!(
            draft(&app).encode(),
            "network:L,-cpu:M,gpu:S,memory:M,disk:L,-power:S"
        );
        let first = draft(&app).cells(area, 121., CHART_GAP)[0].1.left_bottom();
        click_at(&ctx, &mut app, size, first + vec2(53., -23.));
        assert_eq!(
            draft(&app).encode(),
            "gpu:S,-cpu:M,network:L,memory:M,disk:L,-power:S"
        );
        render(&ctx, &mut app, size, vec![]);
        let moved = draft(&app).cells(area, 121., CHART_GAP)[1].1.left_bottom();
        click_at(&ctx, &mut app, size, moved + vec2(23., -23.));
        assert_eq!(
            draft(&app).encode(),
            "network:L,-cpu:M,gpu:S,memory:M,disk:L,-power:S"
        );
    }
}

#[test]
fn secondary_click_and_empty_layout_both_offer_editing() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    render(&ctx, &mut app, size, vec![]);
    let at = pos2(85., 95.);
    for pressed in [true, false] {
        render(
            &ctx,
            &mut app,
            size,
            pointer(at, PointerButton::Secondary, pressed),
        );
    }
    click_label(&ctx, &mut app, size, "Edit Layout");
    assert!(app.tile_editor.is_some());
    click_label(&ctx, &mut app, size, "Presets");
    click_label(&ctx, &mut app, size, "Processes only");
    click_label(&ctx, &mut app, size, "Done");
    click_label(&ctx, &mut app, size, "Edit Layout");
    click_label(&ctx, &mut app, size, "MEMORY");
    assert!(draft(&app)[2].visible);
    click_label(&ctx, &mut app, size, "Done");
    render(&ctx, &mut app, size, vec![key(Key::Num1)]);
    assert_eq!(app.dialog, Some(Dialog::Instrument(Instrument::Cpu)));
}

#[test]
fn narrow_tiles_fit_readings_in_either_row_in_every_theme() {
    let (ctx, mut app) = fixture();
    app.sample.power.cpu_watts = Some(153.7);
    app.sample.power.cpu_temp_c = Some(102.);
    app.sample.host.freq_mhz = 4250;
    app.sample.host.cpu_pct = 100.;
    app.sample.gpu.as_mut().unwrap().power_w = Some(528.6);
    app.sample.host.network.down_bps = (1 << 30) - 1;
    app.sample.host.network.up_bps = 103 << 20;
    app.sample.host.disk.read_bps = 1023 << 20;
    app.sample.host.disk.write_bps = 12 << 30;
    app.history.push(std::time::Instant::now(), &app.sample);
    for theme in Skin::ALL {
        theme.install(&ctx);
        for height in [130., 190., 224.] {
            let area = rect(0., 0., 940., height * 2. + 9.);
            for _ in 0..6 {
                app.tiles.rotate_left(1);
                for (i, tile) in app.tiles.iter_mut().enumerate() {
                    tile.size = if i % 3 == 0 { Size::Small } else { Size::Large };
                }
                let input = RawInput {
                    screen_rect: Some(area),
                    ..Default::default()
                };
                let mut frame = ctx.run_ui(input, |ui| {
                    let body = area.with_max_y(area.bottom() + 300.);
                    app.show_tiles(ui, body, height, height, 9.);
                });
                frame.textures_delta.clear();
                let mut seen = Vec::new();
                for (text, r) in labels(&frame).filter(|(s, _)| !s.is_empty()) {
                    assert!(
                        app.tiles
                            .panels(area, height, CHART_GAP)
                            .any(|(_, panel)| panel.expand(1.).contains_rect(r)),
                        "{text} {r:?} in {theme:?}"
                    );
                    let ink = r.shrink2(vec2(0.7, 3.));
                    for &(name, other) in &seen {
                        assert!(
                            !ink.intersects(other),
                            "{text:?} {ink:?} overlaps {name:?} {other:?} in {theme:?}"
                        );
                    }
                    seen.push((text, ink));
                }
            }
        }
    }
}

#[test]
fn editing_leaves_room_for_processes_and_all_restore_buttons_after_zoom() {
    let (ctx, mut app) = fixture();
    app.edit_layout();
    app.set_advisor(&ctx, true);
    for window in [vec2(740., 480.), vec2(1300., 810.), vec2(3840., 2160.)] {
        for _ in 0..3 {
            render(&ctx, &mut app, window / ctx.zoom_factor(), vec![]);
        }
        let size = window / ctx.zoom_factor();
        app.tile_editor = Some(Editor::new(Tiles::default()));
        let frame = render(&ctx, &mut app, size, vec![]);
        assert_eq!(labels(&frame).filter(|(s, _)| *s == "Size").count(), 6);
        assert!(labels(&frame).any(|(s, _)| s.contains("Worker-")));
        for tile in app.tile_editor.as_mut().unwrap().draft.layout.iter_mut() {
            tile.visible = false;
        }
        let frame = render(&ctx, &mut app, size, vec![]);
        let toolbar = labels(&frame).find(|(s, _)| *s == "Add back").unwrap().1;
        let names: Vec<_> = labels(&frame)
            .filter(|(_, r)| (r.center().y - toolbar.center().y).abs() < 2.)
            .collect();
        for tile in app.tiles.iter() {
            let title = tile.kind.style(&palette(&ctx)).0;
            let r = names.iter().find(|(s, _)| *s == title).unwrap().1;
            assert!(r.left() > toolbar.right() && r.right() < size.x);
        }
    }
}

fn shortcut(k: Key, mods: Modifiers) -> Event {
    let mut event = key(k);
    if let Event::Key { modifiers, .. } = &mut event {
        *modifiers = mods;
    }
    event
}

#[test]
fn keyboard_edit_history_is_scoped_reversible_and_independent_of_pause() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    let original = app.tiles;
    let press = |app: &mut App, event| {
        render(&ctx, app, size, vec![event]);
    };
    press(&mut app, shortcut(Key::L, Modifiers::COMMAND));
    press(&mut app, key(Key::ArrowRight));
    press(&mut app, shortcut(Key::ArrowRight, Modifiers::SHIFT));
    assert_eq!(draft(&app)[2].kind, Kind::Chart(Instrument::Gpu));
    let moved = draft(&app);
    press(&mut app, key(Key::Minus));
    assert_eq!(draft(&app)[2].size, Size::Small);
    press(&mut app, key(Key::Backspace));
    assert!(!draft(&app)[2].visible);
    press(&mut app, shortcut(Key::Z, Modifiers::COMMAND));
    assert!(draft(&app)[2].visible);
    press(
        &mut app,
        shortcut(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT),
    );
    assert!(!draft(&app)[2].visible);
    click_label(&ctx, &mut app, size, "Undo");
    click_label(&ctx, &mut app, size, "Undo");
    assert_eq!(draft(&app), moved);
    press(&mut app, key(Key::Plus));
    assert!(app.tile_editor.as_ref().unwrap().future.is_empty());
    assert_eq!(draft(&app)[2].size, Size::Large);
    press(&mut app, key(Key::Space));
    assert!(app.schedule.paused);
    let before = draft(&app);
    press(&mut app, key(Key::F));
    assert!(app.table.expanded);
    assert_eq!(app.tiles, original);
    press(&mut app, key(Key::F));
    assert_eq!(draft(&app), before);
    press(&mut app, key(Key::Escape));
    assert!(app.tile_editor.is_none() && app.schedule.paused);
    assert_eq!(app.tiles, original);
    click_label(&ctx, &mut app, size, "Layout");
    press(&mut app, key(Key::Minus));
    let last = draft(&app);
    press(&mut app, shortcut(Key::Enter, Modifiers::COMMAND));
    assert!(app.tile_editor.is_none() && app.dialog.is_none());
    assert_eq!(app.tiles, last);
    assert_ne!(app.tiles, original);
}

#[test]
fn swarm_layout_keeps_tiles_readable_and_each_resize_step_distinct() {
    for width in [906., 940., 1500.] {
        for left in [false, true] {
            for mask in 0..32 {
                let mut tiles = Tiles::swarm();
                if left {
                    tiles.rotate_right(1);
                }
                for (i, tile) in tiles.iter_mut().enumerate() {
                    tile.visible = mask & (1 << i) != 0;
                }
                for i in 0..tiles.len() {
                    if !tiles[i].visible {
                        continue;
                    }
                    for other in Size::ALL {
                        for tile in tiles.iter_mut() {
                            tile.size = other;
                        }
                        let mut prev = 0.;
                        for size in Size::ALL {
                            tiles[i].size = size;
                            let area = rect(15., 92., width, tiles.height(190., 130., 12.));
                            let cells = tiles.cells(area, 190., 12.);
                            assert_eq!(cells.len(), tiles.iter().filter(|t| t.visible).count());
                            for (n, &(j, r)) in cells.iter().enumerate() {
                                assert!(area.contains_rect(r), "{tiles:?} {r:?}");
                                assert!(cells[..n].iter().all(|(_, other)| !r.intersects(*other)));
                                if tiles[j].kind == Kind::Processes {
                                    assert!(r.width() >= 326. && r.height() >= 300.);
                                    assert_eq!(r.left() == area.left(), left || cells.len() == 1);
                                } else {
                                    assert!(
                                        r.width() >= 230. && r.height() >= 130.,
                                        "{tiles:?} {r:?}"
                                    );
                                }
                                if i == j {
                                    assert!(r.area() > prev, "{width} {tiles:?} {i} {r:?}");
                                    prev = r.area();
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn swarm_layout_drag_resize_and_context_menu_target_the_process_card() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.set_dashboard(true);
    click_label(&ctx, &mut app, size, "Layout");
    let card = |id| {
        ctx.read_response(ViewportId::ROOT.root_ui_id().with((id, Kind::Processes)))
            .unwrap()
            .rect
    };
    let drag = |app: &mut App, from, to| {
        render(&ctx, app, size, pointer(from, PointerButton::Primary, true));
        render(&ctx, app, size, vec![Event::PointerMoved(to)]);
        render(&ctx, app, size, pointer(to, PointerButton::Primary, false));
        // Hit testing stays on the original cells through release.
        render(&ctx, app, size, vec![]);
        render(&ctx, app, size, vec![]);
    };
    render(&ctx, &mut app, size, vec![]);
    let start = card("move-tile");
    drag(&mut app, start.center(), pos2(115., 177.));
    assert!(
        card("move-tile").right() < start.left(),
        "after {:?}, before {start:?}",
        card("move-tile")
    );
    let grip = card("resize-tile").center();
    drag(&mut app, grip, grip + vec2(90., 0.));
    assert!(card("move-tile").width() > start.width());
    click_label(&ctx, &mut app, size, "Done");
    assert_eq!(app.swarm_tiles[0].kind, Kind::Processes);
    assert_eq!(app.swarm_tiles[0].size, Size::Large);
    for down in [true, false] {
        render(
            &ctx,
            &mut app,
            size,
            pointer(pos2(75., 90.), PointerButton::Secondary, down),
        );
    }
    click_label(&ctx, &mut app, size, "Hide PROCESSES");
    assert!(!app.swarm_editor.as_ref().unwrap().layout().processes());
    click_label(&ctx, &mut app, size, "Cancel");
    assert!(app.swarm_tiles.processes());
    assert_eq!(app.swarm_tiles[0].size, Size::Large);
}

#[test]
fn swarm_and_local_edits_keep_separate_drafts_and_shortcuts() {
    let (ctx, mut app) = crate::ui::tests::launch_fixture(true, "");
    let size = vec2(960., 630.);
    app.edit_layout();
    render(&ctx, &mut app, size, vec![key(Key::Delete)]);
    let local = draft(&app);
    app.set_dashboard(true);
    render(
        &ctx,
        &mut app,
        size,
        vec![shortcut(Key::L, Modifiers::COMMAND)],
    );
    assert!(app.swarm_dashboard() && app.swarm_editor.is_some());
    let current = |app: &App| app.swarm_editor.as_ref().unwrap().layout();
    click_label(&ctx, &mut app, size, "Presets");
    click_label(&ctx, &mut app, size, "All tiles");
    assert!(current(&app).processes());
    click_label(&ctx, &mut app, size, "Undo");
    assert!(!current(&app).processes());
    click_label(&ctx, &mut app, size, "Redo");
    assert!(current(&app).processes());
    render(&ctx, &mut app, size, vec![key(Key::Minus)]);
    assert_eq!(current(&app)[0].size, Size::Small);
    app.set_dashboard(false);
    assert_eq!(draft(&app), local);
    click_label(&ctx, &mut app, size, "Cancel");
    app.set_dashboard(true);
    render(
        &ctx,
        &mut app,
        size,
        vec![shortcut(Key::Enter, Modifiers::COMMAND)],
    );
    assert!(app.swarm_tiles.processes() && app.swarm_editor.is_none());
    assert_eq!(app.swarm_tiles[0].size, Size::Small);
    assert_eq!(app.tiles, Tiles::default());
    click_label(&ctx, &mut app, size, "Layout");
    click_label(&ctx, &mut app, size, "Presets");
    click_label(&ctx, &mut app, size, "Hosts only");
    click_label(&ctx, &mut app, size, "Done");
    assert!(app.swarm_tiles.iter().all(|t| !t.visible));
    click_label(&ctx, &mut app, size, "Edit Layout");
    click_label(&ctx, &mut app, size, "Presets");
    click_label(&ctx, &mut app, size, "Reset");
    click_label(&ctx, &mut app, size, "Done");
    assert_eq!(app.swarm_tiles, Tiles::swarm());
}

#[test]
fn a_drag_previews_real_history_and_records_only_the_drop() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    let start = std::time::Instant::now();
    for i in 0..12 {
        app.history
            .push(start + std::time::Duration::from_secs(i), &app.sample);
    }
    app.edit_layout();
    let initial = render(&ctx, &mut app, size, vec![]);
    assert!(labels(&initial).any(|(s, _)| s == "66.5%"));
    let cpu = app
        .tiles
        .cells(rect(10., 112., 940., 286.), 147., CHART_GAP)[0]
        .1;
    let from = pos2(cpu.right() - 5., cpu.center().y);
    render(
        &ctx,
        &mut app,
        size,
        pointer(from, PointerButton::Primary, true),
    );
    for (dx, label) in [(110., "Size M"), (190., "Size S"), (95., "Size M")] {
        let frame = render(
            &ctx,
            &mut app,
            size,
            vec![Event::PointerMoved(from - vec2(dx, 0.))],
        );
        assert!(labels(&frame).any(|(s, _)| s == label), "{label}");
        assert_eq!(draft(&app), Tiles::default());
        assert!(app.tile_editor.as_ref().unwrap().past.is_empty());
    }
    render(
        &ctx,
        &mut app,
        size,
        pointer(from - vec2(95., 0.), PointerButton::Primary, false),
    );
    assert_eq!(draft(&app)[0].size, Size::Medium);
    assert_eq!(app.tile_editor.as_ref().unwrap().past.len(), 1);
    click_label(&ctx, &mut app, size, "Undo");
    assert_eq!(draft(&app), Tiles::default());
    click_label(&ctx, &mut app, size, "Redo");
    assert_eq!(draft(&app)[0].size, Size::Medium);
    let before = draft(&app);
    render(
        &ctx,
        &mut app,
        size,
        pointer(cpu.center(), PointerButton::Primary, true),
    );
    let away = pos2(542., 301.);
    render(&ctx, &mut app, size, vec![Event::PointerMoved(away)]);
    render(&ctx, &mut app, size, vec![key(Key::Escape)]);
    render(
        &ctx,
        &mut app,
        size,
        pointer(away, PointerButton::Primary, false),
    );
    assert_eq!(draft(&app), before);
    click_label(&ctx, &mut app, size, "Cancel");
    assert_eq!(app.tiles, Tiles::default());
    assert_eq!(app.history.elapsed_seconds(), 11);
}

#[test]
fn context_actions_target_the_clicked_tile_and_can_be_canceled() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    for command in ["Hide NETWORK", "Large"] {
        render(&ctx, &mut app, size, vec![]);
        for down in [true, false] {
            render(
                &ctx,
                &mut app,
                size,
                pointer(pos2(510., 308.), PointerButton::Secondary, down),
            );
        }
        click_label(&ctx, &mut app, size, command);
        let tile = draft(&app)[4];
        if command == "Large" {
            assert_eq!(tile.size, Size::Large);
        } else {
            assert!(!tile.visible);
        }
        assert_eq!(app.tiles, Tiles::default());
        click_label(&ctx, &mut app, size, "Cancel");
        assert!(app.tile_editor.is_none());
        assert_eq!(app.tiles, Tiles::default());
    }
}

#[test]
fn keyboard_can_restore_any_hidden_tile_and_text_inputs_keep_shortcuts() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.edit_layout();
    render(&ctx, &mut app, size, vec![key(Key::Delete)]);
    render(&ctx, &mut app, size, vec![key(Key::Delete)]);
    let before = draft(&app);
    assert!(!before[0].visible && !before[1].visible);
    render(&ctx, &mut app, size, vec![key(Key::A)]);
    render(&ctx, &mut app, size, vec![key(Key::Tab)]);
    render(&ctx, &mut app, size, vec![key(Key::Enter)]);
    assert!(!draft(&app)[0].visible && draft(&app)[1].visible);
    assert!(app.dialog.is_none());
    app.table.search("typing".into());
    app.table.focus();
    render(&ctx, &mut app, size, vec![]);
    let before = draft(&app);
    render(&ctx, &mut app, size, vec![key(Key::Backspace)]);
    assert_eq!(draft(&app), before);
}

#[test]
fn preview_controls_and_values_fit_all_themes_and_tile_counts() {
    let (ctx, mut app) = fixture();
    let size = vec2(960., 630.);
    app.sample.host.cpu_pct = 100.;
    app.sample.host.network.down_bps = 982 << 20;
    app.sample.host.disk.read_bps = (1 << 30) - 1;
    app.history.push(std::time::Instant::now(), &app.sample);
    for theme in Skin::ALL {
        app.theme = theme.design();
        theme.install(&ctx);
        for count in 0..=6 {
            let mut layout = Tiles::parse("network:S,cpu:L,memory:L,disk:S,power:L,gpu:L").unwrap();
            for tile in &mut layout[count..] {
                tile.visible = false;
            }
            app.tile_editor = Some(Editor::new(layout));
            let frame = render(&ctx, &mut app, size, vec![]);
            let top = labels(&frame)
                .find(|(s, _)| *s == "Processes")
                .unwrap()
                .1
                .top();
            let mut seen = vec![];
            for (text, r) in
                labels(&frame).filter(|(s, r)| !s.is_empty() && r.top() >= 68. && r.bottom() < top)
            {
                let ink = r.shrink2(vec2(0.7, 3.));
                for &(name, other) in &seen {
                    assert!(
                        !ink.intersects(other),
                        "{text:?} {ink:?} overlaps {name:?} {other:?} in {theme:?} ({count} tiles)"
                    );
                }
                assert!(r.left() >= 0. && r.right() <= size.x);
                seen.push((text, ink));
            }
            assert_eq!(seen.iter().filter(|(s, _)| *s == "Size").count(), count);
        }
    }
}
