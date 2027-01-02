//! A single measured peak per panel. Use the path's exact animated
//! coordinate even when several thousand samples occupy a few pixels.
use super::*;
use crate::history::Spike;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::ui) enum Scope {
    Local,
    Remote,
    Swarm,
}

#[derive(Clone, Copy)]
pub(in crate::ui) struct Highlight {
    pub spike: Spike,
    pub scope: Scope,
    pub plot: Rect,
    pub age: f32,
    pub foreground: bool,
}

#[derive(Clone, Copy, Default)]
struct Hover {
    advisor: bool,
    highlight: Option<Highlight>,
}

fn key() -> Id {
    Id::unique("macres-chart-peak")
}
pub(in crate::ui) fn reset(ctx: &Context, advisor: bool) {
    ctx.data_mut(|d| {
        let hover = d.get_temp_mut_or_default::<Hover>(key());
        hover.advisor = advisor;
        hover.highlight = None;
    });
}
pub(in crate::ui) fn current(ctx: &Context) -> Option<Highlight> {
    ctx.data(|d| d.get_temp::<Hover>(key())?.highlight)
}

/// Align to device pixels. The slight bias settles exact halves, which would
/// otherwise round either way as a peak scrolls.
fn snap(at: Pos2, ppp: f32) -> Pos2 {
    (at * ppp + Vec2::splat(0.01)).round() / ppp
}

/// Lay out the whole badge on a fixed pixel grid. Move its finished vertices
/// together so neither the theme nor egui rounds away the glide. The plot's
/// clip and a label clamped against its edge stay put.
fn paint_label_at(p: &Painter, at: Pos2, glide: bool, draw: impl FnOnce(Pos2)) {
    if !glide {
        draw(at);
        return;
    }
    let start = p.ctx().graphics_mut(|g| g.entry(p.layer_id()).next_idx());
    draw(Pos2::ZERO);
    p.ctx().graphics_mut(|g| {
        let list = g.entry(p.layer_id());
        for i in start.0..list.next_idx().0 {
            list.mutate_shape(layers::ShapeIdx(i), |s| {
                s.transform_after_tessellation.translation = at.to_vec2();
            });
        }
    });
}

fn label_bounds(area: Rect, point: Pos2, size: Vec2, reserved: Rect, invert: bool) -> Option<Rect> {
    let safe = area.shrink(2.);
    if size.x > safe.width() || size.y > safe.height() {
        return None;
    }
    let left = (point.x - size.x * 0.5).clamp(safe.left(), safe.right() - size.x);
    let top = (point.y - size.y * 0.5).clamp(safe.top(), safe.bottom() - size.y);
    let space = 10.;
    let above = pos2(left, point.y - size.y - space);
    let below = pos2(left, (point.y + space).max(reserved.bottom() + 2.));
    // Keep negative peaks away from the mirrored chart’s center line.
    // Prefer the same side while a point scrolls past the plot midpoint.
    [
        if invert { below } else { above },
        pos2(point.x - size.x - space, top),
        pos2(point.x + space, top),
        if invert { above } else { below },
    ]
    .into_iter()
    .map(|origin| Rect::from_min_size(origin, size))
    .find(|r| safe.contains_rect(*r) && !r.intersects(reserved))
}

pub(super) fn show(
    ui: &Ui,
    p: &Painter,
    bounds: Rect,
    reserved: Rect,
    cursor: Option<Pos2>,
    trace: &Trace,
    plot: Plot,
) -> Option<(usize, f32, Pos2)> {
    let pal = palette(ui.ctx());
    let spike = trace.data.spike?;
    let index = spike.index;
    let age = trace.data.points[index].0;
    let point = plot.position(&Timeline::new(trace), index, spike.value);
    // Suppress an off-screen guard point and peaks dwarfed by a
    // second trace on the same axis.
    if !bounds.contains(point) || spike.value < plot.scale * 0.24 || bounds.height() < 22. {
        return None;
    }
    let glide = Motion::for_frame(ui.ctx()) == Motion::Glide;
    let align = |at| if glide { at } else { snap(at, plot.ppp) };
    let point = align(point);
    let color = trace.color;
    let font = mono(if bounds.width() < 180. { 10.5 } else { 11.5 });
    let galley = p.layout_no_wrap(format::metric(trace.metric, Some(spike.value)), font, color);
    let size = galley.size() + vec2(9., 4.);
    let label = label_bounds(bounds, point, size, reserved, plot.invert)
        .map(|r| Rect::from_min_size(align(r.min), size));
    let hot = cursor.is_some_and(|pt| {
        pt.distance_sq(point) <= 64. || label.is_some_and(|r| r.expand(2.).contains(pt))
    });
    let ink = if hot { pal.bright } else { color };
    if let Some(label) = label {
        let ends = [point, label.clamp(point)];
        let stroke = Stroke::new(1., blend(pal.edge, ink, 0.85));
        if glide {
            // Unlike an axis-aligned LineSegment, a path keeps subpixel endpoints.
            p.add(Shape::line(ends.to_vec(), stroke));
        } else {
            p.line_segment(ends, stroke);
        }
        paint_label_at(p, label.min, glide, |origin| {
            field(
                p,
                Rect::from_min_size(origin, size),
                blend(pal.edge, ink, if hot { 0.90 } else { 0.48 }),
                blend(pal.inset, color, 0.09),
            );
            p.galley(snap(origin + vec2(4.5, 2.), plot.ppp), galley, color);
        });
    }
    let box_size = if hot { 9. } else { 7. };
    let size = Vec2::splat(box_size);
    let marker = Rect::from_min_size(align(point - size * 0.5), size);
    for (r, color) in [
        (marker.expand(1.), pal.inset),
        (marker, ink),
        (marker.shrink(2.), pal.inset),
    ] {
        p.add(epaint::RectShape::filled(r, 0, color).with_round_to_pixels(!glide));
    }
    if !hot {
        return None;
    }
    // The label always snaps to the peak. Only an active guide replaces
    // the ordinary sample readout with its own explanation.
    ui.ctx().data_mut(|d| {
        let hover = d.get_temp_mut_or_default::<Hover>(key());
        if hover.advisor {
            hover.highlight = Some(Highlight {
                spike,
                scope: trace.scope,
                plot: bounds,
                age,
                foreground: ui.layer_id().order == Order::Foreground,
            });
        }
    });
    Some((index, age, point))
}

#[cfg(test)]
mod tests {
    use super::*;

    type IVec = (i32, i32);

    #[test]
    fn peak_labels_avoid_borders_peak_and_scale() {
        for w in [145., 205., 460.] {
            let g = rect(0., 0., w, 64.);
            let reserved = rect(1., 1., 57., 15.);
            for pt in [
                pos2(5., 4.),
                pos2(w * 0.5, 3.),
                pos2(w * 0.5, 59.),
                pos2(w - 2., 7.),
            ] {
                let r = label_bounds(g, pt, vec2(74., 17.), reserved, false).unwrap();
                assert!(
                    g.contains_rect(r) && !r.intersects(reserved) && !r.expand(4.).contains(pt)
                );
            }
        }
        assert!(
            label_bounds(
                rect(0., 0., 30., 10.),
                pos2(3., 3.),
                vec2(70., 14.),
                Rect::NOTHING,
                false
            )
            .is_none()
        );
    }

    fn scrolling_peak(ppp: f32) -> (Trace, Plot) {
        let area = rect(10., 10., 445., 88.);
        let points: Vec<_> = (0..=60)
            .rev()
            .map(|i| (i as f32, Some(if i == 20 { 90. } else { 4. })))
            .collect();
        let mut data = Series {
            points,
            seconds: 60.,
            previous_seconds: 60.,
            ..Default::default()
        };
        data.spike = Some(Spike {
            index: 40,
            value: 90.,
            at: std::time::Instant::now(),
            metric: Metric::Memory,
            quiet: 4.,
            interval: 1.,
            concurrent: None,
        });
        let trace = Trace {
            name: "test",
            metric: Metric::Memory,
            color: Color32::RED,
            data: Arc::new(data),
            tween: 0.,
            scope: Scope::Local,
        };
        let plot = Plot {
            bright: Color32::WHITE,
            area,
            scale: 100.,
            previous_scale: 100.,
            ppp,
            invert: false,
            style: TraceStyle::Area,
            color: Color32::RED,
        };
        (trace, plot)
    }

    fn render(ctx: &Context, trace: &Trace, plot: Plot) -> FullOutput {
        let mut input = RawInput::default();
        input
            .viewports
            .get_mut(&ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(plot.ppp);
        let mut out = ctx.run_ui(input, |ui| {
            let p = ui.painter().with_clip_rect(plot.area);
            show(ui, &p, plot.area, Rect::NOTHING, None, trace, plot);
        });
        out.textures_delta.clear();
        out
    }

    #[test]
    fn glide_moves_every_vertex_of_the_peak_with_the_curve() {
        for (skin, ppp) in [
            (Skin::Studio, 1.),
            (Skin::Studio, 1.76),
            (Skin::MacOS, 2.),
            (Skin::Night, 1.76),
            (Skin::Winamp, 1.76),
            (Skin::Expanse, 1.76),
        ] {
            let ctx = Context::default();
            skin.install(&ctx);
            Motion::Glide.set_for_frame(&ctx);
            let (mut trace, plot) = scrolling_peak(ppp);
            let mut initial: Option<Vec<Vec2>> = None;
            for frame in 0..60 {
                trace.tween = frame as f32 / 60.;
                let peak = plot.position(&Timeline::new(&trace), 40, 90.);
                let out = render(&ctx, &trace, plot);
                // Inspect the final mesh. egui snaps text and axis-aligned lines
                // during tessellation, after the shapes leave the painter.
                let primitives = ctx.tessellate(out.shapes, ppp);
                assert_eq!(primitives.len(), 1);
                assert_eq!(primitives[0].clip_rect, plot.area);
                let epaint::Primitive::Mesh(mesh) = &primitives[0].primitive else {
                    panic!()
                };
                assert!(mesh.vertices.iter().any(|v| v.uv != epaint::WHITE_UV));
                let offsets = initial
                    .get_or_insert_with(|| mesh.vertices.iter().map(|v| v.pos - peak).collect());
                assert_eq!(mesh.vertices.len(), offsets.len());
                for (v, offset) in mesh.vertices.iter().zip(offsets.iter()) {
                    assert!(
                        (v.pos - peak - *offset).length() * ppp < 0.001,
                        "{skin:?} {ppp} frame {frame}"
                    );
                }
            }
        }
    }

    #[test]
    fn smooth_keeps_the_marker_and_label_aligned_to_device_pixels() {
        for ppp in [1., 1.76, 2.] {
            let ctx = Context::default();
            Skin::Studio.install(&ctx);
            Motion::Smooth.set_for_frame(&ctx);
            let (mut trace, plot) = scrolling_peak(ppp);
            let mut offsets: Option<Vec<IVec>> = None;
            for frame in 0..60 {
                trace.tween = frame as f32 / 60.;
                let out = render(&ctx, &trace, plot);
                // Where egui draws each part, in whole device pixels.
                let drawn: Vec<IVec> = out
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Rect(r) => Some(r.rect.min),
                        Shape::Text(t) => Some(t.pos),
                        _ => None,
                    })
                    .map(|at| ((at.x * ppp).round() as i32, (at.y * ppp).round() as i32))
                    .collect();
                assert_eq!(drawn.len(), 5, "label, text and three marker boxes");
                let first = drawn[0];
                let relative: Vec<_> = drawn
                    .iter()
                    .map(|d| (d.0 - first.0, d.1 - first.1))
                    .collect();
                assert_eq!(
                    offsets.get_or_insert_with(|| relative.clone()),
                    &relative,
                    "{ppp} frame {frame}"
                );
                // The marker stays within a pixel of the unrounded curve.
                let peak = plot.position(&Timeline::new(&trace), 40, 90.);
                let marker = drawn[3].0 as f32 + 3.5 * ppp;
                assert!((marker - peak.x * ppp).abs() <= 1.05, "{ppp} frame {frame}");
            }
        }
    }
}
