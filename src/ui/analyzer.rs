//! Classic player-style CPU history. Columns are elapsed time, newest at right.
use super::style::{blend, field, mono, palette, rgb};
use crate::history::{MAX_INTERVAL, Series};
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, emath::GuiRounding, pos2, vec2};

/// A small seven-segment display for the three primary percentages. Snap
/// the segments together at fractional zoom and keep the unit as real text.
pub(super) fn digits(p: &Painter, at: Pos2, value: &str, size: f32, ink: Color32) -> f32 {
    const MASKS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    const SEGMENTS: [(f32, f32, f32, f32); 7] = [
        (1., 0., 4., 1.),
        (5., 1., 1., 4.),
        (5., 6., 1., 4.),
        (1., 10., 4., 1.),
        (0., 6., 1., 4.),
        (0., 1., 1., 4.),
        (1., 5., 4., 1.),
    ];
    let pal = palette(p.ctx());
    let u = size * 0.05;
    let mut x = at.x + u * 2.5;
    let top = at.y - 5.5 * u;
    let mut mesh = Mesh::default();
    let ppp = p.pixels_per_point();
    let dark = blend(pal.inset, ink, 0.09);
    let mut segment = |x, y, w, h, color| {
        let r = Rect::from_min_size(pos2(x, top + y * u), vec2(w * u, h * u));
        mesh.add_colored_rect(r.round_to_pixels(ppp), color);
    };
    for c in value.bytes() {
        if c == b'.' {
            segment(x, 9.5, 1.5, 1.5, ink);
            x += u * 2.75;
        } else {
            let bits = MASKS[(c - b'0') as usize];
            for (i, (dx, y, w, h)) in SEGMENTS.into_iter().enumerate() {
                let color = if bits & (1 << i) != 0 { ink } else { dark };
                segment(x + dx * u, y, w, h, color);
            }
            x += u * 7.5;
        }
    }
    let screen = Rect::from_min_max(pos2(at.x, top - 2. * u), pos2(x + 7. * u, top + 13. * u));
    field(p, screen, pal.readout_edge, pal.inset);
    p.add(mesh);
    p.text(
        pos2(x + 2.5 * u, at.y + 2. * u),
        Align2::CENTER_CENTER,
        "%",
        mono(7. * u),
        ink,
    );
    screen.right()
}

#[derive(Clone, Copy, Default)]
struct Column {
    integral: f32,
    duration: f32,
    peak: Option<f32>,
}

// Work in fractions of a column, starting at the most recent sample. A CPU
// reading measures the interval *ending* at its timestamp. Split that interval
// across cells so a change of cadence doesn't bias the average or invent gaps.
fn collect(series: &Series, columns: &mut [Column]) {
    if series.seconds <= 0. || columns.is_empty() {
        return;
    }
    let n = columns.len();
    let scale = n as f32 / series.seconds;
    for (i, &(age, value)) in series.points.iter().enumerate() {
        let Some(value) = value else { continue };
        if age > series.seconds {
            continue; // Offscreen guard used by the animated chart.
        }
        let previous = if i == 0 {
            age + series.leading_step
        } else {
            series.points[i - 1].0
        };
        let start = age * scale;
        let first = (start as usize).min(n - 1);
        let end = if previous - age <= MAX_INTERVAL {
            previous.min(series.seconds) * scale
        } else {
            start // An isolated reading is just a peak dot. Never fill a pause.
        };
        let last = (end.ceil() as usize).clamp(first + 1, n);
        for (j, col) in columns[first..last].iter_mut().enumerate() {
            let x = (first + j) as f32;
            let weight = (end.min(x + 1.) - start.max(x)).max(0.);
            col.integral += weight * value;
            col.duration += weight;
            col.peak = Some(col.peak.unwrap_or_default().max(value));
        }
    }
}

pub(super) fn paint(p: &Painter, r: Rect, series: &Series) {
    if r.width() < 72. || r.height() < 26. || !p.is_visible() {
        return;
    }
    let p = p.with_clip_rect(r);
    let ppp = p.pixels_per_point();
    let r = r.round_to_pixels(ppp);
    let tall = r.height() >= 36. && r.width() >= 96.;
    let label = if tall {
        50.
    } else if r.width() >= 166. {
        80.
    } else {
        34.
    };
    let plot = r.shrink2(vec2(7., 6.)).with_min_x(r.left() + label + 8.);
    // Even on a compact, non-Retina display, leave at least one physical
    // pixel each for the LED and its gap, plus space for peaks at full scale.
    let gap = 1.0_f32.round_to_pixels(ppp).max(1. / ppp);
    let height = plot.height() - 2. * gap;
    let rows = (height / (gap + 1. / ppp).max(2.8)).floor().clamp(2., 16.) as usize;
    let mut columns = [Column::default(); 120];
    let n = (plot.width() / 6.).round().clamp(4., columns.len() as f32) as usize;
    let columns = &mut columns[..n];
    collect(series, columns);
    let top = super::chart::load_scale(series.stats.max);

    let mut mesh = Mesh::default();
    let quads = n * (rows + 1) + 16;
    mesh.reserve_vertices(quads * 4);
    mesh.reserve_triangles(quads * 2);
    let mut quad = |rect: Rect, color| {
        mesh.add_colored_rect(rect.round_to_pixels(ppp), rgb(color));
    };
    // Raised blue-steel lip around a recessed black display.
    quad(r, 0x100f1d);
    quad(Rect::from_min_max(r.min, r.max - vec2(1., 1.)), 0x999bad);
    quad(r.shrink(1.), 0x48495e);
    quad(r.shrink(2.), 0x777b90);
    quad(
        Rect::from_min_max(r.shrink(2.).min, r.shrink(3.).max),
        0x14131b,
    );
    quad(r.shrink(4.), 0x040605);
    let divider = r.left() + label + 3.;
    quad(
        Rect::from_min_max(pos2(divider, plot.top()), pos2(divider + 1., plot.bottom())),
        0x383a42,
    );

    // A single mesh keeps the LED grid crisp even at fractional display scales.
    let leds = [
        0x16bc25, 0x24d81e, 0x4ae915, 0x72f512, 0x9ff918, 0xc2fc18, 0xe5f91a, 0xffdc14, 0xffab16,
        0xff741b, 0xff481f, 0xff2723,
    ];
    let dx = plot.width() / n as f32;
    let dy = height / rows as f32;
    let dot_inset = ((dx - gap) * 0.20)
        .round_to_pixels(ppp)
        .min((dx - gap - 1. / ppp) / 2.);
    for (i, col) in columns.iter().rev().enumerate() {
        let x = plot.left() + dx * i as f32;
        let lit = if col.duration > 0. {
            (col.integral / col.duration / top * rows as f32).round() as usize
        } else {
            0
        };
        for j in 0..rows {
            let color = if j < lit {
                leds[j * (leds.len() - 1) / (rows - 1)]
            } else {
                0x101410
            };
            let y = plot.bottom() - j as f32 * dy;
            quad(
                Rect::from_min_max(pos2(x, y - dy + gap), pos2(x + dx - gap, y)),
                color,
            );
        }
        if let Some(peak) = col.peak {
            let level = (peak / top * rows as f32).round().min(rows as f32);
            let y = plot.bottom() - level * dy;
            quad(
                Rect::from_min_max(
                    pos2(x + dot_inset, y - gap),
                    pos2(x + dx - gap - dot_inset, y),
                ),
                0xe5f1ec,
            );
        }
    }
    p.add(mesh);

    let label_x = r.left() + label * 0.5 + 3.;
    let y = r.center().y;
    let empty = columns.iter().all(|col| col.peak.is_none());
    let range = if empty {
        "—".into()
    } else {
        format!("0–{top:.0}%")
    };
    let text = |x, y, s: &str, size, color| {
        p.text(pos2(x, y), Align2::CENTER_CENTER, s, mono(size), rgb(color));
    };
    if tall {
        text(label_x, y - 6., "CPU", 12., 0xffc861);
        text(label_x, y + 7., &range, 10., 0xc1c6ce);
    } else {
        text(r.left() + 20., y, "CPU", 11., 0xffc861);
        if label >= 80. {
            text(r.left() + 57., y, &range, 10., 0xc1c6ce);
        }
    }
    if empty {
        text(
            plot.center().x,
            y,
            if plot.width() >= 60. {
                "NO DATA"
            } else {
                "—"
            },
            11.,
            0x91a291,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_weight_time_and_retain_short_peaks() {
        let series = Series {
            seconds: 6.,
            points: vec![(7., Some(99.)), (1., Some(12.)), (0., Some(90.))],
            ..Default::default()
        };
        let mut bars = [Column::default(); 2];
        collect(&series, &mut bars);
        assert_eq!(bars[1].peak, Some(12.));
        assert_eq!(bars[0].peak, Some(90.));
        assert!((bars[0].integral / bars[0].duration - 38.).abs() < 0.001);
    }

    #[test]
    fn missing_polls_and_pauses_stay_dark_while_zero_is_observed() {
        let series = Series {
            seconds: 12.,
            points: vec![(12., None), (11., Some(0.)), (10., None), (0., Some(50.))],
            ..Default::default()
        };
        let mut bars = [Column::default(); 12];
        collect(&series, &mut bars);
        assert_eq!(bars[11].peak, Some(0.));
        assert!(bars[1..11].iter().all(|col| col.peak.is_none()));
        assert_eq!(bars[0].peak, Some(50.));
        assert_eq!(bars[0].duration, 0.);
    }
}
