//! Riff's two turntables, studio monitors and phosphor visor.
use super::portrait::Canvas;

const BLACK: u32 = 0x070912;
const DARK: u32 = 0x1c1e30;
const STEEL: u32 = 0x41455c;
const SILVER: u32 = 0x858faa;
const ICE: u32 = 0xd9e9ff;
const AMBER: u32 = 0xffac26;
const GOLD: u32 = 0xffe68d;
const LIME: u32 = 0x9dff39;
const MINT: u32 = 0x53f5df;

fn speaker(c: &mut Canvas, x: f32) {
    c.round(x - 12., 4., 24., 36., 2., BLACK);
    c.round(x - 11., 5., 22., 34., 2., SILVER);
    c.gradient(x - 10., 6., 20., 32., STEEL, DARK);
    c.rect(x - 8., 5., 12., 1., ICE);
    for dx in [-9., 8.] {
        c.dot(x + dx, 7., BLACK);
        c.dot(x + dx, 35., SILVER);
    }
    for (r, color) in [(5., BLACK), (4., STEEL), (3., DARK), (2., AMBER)] {
        c.circle(x, 12., r, color);
    }
    c.rect(x - 1., 10., 2., 1., GOLD);
    for (r, color) in [
        (10., BLACK),
        (9., SILVER),
        (8., DARK),
        (7., BLACK),
        (6., STEEL),
        (5., 0x292d45),
        (4., DARK),
        (3., BLACK),
    ] {
        c.circle(x, 27., r, color);
    }
    c.rect(x - 2., 24., 4., 1., SILVER);
    c.rect(x - 3., 35., 6., 1., AMBER);
}

fn deck(c: &mut Canvas) {
    c.rect(0., 37., 160., 19., BLACK);
    c.gradient(0., 38., 160., 14., SILVER, STEEL);
    c.rect(0., 39., 160., 1., DARK);
    c.rect(0., 53., 160., 2., DARK);
    for s in [-1., 1.] {
        let x = 80. + 48. * s;
        // Pressed vinyl, a brushed spindle, and a bent tonearm.
        c.ellipse(x, 46., 21., 7., BLACK);
        c.ellipse(x, 45., 21., 6., ICE);
        c.ellipse(x, 45., 20., 5., BLACK);
        c.ellipse(x, 45., 16., 4., STEEL);
        c.ellipse(x, 45., 15., 3., BLACK);
        c.ellipse(x, 45., 7., 2., if s < 0. { AMBER } else { MINT });
        c.rect(x - 1., 44., 2., 2., ICE);
        let a = x + 24. * s;
        c.circle(a, 42., 3., DARK);
        c.line(a, 42., a - 3. * s, 48., 2., BLACK);
        c.line(a - 3. * s, 48., a - 11. * s, 48., 2., BLACK);
        c.line(a, 41., a - 3. * s, 47., 1., ICE);
        c.rect(a - 11. * s - 2., 47., 4., 2., AMBER);
        // Fader bank and illuminated pads.
        let f = 80. + 18. * s;
        c.rect(f - 6., 40., 12., 12., DARK);
        for (j, color) in [MINT, LIME, AMBER].into_iter().enumerate() {
            let y = 41. + 4. * j as f32;
            c.rect(f - 5., y, 4., 2., color);
            c.rect(f + 1., y, 4., 2., color);
        }
        c.rect(f - 6., 53., 12., 1., SILVER);
    }
    c.rect(69., 40., 22., 12., DARK);
    for (x, y) in [(72., 47.), (77., 43.), (82., 45.), (87., 48.)] {
        c.rect(x, 41., 2., 10., BLACK);
        c.rect(x - 1., y, 4., 3., SILVER);
        c.rect(x - 1., y, 4., 1., ICE);
    }
}

fn headphones(c: &mut Canvas) {
    // The arch above the helmet is open to the lights behind Riff.
    for s in [-1., 1.] {
        let arch = [(0., 3.), (15., 3.), (24., 6.), (30., 12.), (31., 19.)];
        for (width, color) in [(6., BLACK), (4., SILVER), (2., STEEL)] {
            for pair in arch.windows(2) {
                let [(x, y), (u, v)] = [pair[0], pair[1]];
                c.line(80. + s * x, y, 80. + s * u, v, width, color);
            }
        }
        let x = 80. + 31. * s;
        c.round(x - 6., 14., 12., 21., 4., BLACK);
        c.round(x - 5., 15., 10., 19., 4., 0xad4b1c);
        c.round(x - 5., 15., 10., 15., 4., AMBER);
        c.round(x - 4., 16., 8., 12., 3., GOLD);
        c.round(x - 3., 18., 6., 13., 2., DARK);
        for y in [20., 23., 26.] {
            c.rect(x - 2., y, 4., 1., AMBER);
        }
        c.round(x - 7. * s - 3., 13., 6., 23., 3., BLACK);
        c.round(x - 7. * s - 2., 15., 4., 19., 2., STEEL);
        c.rect(x - 7. * s, 17., 1., 11., SILVER);
    }
    c.round(64., 1., 32., 5., 2., BLACK);
    c.rect(66., 2., 28., 2., AMBER);
    c.rect(68., 2., 20., 1., GOLD);
}

fn visor(c: &mut Canvas, pose: usize) {
    c.round(53., 6., 54., 34., 13., BLACK);
    c.round(54., 7., 52., 32., 12., SILVER);
    c.round(55., 7., 50., 30., 11., ICE);
    c.round(56., 9., 48., 28., 10., STEEL);
    c.round(57., 10., 46., 26., 9., BLACK);
    c.round(59., 12., 42., 22., 8., 0x11251e);
    for y in [15., 18., 21., 24., 27., 30.] {
        c.rect(62., y, 36., 1., 0x163222);
    }
    c.rect(66., 12., 15., 1., 0x477665);
    c.rect(63., 13., 4., 1., 0x6ba497);
    for s in [-1., 1.] {
        let x = 80. + 10. * s;
        match pose {
            1 => {
                c.line(x - 4., 23., x, 18., 3., LIME);
                c.line(x, 18., x + 4., 23., 3., LIME);
            }
            2 => {
                // Listening in one ear, checking the left-hand record.
                c.round(x - 5., 19., 6., 6., 2., LIME);
                c.rect(x - 4., 20., 2., 1., ICE);
                let y = if s < 0. { 15. } else { 17. };
                c.rect(x - 5., y, 8., 1., LIME);
            }
            3 => {
                c.circle(x, 21., 5., LIME);
                c.circle(x, 21., 3., BLACK);
                c.rect(x - 2., 18., 2., 2., ICE);
            }
            4 => {
                c.rect(x - 4., 22., 8., 2., LIME);
                c.rect(x - 5., 21., 2., 2., LIME);
                c.rect(x + 3., 21., 2., 2., LIME);
            }
            _ => {
                c.round(x - 4., 16., 8., 10., 4., 0x28562b);
                c.round(x - 3., 17., 6., 8., 3., LIME);
                c.rect(x - 2., 18., 2., 2., 0xf4ffcc);
            }
        }
        c.rect(x + 3. * s - 2., 27., 4., 2., AMBER);
    }
    match pose {
        1 => {
            c.round(74., 25., 12., 7., 3., LIME);
            c.rect(74., 25., 12., 2., LIME);
            c.rect(77., 29., 6., 2., 0x228c38);
        }
        2 => c.rect(77., 28., 6., 2., LIME),
        3 => {
            c.circle(80., 29., 4., LIME);
            c.circle(80., 29., 2., BLACK);
        }
        _ => {
            c.rect(74., 26., 2., 3., LIME);
            c.rect(84., 26., 2., 3., LIME);
            c.rect(76., 28., 8., 2., LIME);
            c.rect(78., 30., 4., 1., LIME);
        }
    }
}

fn glove(c: &mut Canvas, s: f32, pose: usize) {
    let raised = (s > 0. && pose == 1) || pose == 3;
    let cue = s < 0. && pose == 2;
    let (x, y) = if raised {
        (80. + 42. * s, if pose == 1 { 21. } else { 30. })
    } else if cue {
        (44., 28.)
    } else {
        (80. + 31. * s, 41.)
    };
    let elbow = if raised || cue { x - s * 6. } else { x };
    for (thickness, tint) in [(8., BLACK), (5., SILVER), (3., STEEL)] {
        c.line(80. + 18. * s, 37., elbow, 38., thickness, tint);
        c.line(elbow, 38., x, y, thickness, tint);
    }
    if raised || cue {
        c.circle(elbow, 38., 3., DARK);
        c.circle(elbow, 38., 2., AMBER);
        c.dot(elbow - 1., 37., GOLD);
    }
    let dir = if raised || cue { -1. } else { 1. };
    c.round(x - 7., y - 5., 14., 10., 4., BLACK);
    c.round(x - 6., y - 4., 12., 8., 4., SILVER);
    c.round(x - 6., y - 4., 11., 6., 3., ICE);
    for dx in [-4., 0., 4.] {
        let top = y + 3. * dir - 4. - if raised && dx == 0. { 2. } else { 0. };
        c.round(x + dx - 2., top, 5., 8., 2., BLACK);
        c.round(x + dx - 1., top + 1., 3., 6., 1., ICE);
        c.rect(x + dx - 1., top + 5., 3., 1., SILVER);
    }
    if raised {
        c.line(x - s * 5., y + 2., x - s * 8., y - 1., 6., BLACK);
        c.line(x - s * 5., y + 2., x - s * 8., y - 1., 3., ICE);
    }
}

pub fn draw(c: &mut Canvas, pose: usize) {
    c.rect(0., 0., 160., 56., 0x070c0e);
    let levels = [7, 6, 5, 6, 7, 9, 10, 8, 6, 5, 4, 5, 7, 8, 6, 4, 5, 7, 6];
    for x in (1..160).step_by(4) {
        let level = levels[x / 4 % levels.len()];
        for j in 0..level {
            let tint = match j {
                0..=5 => 0x36b62d,
                6..=7 => 0xd9d523,
                _ => 0xf16a30,
            };
            c.rect(x as f32, (36 - 3 * j) as f32, 3., 2., tint);
        }
        c.rect(x as f32, (36 - 3 * level) as f32, 3., 1., 0xd3e9cc);
    }
    speaker(c, 15.);
    speaker(c, 145.);
    deck(c);
    visor(c, pose);
    headphones(c);
    glove(c, -1., pose);
    glove(c, 1., pose);
}
