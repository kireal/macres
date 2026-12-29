//! Mica, a cream-and-apricot cat on a sunny windowsill.
use super::portrait::Canvas;

const FUR: u32 = 0xfffaee;
const MILK: u32 = 0xfffef9;
const GINGER: u32 = 0xfbb071;
const INK: u32 = 0x332c43;
const RIM: u32 = 0xb28287;
const ROSE: u32 = 0xf08783;

fn sill(c: &mut Canvas) {
    c.gradient(0., 38., 160., 18., 0xf8f2fc, 0xdddff6);
    c.rect(0., 38., 160., 1., MILK);
    c.rect(0., 53., 160., 1., 0xfffcff);
    c.gradient(0., 54., 160., 2., 0xc9c9e6, 0xe0e0f6);
    for (x, w) in [(19., 15.), (80., 30.), (141., 13.)] {
        c.ellipse(x + 2., 46., w, 2.5, 0xd8d5ef);
        c.ellipse(x, 45.5, w * 0.73, 1.5, 0xbcbad8);
    }

    // A jade plant in a porcelain pot. Each blade arcs toward the light.
    for (x, y, shade) in [
        (15., 12., 0x138575),
        (4., 20., 0x327575),
        (31., 16., 0x188260),
        (7., 28., 0x169980),
        (30., 26., 0x139477),
    ] {
        c.line(18., 36., x * 0.8 + 3.6, y * 0.8 + 7.2, 0.9, 0x196971);
        for i in 0..32 {
            let t = i as f32 / 32.;
            let r = 11. * t * (1. - t);
            let color = Canvas::mix(0x9be595, shade, t * 1.3);
            c.circle(x + (18. - x) * t * 0.8, y + (36. - y) * t * 0.7, r, color);
        }
        c.line(18., 35., x * 0.7 + 5.4, y * 0.7 + 10.5, 0.65, 0x7acda0);
    }
    c.round(10., 33., 16., 13., 5., 0xacaece);
    c.round(10., 33., 14., 12., 5., 0xebe8fa);
    c.round(10., 33., 10., 11., 4., MILK);
    c.round(9., 32., 18., 3., 1.5, MILK);
    c.line(11., 35., 25., 35., 0.8, 0xd1cadf);
    for x in [13., 16., 19., 22.] {
        c.line(x, 37., x, 42., 0.7, 0xd8d5e8);
    }

    // Lavender tea cup and saucer.
    c.ellipse(140., 45., 12., 1.6, 0xa9a7d2);
    c.ellipse(140., 44., 12., 1.6, MILK);
    for i in -18..=18 {
        let a = i as f32 * 0.1;
        c.circle(148. + 4. * a.cos(), 36. + 3.8 * a.sin(), 1.2, 0x655bb2);
    }
    c.round(132., 30., 16., 14., 5., 0x5856a8);
    c.round(132., 30., 14., 13., 5., 0x8987dc);
    c.line(134., 33., 134., 38., 1., 0xccc2fc);
    c.ellipse(140., 31., 8., 2., 0xe9eaff);
    c.ellipse(140., 31., 6.6, 1.2, 0xb26951);
    c.line(136., 31., 138., 31., 0.6, 0xffca89);
    c.circle(140., 38., 2.4, 0xffe6b2);
    c.circle(141., 37., 2., 0x8987dc);
}

fn tail(c: &mut Canvas) {
    // A gently narrowing spiral. Sweep the shadow, coat, then the sunlit edge.
    for (dy, dr, tint) in [(0.5, 0.7, 0.), (0., 0., 0.), (-1., -1., 0.23)] {
        for i in 0..100 {
            let t = i as f32 * 0.01;
            let a = 2.64 - t * 6.6;
            let r = 16. - 12. * t;
            let x = 114. + r * a.cos();
            let y = 30. + r * a.sin();
            let coat = match i {
                22..=30 | 50..=57 => 0xdf7652,
                75.. => FUR,
                _ => GINGER,
            };
            let color = if dr > 0. {
                RIM
            } else {
                Canvas::mix(coat, MILK, tint)
            };
            c.circle(x, y + dy, 4.7 - t * 1.7 + dr, color);
        }
    }
}

fn ear(c: &mut Canvas, side: f32, y: f32) {
    let x = |d| 80. + side * d;
    let coat = if side < 0. { GINGER } else { FUR };
    for (inset, color) in [(0., RIM), (1., coat), (3.5, 0xf49c96)] {
        let top = y - 18. + inset;
        let a = (x(17. - inset * 0.4), top);
        let b = (x(19. - inset), y - 4.);
        let d = (x(5. + inset), y - 11. + inset);
        c.poly(&[a, b, d], color);
        c.line(a.0, a.1, b.0, b.1, 4., color);
        c.line(a.0, a.1, d.0, d.1, 4., color);
    }
    c.line(x(15.), y - 13., x(14.), y - 9., 1.6, 0xffc4aa);
}

fn head(c: &mut Canvas, y: f32) {
    for side in [-1., 1.] {
        ear(c, side, y);
    }
    c.ellipse(80., y + 0.8, 22., 16.9, RIM);
    c.ellipse(80., y + 0.4, 21.5, 16.4, 0xeccfc2);
    // Clip the asymmetrical patch to the curve of the forehead.
    for i in 0..128 {
        let v = (i as f32 + 0.5) / 64. - 1.;
        let top = y - 16. + i as f32 * 0.25;
        let half = 21.4 * (1. - v * v).sqrt();
        let color = Canvas::mix(MILK, 0xffe8cc, (v + 1.) * 0.41);
        c.rect(80. - half, top, 2. * half, 0.25, color);
        let edge = 62. + 14. * (1. - ((v + 0.55) / 0.85).powi(2)).max(0.).sqrt();
        if v < 0.3 {
            let width = edge.min(80. + half) - (80. - half);
            let patch = Canvas::mix(0xffc684, GINGER, v + 1.);
            c.rect(80. - half, top, width.max(0.), 0.25, patch);
        }
    }
    c.line(70., y - 13., 72., y - 10., 2., 0xe99057);
    c.line(66., y - 10., 68., y - 8.5, 1.7, 0xe99057);
    c.ellipse(80., y + 7., 10., 6., MILK);
}

fn expression(c: &mut Canvas, pose: usize, y: f32) {
    for s in [-1., 1.] {
        let x = 80. + s * 8.9;
        let cheek = 80. + s * 14.;
        c.ellipse(cheek, y + 5., 3.9, 2.1, 0xffc1ac);
        c.ellipse(cheek, y + 5., 3., 1.6, 0xffa595);
        c.circle(cheek - 1., y + 4.5, 0.57, 0xffe3c6);
        for (dy, rise) in [(4., -1.5), (6., 1.), (8., 3.5)] {
            c.line(
                80. + s * 16.,
                y + dy,
                80. + s * 23.,
                y + dy + rise,
                0.8,
                0x835960,
            );
        }
        match pose {
            1 | 4 => {
                let d = if pose == 1 { -1. } else { 1. };
                for i in -10..=10 {
                    let t = i as f32 * 0.1;
                    c.circle(x + t * 3.7, y + d * (1.5 - 2. * t * t), 0.87, INK);
                }
            }
            _ => {
                let (dx, rx, ry) = match pose {
                    2 => (-1., 2.65, 2.8),
                    3 => (0., 4., 5.),
                    _ => (0., 2.9, 3.8),
                };
                c.ellipse(x + dx, y, rx, ry, INK);
                c.ellipse(x + dx, y + ry * 0.5, rx * 0.69, ry * 0.32, 0x636592);
                c.circle(x + dx - rx * 0.32, y - ry * 0.33, rx * 0.38, MILK);
                c.circle(x + dx + rx * 0.35, y + ry * 0.27, rx * 0.21, MILK);
                if pose == 2 {
                    let brow = y - 6. - s;
                    c.line(x - 3., brow, x, brow - 0.8, 1.1, 0x86595b);
                    c.line(x, brow - 0.8, x + 1., brow - 0.6, 1.1, 0x86595b);
                }
            }
        }
        if pose != 3 {
            for i in 0..16 {
                let t = i as f32 / 15.;
                c.circle(80. + s * t * 4., y + 5. + 4.8 * t * (1. - t), 0.6, INK);
            }
        }
    }
    if pose == 1 || pose == 3 {
        let w = if pose == 1 { 3.1 } else { 2. };
        c.ellipse(80., y + 7.4, w, 2.8, INK);
        c.ellipse(80., y + 8.7, w * 0.66, 0.97, ROSE);
    }
    if pose != 3 {
        c.line(80., y + 3., 80., y + 5., 1., INK);
    }
    c.ellipse(80., y + 3.2, 1.9, 1.15, 0xc6656a);
    c.ellipse(80., y + 2.8, 1.5, 0.7, ROSE);
    c.circle(79.5, y + 2.7, 0.4, 0xffcfb1);
}

fn paw(c: &mut Canvas, x: f32, wave: bool) {
    if wave {
        let palm = x - 15.;
        c.line(x, 43., palm, 35., 10., RIM);
        c.circle(palm, 35., 6.2, RIM);
        c.line(x, 43., palm, 35., 8.8, FUR);
        c.circle(palm, 35., 5.5, FUR);
        c.ellipse(palm, 36., 2.7, 1.9, ROSE);
        for i in [-1., 0., 1.] {
            c.circle(palm + i * 2.9, 32. + i * i, 1.1, ROSE);
        }
    } else {
        c.ellipse(x, 48., 7.7, 1.8, 0xbcbad8);
        c.ellipse(x, 44., 7., 5.3, RIM);
        c.ellipse(x, 44., 6.4, 4.7, 0xeecdbb);
        c.ellipse(x, 43.4, 6.3, 4.2, FUR);
        for dx in [-2., 2.] {
            c.line(x + dx, 46., x + dx, 48., 0.8, RIM);
        }
    }
}

pub fn draw(c: &mut Canvas, pose: usize) {
    sill(c);
    tail(c);
    c.round(61., 27., 38., 19., 9., RIM);
    c.round(62., 27., 36., 18., 9., FUR);
    c.round(65., 34., 30., 9., 4.5, 0x5376b9);
    c.circle(80., 43., 3.7, 0xcc803d);
    c.circle(80., 42.5, 3.2, 0xffc75e);
    c.circle(79., 41.5, 1., MILK);
    c.circle(80., 44., 0.8, 0x9e5941);
    let y = [23.5, 22., 24., 21.5, 26.][pose];
    head(c, y);
    expression(c, pose, y);
    paw(c, 65., pose == 1);
    paw(c, 95., false);
}
