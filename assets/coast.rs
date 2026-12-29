//! A small Pacific coastline for the light toolbar. The sky, sun and
//! overlapping ridges are rasterized once and fade into the window edges.
const W: usize = 1440;
const H: usize = 120;
const SKY: u32 = 0xf7f8fb;

fn mix(a: u32, b: u32, amount: f32) -> u32 {
    let t = amount.clamp(0., 1.);
    let a = a.to_be_bytes();
    let b = b.to_be_bytes();
    u32::from_be_bytes(std::array::from_fn(|i| {
        (a[i] as f32 * (1. - t) + b[i] as f32 * t).round() as u8
    }))
}

pub fn render() -> Vec<u8> {
    let mut pixels = vec![0; W * H * 4];
    for col in 0..W {
        let x = col as f32 / (W - 1) as f32;
        let edge = (x.min(1. - x) / 0.32).min(1.);
        let fade = edge * edge * (3. - 2. * edge);
        let sun = (x - 0.51) * 12.;
        // Reflected light on the water, then increasingly near headlands.
        let layers = [
            (
                0.625 + (x * 32.).sin() * 0.055 + (x * 66.).sin() * 0.025,
                0xc1b6e5,
                0xf1ced1,
            ),
            (0.68, 0xffe5c4, 0x81c9ff),
            (
                0.84 + (x * 19. - 2.55).sin() * 0.24 + (x * 32.).sin() * 0.04,
                0x898bde,
                0xb7aef5,
            ),
            (
                0.915 + (x * 17. + 4.7).sin() * 0.19 + (x * 35.).sin() * 0.04,
                0x5286d6,
                0x77bafa,
            ),
            (
                1.075 + (x * 13. - 4.1).sin() * 0.245 + (x * 25.).sin() * 0.04,
                0x3064be,
                0x5795fa,
            ),
        ];
        for row in 0..H {
            let y = row as f32 / H as f32;
            let d = sun.hypot(y - 0.52);
            let sky = mix(0x93c5fc, 0xfcd6dd, y * 1.6);
            let sky = mix(sky, 0xffc797, (1. - d / 1.6).max(0.).powi(2));
            let mut c = mix(sky, 0xfff7e5, (0.17 - d) * H as f32);
            for (height, top, bottom) in layers {
                let depth = y - height;
                if depth > 0. {
                    c = mix(c, mix(top, bottom, depth * 3.), depth * H as f32);
                }
            }
            let [_, r, g, b] = mix(SKY, c, fade).to_be_bytes();
            let i = 4 * (row * W + col);
            pixels[i..i + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    pixels
}
