//! Dash at the shell. Two-pixel blocks for the fox's silhouette, single
//! pixels for glints, the prompt and the mechanical keyboard.
use super::portrait::Canvas;

const INK: u32 = 0x101218;
const SHADE: u32 = 0x512839;
const RUST: u32 = 0xc04a34;
const AMBER: u32 = 0xf67d2d;
const GOLD: u32 = 0xffb54c;
const CREAM: u32 = 0xffedbd;
const WHITE: u32 = 0xfff9e6;
const CORAL: u32 = 0xff7980;
const MINT: u32 = 0x65f6bc;
const CYAN: u32 = 0x65d6ff;
const LILAC: u32 = 0xbd9aff;

fn blocks(c: &mut Canvas, x: f32, y: f32, rows: &[&str], mirror: bool) {
    for (j, row) in rows.iter().enumerate() {
        for (i, cell) in row.bytes().enumerate() {
            let ink = match cell {
                b'.' => continue,
                b's' => SHADE,
                b'r' => RUST,
                b'a' => AMBER,
                b'g' => GOLD,
                b'p' => CORAL,
                b'w' => WHITE,
                b'c' => CREAM,
                b't' => 0xe5a075,
                _ => unreachable!(),
            };
            let left = x + i as f32 * 2.;
            let top = y + j as f32 * 2.;
            c.rect(left, top, 2., 2., ink);
            if mirror {
                c.rect(158. - left, top, 2., 2., ink);
            }
        }
    }
}

fn shell(c: &mut Canvas) {
    c.rect(0., 0., 160., 56., INK);
    c.rect(3., 6., 154., 36., 0x484763);
    c.rect(4., 7., 152., 34., 0x191b2b);
    c.rect(4., 7., 152., 5., 0x31354c);
    for (x, color) in [(6., CORAL), (10., GOLD), (14., MINT)] {
        c.rect(x, 8., 3., 2., color);
    }
    c.rect(21., 11., 17., 1., MINT);
    c.rect(137., 9., 15., 1., 0x757896);
    // Syntax-colored fragments, with empty space around the active prompt.
    for (x, y, w, color) in [
        (9., 16., 7., LILAC),
        (18., 16., 10., CYAN),
        (30., 16., 5., MINT),
        (14., 20., 4., GOLD),
        (20., 20., 16., 0x626c92),
        (38., 20., 6., LILAC),
        (14., 24., 12., MINT),
        (28., 24., 5., 0x626c92),
        (120., 16., 14., LILAC),
        (136., 16., 6., MINT),
        (144., 16., 7., CYAN),
        (136., 20., 8., 0x626c92),
        (146., 20., 5., GOLD),
        (142., 24., 9., 0x626c92),
        (146., 28., 5., CYAN),
    ] {
        c.rect(x, y, w, 2., color);
    }
    for i in -2i32..=2 {
        c.rect(14. - 2. * i.abs() as f32, 33. + 2. * i as f32, 3., 2., MINT);
    }
    c.rect(19., 37., 9., 2., CYAN);
    c.rect(0., 43., 160., 13., 0x25283c);
    c.rect(0., 44., 160., 1., 0x606587);
    c.rect(0., 52., 160., 4., 0x161825);
    c.rect(22., 50., 118., 3., INK);
}

fn tail(c: &mut Canvas) {
    blocks(
        c,
        98.,
        19.,
        &[
            ".............www.....",
            "............wwwww....",
            ".............ccwww...",
            ".............cccwww..",
            "............wwccccw..",
            "...........gwcagccww.",
            "...........gagaaagcw.",
            "..........ggaaaraaac.",
            "........ggaaaaraaraa.",
            "......gggaaaaraaaarr.",
            "...ggggaaaaaaaaaarrr.",
            "..ggaaaaaaaaaaaarrs..",
            ".gaaaaaaraaaaaarrrs..",
            ".raaaaarraaarrrrss...",
            ".sraarrrrrrrrsss.....",
            "..sssrrrrssss........",
            ".....ssss............",
        ],
        false,
    );
}

fn head(c: &mut Canvas, y: f32) {
    // Mirror the left ear, cheek ruff and blaze around the nose.
    blocks(
        c,
        48.,
        y,
        &[
            "..rg............",
            "..rgg...........",
            "..rsag..........",
            "..rsrag.........",
            "..rsppag......gg",
            "..rspppag..gggaa",
            "..rspppraggggaaa",
            "..rrssrraagaaaaa",
            "...rraaaaaaaaaaa",
            "...ggaaaaaaaaaaa",
            "..ggaaaaaaaaaaaa",
            ".gaarraaaaaaaaag",
            "cwwgaaaaaaaaaagc",
            ".ccwwwgaaagaagcw",
            "tcwwwwwwggggccww",
            "..ttcwwwwwwwwwww",
            "....ttccccwwwwww",
            ".......ttccccccc",
            "..........tttttt",
        ],
        true,
    );
    for s in [-1., 1.] {
        c.rect(78. + s * 18., y + 24., 4., 2., CORAL);
        c.rect(78. + s * 12., y + 14., 4., 2., CREAM);
        c.rect(79. + s * 23., y + 9., 2., 4., 0xffab86);
    }
}

fn face(c: &mut Canvas, pose: usize, y: f32) {
    for side in [-1., 1.] {
        let x = 80. + 12. * side;
        let eye = y + 21.;
        match pose {
            1 | 4 => {
                let dir = if pose == 1 { 1. } else { -1. };
                for i in -2i32..=2 {
                    let dy = (i.abs() - 1) as f32 * dir * if pose == 1 { 2. } else { 1. };
                    c.rect(x + i as f32 * 2. - 1., eye + dy, 2., 3., INK);
                }
            }
            2 => {
                c.rect(x - 5., eye - 2., 10., 2., INK);
                c.rect(x - 4., eye, 7., 5., INK);
                c.rect(x - 4., eye, 2., 2., WHITE);
                c.rect(x, eye + 2., 2., 2., MINT);
            }
            _ => {
                let r = if pose == 3 { 6. } else { 4. };
                if pose == 3 {
                    c.round(x - 7., eye - 7., 14., 14., 4., CREAM);
                }
                c.round(x - r, eye - r - 1., r * 2., r * 2. + 1., 3., INK);
                c.rect(x - 2., eye + r - 2., 4., 2., 0x296255);
                c.rect(x - 3., eye - r, 3., 3., WHITE);
                c.rect(x + 1., eye + 1., 2., 2., MINT);
            }
        }
    }
    c.rect(76., y + 25., 8., 3., INK);
    c.rect(78., y + 28., 4., 1., INK);
    c.rect(77., y + 25., 3., 1., 0x785568);
    match pose {
        1 => {
            c.rect(74., y + 30., 12., 2., SHADE);
            c.rect(76., y + 32., 8., 3., SHADE);
            c.rect(77., y + 33., 6., 2., CORAL);
        }
        2 => c.rect(77., y + 32., 6., 1., SHADE),
        3 => {
            c.round(77., y + 30., 6., 6., 2., SHADE);
            c.rect(79., y + 34., 2., 1., CORAL);
            c.rect(113., 14., 3., 8., GOLD);
            c.rect(113., 24., 3., 3., GOLD);
        }
        _ => {
            c.rect(76., y + 32., 8., 2., SHADE);
            c.rect(74., y + 30., 2., 3., SHADE);
            c.rect(84., y + 30., 2., 3., SHADE);
        }
    }
}

fn keyboard(c: &mut Canvas, pose: usize) {
    c.round(40., 42., 80., 13., 2., INK);
    c.rect(42., 43., 76., 9., 0x3c3f5b);
    for row in 0..3 {
        let y = 43. + row as f32 * 3.;
        for k in 0..15 {
            let color = match (row, k) {
                (0, 0) => CORAL,
                (1, 14) => MINT,
                (2, 1 | 13) => LILAC,
                _ => 0x9196b3,
            };
            c.rect(43. + k as f32 * 5., y, 4., 2., color);
        }
    }
    c.rect(68., 49., 24., 2., CYAN);
    c.rect(43., 52., 74., 1., 0x636780);
    for side in [-1., 1.] {
        if pose == 1 && side < 0. {
            // One paw comes off the keyboard to greet the reader.
            c.rect(48., 36., 16., 7., RUST);
            c.rect(47., 35., 14., 5., AMBER);
            c.round(40., 28., 15., 13., 4., SHADE);
            c.round(41., 29., 13., 11., 3., CREAM);
            c.round(44., 34., 7., 5., 2., CORAL);
            for x in [43., 47., 51.] {
                c.rect(x, if x == 47. { 30. } else { 31. }, 2., 2., RUST);
            }
            continue;
        }
        let x = 80. + side * 18.;
        let y = if pose == 2 && side < 0. { 44. } else { 42. };
        c.round(x - 7., y - 4., 14., 10., 3., INK);
        c.round(x - 6., y - 4., 12., 8., 2., RUST);
        c.round(x - 5., y - 4., 10., 6., 2., GOLD);
        c.rect(x - 5., y - 1., 10., 4., CREAM);
        for offset in [-2., 2.] {
            c.rect(x + offset - 1., y + 1., 2., 2., 0xe5a075);
        }
    }
}

pub fn draw(c: &mut Canvas, pose: usize) {
    shell(c);
    tail(c);
    c.rect(60., 32., 40., 13., RUST);
    c.rect(70., 36., 20., 8., CREAM);
    let y = [2., 1., 3., 0., 4.][pose];
    head(c, y);
    face(c, pose, y);
    keyboard(c, pose);
}
