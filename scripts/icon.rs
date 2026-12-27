// Draw Byte directly from the same 24-pixel sprite used by the title bar.
#[path = "../assets/mascot.rs"]
mod mascot;
#[path = "../assets/skyline.rs"]
mod skyline;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut stream = io::stdout().lock();
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--skyline")) {
        return stream.write_all(&skyline::render());
    }
    let sprite = mascot::logo(24);
    for size in [16, 32, 64, 128, 256, 512, 1024] {
        let mut rgba = Vec::with_capacity(size * size * 4);
        for y in 0..size {
            for x in 0..size {
                let mut sum = [0u32; 4];
                let steps = if size < 128 { 8 } else { 2 };
                for j in 0..steps {
                    for i in 0..steps {
                        let scale =
                            |n, k| (n as f32 + (k as f32 + 0.5) / steps as f32) / size as f32;
                        let u = scale(x, i);
                        let v = scale(y, j);
                        let radius = ((u - 0.5).abs().powi(5) + (v - 0.5).abs().powi(5)).powf(0.2);
                        if radius > 0.414 {
                            continue;
                        }
                        let mut color = if radius > 0.401 {
                            [72, 89, 133]
                        } else {
                            [
                                (33. + 15. * (1. - v)) as u8,
                                (25. + 35. * (1. - v)) as u8,
                                (65. + 38. * (1. - v)) as u8,
                            ]
                        };
                        let sx = ((u - 0.5) * 34. + 12.).floor() as i32;
                        let sy = ((v - 0.5) * 34. + 12.).floor() as i32;
                        if (0..24).contains(&sx) && (0..24).contains(&sy) {
                            let idx = ((sy * 24 + sx) * 4) as usize;
                            if sprite[idx + 3] > 0 {
                                color.copy_from_slice(&sprite[idx..idx + 3]);
                            }
                        }
                        for c in 0..3 {
                            sum[c] += color[c] as u32;
                        }
                        sum[3] += 1;
                    }
                }
                let count = sum[3];
                rgba.extend_from_slice(&[
                    (sum[0] / count.max(1)) as u8,
                    (sum[1] / count.max(1)) as u8,
                    (sum[2] / count.max(1)) as u8,
                    (count * 255 / (steps * steps)) as u8,
                ]);
            }
        }
        stream.write_all(&rgba)?;
    }
    Ok(())
}
