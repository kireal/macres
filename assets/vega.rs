//! Vega, a free-flying navigator above the bridge's induction cradle.
use super::portrait::Canvas;

const INK: u32 = 0x030c14;
const STEEL: u32 = 0x416379;
const ICE: u32 = 0xe9f8ff;
const CYAN: u32 = 0x62e7ff;
const AMBER: u32 = 0xff9c49;

fn arc(
    c: &mut Canvas,
    center: (f32, f32),
    radii: (f32, f32),
    start: f32,
    end: f32,
    pen: f32,
    color: u32,
) {
    let point = |angle: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        (center.0 + radii.0 * cos, center.1 + radii.1 * sin)
    };
    let mut a = point(start);
    for i in 1..=24 {
        let b = point(start + (end - start) * i as f32 / 24.);
        c.line(a.0, a.1, b.0, b.1, pen, color);
        a = b;
    }
}

fn bridge(c: &mut Canvas) {
    c.gradient(0., 38., 160., 18., 0x25465b, 0x07121a);
    c.rect(0., 37., 160., 3., INK);
    c.rect(0., 37., 160., 0.7, STEEL);
    // Tapered window ribs and the two angled console wings.
    for s in [-1., 1.] {
        let x = |d: f32| 80. + s * d;
        c.line(x(64.), -3., x(79.), 34., 6., INK);
        c.line(x(61.), -3., x(76.), 34., 0.9, STEEL);
        c.line(x(63.), -3., x(78.), 34., 0.6, 0x1c3a4e);
        c.poly(
            &[(x(80.), 32.), (x(40.), 37.), (x(25.), 56.), (x(80.), 56.)],
            INK,
        );
        c.line(x(39.), 37., x(25.), 56., 1., STEEL);
        c.line(x(37.), 42., x(33.), 47., 1., CYAN);
        c.line(x(22.), 41., x(38.), 56., 0.6, INK);
        c.line(x(11.), 41., x(18.), 56., 0.6, INK);
        c.round(x(57.) - 17., 45., 34., 8., 1., 0x102433);
        c.round(x(57.) - 16., 26., 32., 19., 2., STEEL);
        c.round(x(57.) - 16., 27., 32., 19., 2., INK);
        c.round(x(57.) - 14., 28.5, 28., 15., 1., 0x0a2434);
        c.rect(x(57.) - 14., 29., 8., 0.7, CYAN);
        for i in 0..7 {
            let x = x(45. + 4. * i as f32);
            c.rect(x - 1., 47., 3., 1.4, if i == 4 { AMBER } else { STEEL });
            c.rect(x - 1., 50., 3., 1.5, if i == 0 { CYAN } else { 0x224358 });
        }
    }
    // Port orbital plot and starboard artificial horizon.
    c.circle(22., 36., 2.7, 0x147a9e);
    arc(c, (22., 36.), (2.5, 2.5), 153., 300., 0.7, CYAN);
    for r in [7., 11.] {
        arc(c, (22., 36.), (r, r * 0.45), 0., 360., 0.5, 0x4f99af);
    }
    c.circle(31., 33., 1.2, AMBER);
    c.circle(15., 36., 0.8, CYAN);
    c.line(127., 39., 147., 32., 0.75, CYAN);
    c.line(134., 36., 140., 36., 1., AMBER);
    for d in [-4., -2., 2., 4.] {
        c.line(136., 36. + d, 138., 36. + d, 0.65, 0x6babbc);
    }
    // Induction rings and a soft pool of reflected engine light.
    c.ellipse(80., 50., 24., 5.5, INK);
    for (r, color) in [
        (21., STEEL),
        (18., 0x123344),
        (13., 0x205a6e),
        (8., 0x328aa4),
    ] {
        c.ellipse(80., 50., r, r * 0.18, color);
    }
    for start in [10., 100., 190., 280.] {
        arc(c, (80., 50.), (19., 3.6), start, start + 68., 0.65, CYAN);
    }
}

fn drone(c: &mut Canvas, pose: usize) {
    // A single off-center radio mast with a warm acquisition beacon.
    c.line(69., 14., 62., 4., 2., INK);
    c.line(69., 14., 62., 4., 0.8, ICE);
    c.circle(62., 4., 2.4, INK);
    c.circle(62., 4., 1.7, AMBER);
    c.circle(61.6, 3.6, 0.8, 0xffefc3);
    // Side vanes pivot about their servo bearings to wave or fold to sleep.
    for s in [-1., 1.] {
        let x = |d: f32| 80. + s * d;
        let (base, dy) = match pose {
            1 if s > 0. => (17., -9.),
            2 => (24., 4.),
            3 => (20., -5.),
            4 => (30., 8.),
            _ => (26., 7.),
        };
        c.line(x(17.), 23., x(25.), base, 5., INK);
        c.line(x(17.), 22., x(25.), base, 2., STEEL);
        let tip = base + dy;
        c.line(x(25.), base, x(31.), tip, 7.5, INK);
        c.line(x(25.), base, x(31.), tip, 5.8, 0x7195ac);
        c.line(x(25.), base - 0.7, x(31.), tip - 0.7, 4.4, ICE);
        c.line(
            x(26.),
            base + dy * 0.67,
            x(30.),
            base + dy * 0.23,
            2.,
            AMBER,
        );
        c.circle(x(30.7), tip - 0.5, 1.3, 0x224258);
        c.circle(x(30.7), tip - 0.5, 0.65, CYAN);
        c.circle(x(20.), 23., 5.1, INK);
        c.circle(x(20.), 23., 4., STEEL);
        c.circle(x(20.), 23., 2.8, INK);
        c.circle(x(20.), 23., 1.7, CYAN);
    }
    // Recessed hover drive.
    c.round(72., 34., 16., 6., 2., INK);
    c.round(74., 38., 12., 3., 1.5, 0x13536f);
    c.round(75., 39., 10., 1.5, 0.7, CYAN);
    c.ellipse(80., 41., 3.5, 0.65, 0x268caf);
    // Ceramic upper shell over a graphite chassis.
    for (x, y, w, h, col) in [
        (80., 22., 20., 17.5, INK),
        (80., 22., 19., 16.5, 0x5c819a),
        (79.5, 20.5, 18.5, 15., 0xadc6d6),
        (79., 19., 18., 13.5, ICE),
        (78., 18.5, 15., 12.5, 0xffffff),
    ] {
        c.ellipse(x, y, w, h, col);
    }
    for s in [-1., 1.] {
        let x = |d: f32| 80. + s * d;
        c.line(x(8.), 8., x(10.), 13., 0.6, STEEL);
        c.line(x(13.), 28., x(9.), 35., 0.9, STEEL);
        c.line(x(15.), 28., x(12.), 34., 2., AMBER);
        c.line(x(13.), 29., x(11.), 33., 0.7, INK);
    }
    c.poly(&[(76., 8.), (84., 8.), (82., 10.), (78., 10.)], STEEL);
    c.rect(78., 8., 4., 1., AMBER);
    c.line(85., 7., 88., 7.8, 0.65, 0x8aacc0);
    c.round(62., 12., 36., 21., 9., 0x5d8397);
    c.round(62.5, 11., 35., 21., 9., INK);
    c.round(64., 12., 32., 18., 8., 0x10384f);
    c.round(64., 13., 32., 18., 8., 0x061622);
    arc(c, (72., 20.), (7., 7.), 204., 269., 0.65, 0x43879d);
    arc(c, (88., 23.), (7., 7.), 30., 88., 0.55, 0x1f567a);
    c.line(74., 13.3, 78., 13.3, 0.7, 0x5186a5);
    c.line(67., 26., 69., 26.8, 0.6, 0x366188);
    c.line(93., 26., 91., 26.8, 0.6, 0x366188);
    c.round(76., 34., 8., 1.5, 0.7, STEEL);
    for x in [78., 80., 82.] {
        c.rect(x - 0.5, 34., 1., 1.5, INK);
    }
}

fn face(c: &mut Canvas, pose: usize) {
    for x in [72., 88.] {
        match pose {
            1 => arc(c, (x, 23.), (3.2, 3.8), 195., 345., 1.9, CYAN),
            4 => arc(c, (x, 22.), (3.3, 1.6), 15., 165., 1.3, 0x50c1e1),
            _ => {
                let (dx, w, h) = match pose {
                    2 if x < 80. => (-1.5, 3.1, 3.4),
                    2 => (-1.5, 3., 2.75),
                    3 => (0., 3.9, 4.8),
                    _ => (0., 3., 4.),
                };
                let x = x + dx;
                c.ellipse(x, 21., w + 1.3, h + 1.3, 0x0a3249);
                c.ellipse(x, 21., w + 0.5, h + 0.5, 0x138db2);
                c.ellipse(x, 21., w, h, CYAN);
                c.ellipse(x, 21.4, w - 1.2, h - 1.2, 0x074462);
                c.circle(x - 0.8, 19.7, 1.15, ICE);
                if pose == 2 && x > 80. {
                    c.rect(x - 4.5, 16., 9., 3.5, 0x061622);
                    c.line(x - 3., 19.4, x + 3., 19.4, 0.7, CYAN);
                }
            }
        }
    }
    if pose == 2 {
        // A ranging reticle slides over the forward optic.
        for start in [5., 95., 185., 275.] {
            arc(c, (70.5, 21.), (4.7, 4.8), start, start + 56., 0.7, AMBER);
        }
    }
    match pose {
        1 => arc(c, (80., 24.), (3.8, 3.7), 10., 170., 1.6, CYAN),
        2 => c.line(77., 26., 81., 26., 1.4, CYAN),
        3 => {
            c.circle(80., 26., 2., CYAN);
            c.circle(80., 26., 1., INK);
        }
        4 => c.line(79., 26., 81., 26., 0.9, 0x50c1e1),
        _ => arc(c, (80., 24.), (3., 2.2), 15., 165., 1.4, CYAN),
    }
}

pub fn draw(c: &mut Canvas, pose: usize) {
    bridge(c);
    drone(c, pose);
    face(c, pose);
}
