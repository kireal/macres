//! Orbital sunrise. Rasterized once at build time, in title-bar coordinates.
const W: usize = 1440;
const H: usize = 120;
const SKY: u32 = 0x091219;
const SUN: f32 = 641.0;

type Color = [f32; 3];

fn rgb(c: u32) -> Color {
    let [_, r, g, b] = c.to_be_bytes();
    [r as f32, g as f32, b as f32]
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn light(a: Color, c: u32, intensity: f32) -> Color {
    let b = rgb(c);
    std::array::from_fn(|i| a[i] + b[i] * intensity)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// A fixed hash of grid coordinates keeps stars, clouds and settlements in place.
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x7feb352d) ^ (y as u32).wrapping_mul(0x846ca68b);
    h = (h ^ (h >> 16)).wrapping_mul(0x9e3779b1);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (smooth(x - i as f32), smooth(y - j as f32));
    let row = |j| hash(i, j) * (1. - u) + hash(i + 1, j) * u;
    row(j) * (1. - v) + row(j + 1) * v
}

fn limb(x: f32) -> f32 {
    60. + (x - 673.).powi(2) * 0.000303
}

fn space(x: f32, y: f32) -> Color {
    let dust = noise(x / 148., y / 64.) * noise(x / 33., y / 19.);
    let mut c = mix(rgb(0x020911), rgb(0x162d46), dust);
    let speck = hash(x as i32, y as i32);
    if speck > 0.989 {
        c = light(c, 0xd6efff, ((speck - 0.989) * 90.9).powi(4));
    }
    for (sx, sy) in [
        (243., 66.),
        (361., 15.),
        (543., 18.),
        (737., 29.),
        (1041., 69.),
        (1211., 22.),
    ] {
        let r = (x - sx).hypot(y - sy);
        if r < 12. {
            c = light(c, 0xbfeeff, 0.24 * (-r / 3.).exp() + (1.75 - r).max(0.));
        }
    }
    // Two orbital tracks and a transponder crossing the upper arc.
    let arc = 0.00043 * (x - 520.).powi(2);
    let d = (y + arc - 33.).abs();
    c = light(c, 0x71bde0, 0.39 * (1. - d).max(0.));
    let r = (x - 434.).hypot(y - 29.82);
    c = light(
        c,
        0x9ce3ff,
        (1. - (r - 5.).abs()).max(0.) * 0.7 + (2. - r).max(0.),
    );
    let d = y - 0.00039 * (x - 1332.).powi(2) + 14.;
    light(c, 0x71bde0, 0.36 * (1. - d.abs()).max(0.))
}

fn earth(x: f32, depth: f32) -> Color {
    // Foreshorten the surface toward the limb. Warp the finer cloud layers
    // with the broader weather systems so they curl around each other.
    let y = depth.sqrt() * 27.;
    let wind = noise(x / 49., y / 42.);
    let u = x + 37. * wind;
    let v = y + 26. * noise(x / 71., y / 57.);
    let land = noise(u / 81., v / 68.) + 0.34 * noise(u / 17., v / 15.);
    let cloud = noise(u / 42., v / 25.) * 0.50
        + noise(u / 15., v / 11.) * 0.26
        + noise(u / 6., v / 6.) * 0.16
        + noise(x / 2., y / 2.) * 0.08;
    let day = smooth((SUN + 94. - x - depth * 1.2) / 240.);
    let ocean = mix(rgb(0x040e1b), rgb(0x12517c), day);
    let terrain = mix(ocean, rgb(0x193745), smooth((land - 0.62) * 14.) * day);
    let mut c = mix(
        terrain,
        rgb(0xbee9ff),
        smooth((cloud - 0.32) * 2.) * (0.085 + day),
    );

    // Amber settlements gather in thin belts near the coastline, broken up
    // by open water, higher clouds and darkness between cities.
    let coast = (1. - (land - 0.735).abs() * 5.6).max(0.);
    let city = coast * noise(x / 12., y / 16.) * (1. - day) * smooth(depth / 17.);
    let windows = hash(x as i32, y as i32).powi(7);
    c = light(c, 0xffa348, city * (0.28 + 3.1 * windows));
    mix(c, rgb(0x338ac1), (-depth / 13.).exp() * 0.72)
}

fn background(x: f32, y: f32) -> Color {
    let depth = y - limb(x);
    let mut c = if depth > 0. {
        earth(x, depth)
    } else {
        space(x, y)
    };
    let h = depth.abs();
    c = light(c, 0x135495, (-h / 10.).exp());
    c = light(c, 0x9af3ff, (-h / 1.7).exp() * 1.05);
    let dx = x - SUN;
    let dy = y - limb(SUN);
    let r = (dx * 0.55).hypot(dy * if depth > 0. { 2.0 } else { 1. });
    c = light(c, 0xff7630, (-r / 28.).exp() * 0.90);
    c = light(c, 0xffb76a, (-r / 6.).exp() * 2.95);
    light(
        c,
        0xffddb6,
        (-(dx.abs() / 120. + dy.abs() / 0.9)).exp() * 1.4,
    )
}

// Coordinates relative to the ship's bow and thrust axis.
fn ship(x: f32, y: f32, mut c: Color) -> Color {
    let dx = x - 181.;
    if dx > -18. {
        let fade = smooth((dx + 18.) / 16.);
        let aperture = 3. + dx.max(0.) * 0.04;
        let jet = (-dx.abs() / 51. - (y / aperture).powi(2)).exp();
        c = light(
            c,
            0x1b97ff,
            (jet * 2. + (-(dx * 0.28).hypot(y) / 13.).exp()) * fade,
        );
        c = light(c, 0xb0ffff, jet.powi(3) * 3. * fade);
    }
    if (-22.0..=183.0).contains(&x) && y.abs() < 35. {
        // Supersample the thin antennae and diagonal edges of the hull.
        let row = |dy| mix(hull(x - 0.25, y + dy, c), hull(x + 0.25, y + dy, c), 0.5);
        c = mix(row(-0.25), row(0.25), 0.5);
    }
    let glow = (-(x - 179.).abs() / 4. - y.abs() / 10.).exp();
    light(c, 0x39daff, 1.5 * glow)
}

fn hull(x: f32, y: f32, mut c: Color) -> Color {
    // A horizontal ray crosses an odd number of edges inside a plate.
    let panel = 0.78 + hash((x / 8.).floor() as i32, (y / 4.).floor() as i32) * 0.4;
    let mut plate = |color: u32, points: &[(i32, i32)]| {
        let mut inside = false;
        let mut last = points[points.len() - 1];
        for &(px, py) in points {
            let (ax, ay) = (last.0 as f32, last.1 as f32);
            let (bx, by) = (px as f32, py as f32);
            if (ay > y) != (by > y) && x < ax + (bx - ax) * (y - ay) / (by - ay) {
                inside = !inside;
            }
            last = (px, py);
        }
        if inside {
            c = rgb(color).map(|v| v * panel);
        }
    };
    // Sensor booms, dorsal aerial and recessed drive bell.
    let black = 0x020811;
    plate(black, &[(-20, 0), (17, -1), (17, 2), (-20, 1)]);
    plate(black, &[(43, -8), (47, -33), (49, -33), (48, -7)]);
    plate(black, &[(50, -10), (57, -24), (58, -11)]);
    plate(
        black,
        &[
            (158, -7),
            (171, -7),
            (180, -11),
            (181, 10),
            (170, 7),
            (158, 7),
        ],
    );
    plate(0x44678b, &[(174, -8), (179, -10), (179, 9), (174, 7)]);
    plate(
        black,
        &[
            (0, -5),
            (25, -8),
            (36, -15),
            (72, -15),
            (80, -10),
            (101, -10),
            (110, -18),
            (143, -18),
            (163, -13),
            (166, 11),
            (151, 18),
            (110, 18),
            (101, 10),
            (75, 10),
            (68, 14),
            (33, 14),
            (18, 8),
            (0, 5),
        ],
    );
    // The sun catches the narrow forward planes. The flank faces deep space.
    plate(
        0xd5ded8,
        &[
            (0, -5),
            (26, -8),
            (36, -15),
            (67, -15),
            (63, -12),
            (12, -2),
            (0, 2),
        ],
    );
    plate(
        0x416079,
        &[(13, -2), (36, -13), (71, -14), (80, -10), (63, -5)],
    );
    plate(0x152637, &[(2, 0), (60, -5), (76, -3), (67, 8), (25, 8)]);
    plate(0x905232, &[(26, -7), (32, -10), (31, 8), (25, 8)]);
    plate(0xee8b3a, &[(26, -8), (33, -12), (32, -5), (26, -3)]);
    plate(0x526678, &[(72, -12), (105, -10), (102, -6), (76, -6)]);
    plate(
        0x98aaaf,
        &[
            (101, -10),
            (110, -18),
            (143, -18),
            (159, -14),
            (123, -13),
            (108, -7),
        ],
    );
    plate(
        0x385c79,
        &[
            (109, -9),
            (122, -14),
            (155, -14),
            (162, -9),
            (156, -4),
            (113, -5),
        ],
    );
    plate(
        0x13293c,
        &[(109, 0), (119, -3), (160, -3), (160, 6), (148, 9), (115, 8)],
    );
    plate(black, &[(125, -14), (129, -14), (129, 12), (125, 12)]);
    plate(0xef8846, &[(135, -16), (144, -16), (147, -5), (138, -5)]);
    plate(
        0x335571,
        &[(119, 14), (151, 13), (161, 9), (151, 17), (118, 17)],
    );
    plate(black, &[(136, -14), (152, -28), (175, -28), (157, -11)]);
    plate(0x7c959e, &[(137, -14), (152, -28), (175, -28), (154, -25)]);
    plate(black, &[(135, 14), (153, 27), (174, 27), (157, 12)]);
    plate(0x2f5064, &[(139, 15), (152, 24), (168, 25), (154, 26)]);
    for i in (80..101).step_by(5) {
        plate(0x385669, &[(i, -6), (i + 3, -6), (i + 2, 5), (i, 4)]);
    }
    plate(0xc3c3ae, &[(41, -10), (45, -31), (46, -31), (43, -10)]);
    plate(0x437695, &[(33, 11), (67, 11), (62, 13), (38, 13)]);
    plate(0x376285, &[(139, 18), (151, 19), (157, 24), (151, 24)]);
    plate(black, &[(66, -14), (69, -14), (66, 10), (64, 10)]);
    plate(0x7796aa, &[(35, -13), (57, -15), (53, -11), (34, -7)]);
    plate(0xe0e2d8, &[(102, -11), (110, -18), (116, -18), (107, -11)]);
    plate(0x88c6e3, &[(147, 17), (153, 16), (162, 10), (155, 16)]);
    plate(0xc0b498, &[(70, -15), (87, -10), (80, -10)]);
    plate(0x708a99, &[(152, -14), (163, -12), (164, -4), (161, -9)]);
    plate(0x295676, &[(160, 4), (165, -4), (166, 11), (160, 12)]);
    for (lx, ly) in [
        (3., -2.),
        (46., -32.),
        (41., -2.),
        (48., -2.),
        (74., 9.),
        (151., -26.),
        (149., 2.),
    ] {
        let d = (x - lx).hypot(y - ly);
        c = light(c, 0xff8c36, 2.45 * (-d / 1.36).exp());
    }
    c
}

pub fn render() -> Vec<u8> {
    let mut pixels = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let sky = background(x as f32, y as f32);
            let u = x as f32 - 749.;
            let v = y as f32 - 51.;
            let sx = u * 0.995 - v * 0.10;
            let sy = v * 0.995 + u * 0.10;
            let c = ship(sx, sy, sky);
            let edge = x.min(W - x - 1) as f32 / (W as f32 * 0.2);
            let color = mix(rgb(SKY), c.map(|s| s.min(255.)), smooth(edge));
            pixels.extend(color.map(|channel| channel.round() as u8));
            pixels.push(255);
        }
    }
    pixels
}
