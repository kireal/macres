//! Quill's reading room, drawn at three samples per desk coordinate.
use super::portrait::Canvas;

const PAPER: u32 = 0xfffdf4;
const INK: u32 = 0x25263f;
const IRIS: u32 = 0x5055c4;
const PLUME: u32 = 0x7776dc;
const GOLD: u32 = 0xffb541;

fn library(c: &mut Canvas) {
    c.gradient(0., 0., 160., 56., 0xd5daf8, 0xfff7ee);
    // A quiet city through the window behind the reading desk.
    c.circle(106., 10., 7., 0xfff4ce);
    for i in 0..14 {
        let x = 37. + i as f32 * 8.;
        let y = 14. + (i * 11 % 12) as f32;
        c.rect(x, y, 8., 38. - y, 0xd0d5ee);
        for n in 0..3 {
            c.rect(x + 1.5, y + 2. + n as f32 * 4., 2., 2., 0xebeefa);
        }
    }
    for x in [0., 134.] {
        c.rect(x, 0., 36., 40., 0xb2b5de);
        for y in [16., 36.] {
            for i in 0..6 {
                let color = [0x5659a4, 0x8381db, 0x468e96, 0xf1b565, 0x8171ab, 0x8dbcd5][i];
                let left = x + 1. + 5.6 * i as f32;
                let h = 10. + (i * 5 % 7) as f32;
                c.round(left, y - h, 5., h, 1., color);
                c.rect(left + 1., y - h + 2., 3., 1., 0xffffff);
                c.rect(left + 1., y - 3., 3., 0.6, 0xdee0fe);
            }
            c.rect(x, y, 36., 2., 0xfbf9ff);
            c.rect(x, y + 2., 36., 1., 0xa6a4cb);
        }
    }
    for x in [35., 131.] {
        c.rect(x, 0., 4., 38., 0xf2f4ff);
    }
    c.rect(0., 37., 160., 3., 0xfffdf8);
    c.gradient(0., 40., 160., 16., 0xf2e8de, 0xddd5e8);
    c.ellipse(79., 46., 36., 5., 0xc0bcd9);
    // Brass library lamp with an emerald shade.
    c.ellipse(128., 43., 11., 1.9, 0xb6adbf);
    c.ellipse(128., 41.6, 8., 1.7, 0xb97533);
    c.line(128., 40., 128., 19., 2., 0xb47739);
    c.line(128.4, 40., 128.4, 20., 0.65, 0xffdf93);
    c.line(120., 19., 120., 27., 0.65, 0xd69343);
    c.circle(120., 27., 1.1, GOLD);
    c.circle(128., 11., 1.6, 0xe8a246);
    c.round(117., 11., 22., 10., 5., 0x20625e);
    c.round(118., 11., 20., 8., 4., 0x269786);
    c.round(121., 12., 11., 1.4, 0.7, 0x72d1bb);
    c.ellipse(128., 20., 11., 1.8, 0xffd872);
    c.ellipse(128., 20., 8., 1.1, 0xfffae3);
    // Folded page edges and alternating spines.
    for (x, y, w, color) in [
        (19., 39., 28., 0x4753ad),
        (16., 34., 28., 0x357e82),
        (20., 29., 25., 0xb46658),
    ] {
        c.round(x, y, w, 5., 1.7, color);
        c.round(x + 3., y + 1., w - 3., 3., 0.6, PAPER);
        c.rect(x + 6., y + 2.4, w - 6., 0.6, 0xdcd1c3);
    }
}

fn eyes(c: &mut Canvas, pose: usize, d: f32, y: f32) {
    let x = 80. + 9.5 * d;
    c.circle(x, y, 9.2, 0x393652);
    c.circle(x, y, 8.05, PAPER);
    c.ellipse(x + 4.8 * d, y + 6., 2.6, 1.25, 0xffc1ad);
    if pose == 1 || pose == 4 {
        let h = if pose == 1 { -2. } else { 2. };
        c.line(x - 3.7, y, x, y + h, 1.6, INK);
        c.line(x, y + h, x + 3.7, y, 1.6, INK);
    } else {
        let r = if pose == 3 { 6.4 } else { 5.55 };
        let dx = x - if pose == 2 { 2. * d } else { d };
        let dy = y + if pose == 2 { 1.8 } else { 0. };
        c.circle(dx, dy, r, 0xffbf56);
        c.circle(dx, dy, r - 1.25, INK);
        c.circle(dx - 1.4, dy - 2., 1.65, 0xffffff);
        c.circle(dx + 1.7, dy + 1.3, 0.77, 0xffe7b3);
    }
}

pub fn draw(c: &mut Canvas, pose: usize) {
    library(c);
    let y = [23., 21.5, 25., 20., 26.5][pose];
    c.ellipse(80., 37., 18., 13., IRIS);
    c.ellipse(80., 40., 13., 10., 0xe2defa);
    for d in [-1., 1.] {
        let x = 80. + 21. * d;
        c.poly(
            &[(x, y + 1.), (x + d, y - 18.), (x - 13. * d, y - 13.)],
            0x4947a0,
        );
        c.poly(
            &[
                (x - 2. * d, y - 2.),
                (x - d, y - 14.),
                (x - 10. * d, y - 10.),
            ],
            0xd9b4ef,
        );
    }
    c.ellipse(80., y, 22.5, 17.6, 0x454490);
    c.ellipse(80., y - 0.7, 21.8, 16.8, PLUME);
    for d in [-1., 1.] {
        c.ellipse(80. + 8.4 * d, y + 1., 12.2, 12.3, 0xd8d5ff);
        c.ellipse(80. + 8. * d, y + 2., 11.8, 11.5, PAPER);
        let x = 80. + d * 17.;
        if d > 0. && pose == 1 {
            c.line(x, 39., 109., 27., 9., IRIS);
            c.line(103., 31., 109., 25., 3., PLUME);
        } else {
            c.ellipse(x, y + 15., 5.8, 7.5, 0x5057b0);
            c.ellipse(x, y + 13., 5.6, 6., PLUME);
        }
    }
    for x in [76., 80., 84.] {
        let top = y - if x == 80. { 13. } else { 14. };
        c.line(x - 1., top, x, top + 1.7, 1.4, 0xb7aff8);
        c.line(x + 1., top, x, top + 1.7, 1.4, 0xb7aff8);
    }
    c.line(77., y, 83., y, 1.6, INK);
    eyes(c, pose, -1., y);
    eyes(c, pose, 1., y);
    c.poly(
        &[
            (76.8, y + 4.),
            (80., y + 2.4),
            (83.2, y + 4.),
            (80., y + 9.),
        ],
        0xd87925,
    );
    c.poly(
        &[
            (76.8, y + 4.),
            (80., y + 2.),
            (83.2, y + 4.),
            (80., y + 6.8),
        ],
        GOLD,
    );
    if pose == 3 {
        c.ellipse(80., y + 7.2, 1.5, 1.6, 0x883440);
    }
    // An open, stitched notebook.
    c.ellipse(80., 51., 30., 2.7, 0xbab5d2);
    for d in [-1., 1.] {
        let x = 80. + d * 21.;
        c.poly(
            &[(80., 42.), (x, 41.), (x + 4. * d, 51.), (80., 53.)],
            0x236967,
        );
        c.poly(
            &[(80., 42.), (x, 40.), (x + 3. * d, 49.5), (80., 52.)],
            0xddd0ca,
        );
        c.poly(
            &[(80., 42.), (x, 39.), (x + 2.6 * d, 48.5), (80., 51.)],
            PAPER,
        );
        for i in 0..3 {
            let yy = 43.5 + i as f32 * 2.2;
            c.line(80. + d * 3., yy, x - 2. * d, yy - 1.75, 0.7, 0xb1b1d5);
        }
    }
    c.line(80., 42.5, 80., 51., 1., 0xd7ccbf);
    c.rect(87., 49., 2., 4., IRIS);
}
