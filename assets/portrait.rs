//! Shared build-time drawing surface for the themed guides. Geometry uses
//! the original 160 × 56 desk coordinates, with optional supersampling.
pub struct Canvas {
    pub pixels: Vec<u8>,
    scale: usize,
}

pub fn strip(scale: usize, draw: impl Fn(&mut Canvas, usize)) -> Vec<u8> {
    let mut strip = Vec::new();
    for pose in 0..5 {
        let mut c = Canvas::new(scale);
        draw(&mut c, pose);
        assert!(c.pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
        strip.extend(c.pixels);
    }
    strip
}

impl Canvas {
    pub fn new(scale: usize) -> Self {
        Self {
            pixels: vec![0; 160 * 56 * scale * scale * 4],
            scale,
        }
    }

    // Frame the title panorama behind the desk at its native resolution.
    pub fn window(&mut self, sky: &[u8], left: usize) {
        assert_eq!(self.scale, 3);
        let (rows, _) = self.pixels.as_chunks_mut::<{ 480 * 4 }>();
        for (y, row) in rows.iter_mut().take(120).enumerate() {
            let i = (y * 1440 + left) * 4;
            row.copy_from_slice(&sky[i..i + 480 * 4]);
        }
    }

    fn paint(&mut self, bounds: [f32; 4], color: impl Fn(f32, f32) -> Option<u32>) {
        let [x, y, w, h] = bounds;
        let s = self.scale as f32;
        let start = |v: f32| (v * s).floor() as usize;
        let end = |v: f32| (v * s).ceil() as usize;
        for row in start(y)..end(y + h).min(56 * self.scale) {
            let py = (row as f32 + 0.5) / s;
            if !(y..y + h).contains(&py) {
                continue;
            }
            for col in start(x)..end(x + w).min(160 * self.scale) {
                let px = (col as f32 + 0.5) / s;
                if (x..x + w).contains(&px)
                    && let Some(c) = color(px, py)
                {
                    let i = 4 * (row * 160 * self.scale + col);
                    self.pixels[i..i + 4].copy_from_slice(&((c << 8) | 255).to_be_bytes());
                }
            }
        }
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.paint([x, y, w, h], |_, _| Some(c));
    }

    pub fn dot(&mut self, x: f32, y: f32, c: u32) {
        self.rect(x, y, 1., 1., c);
    }

    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        let r = r.min(w.min(h) * 0.5);
        self.paint([x, y, w, h], |px, py| {
            let dx = ((px - x - w * 0.5).abs() - (w * 0.5 - r)).max(0.);
            let dy = ((py - y - h * 0.5).abs() - (h * 0.5 - r)).max(0.);
            (dx * dx + dy * dy <= r * r).then_some(c)
        });
    }

    pub fn circle(&mut self, x: f32, y: f32, r: f32, c: u32) {
        self.ellipse(x, y, r, r, c);
    }

    pub fn ellipse(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: u32) {
        self.paint([x - rx, y - ry, rx * 2., ry * 2.], |px, py| {
            let dx = (px - x) / rx;
            let dy = (py - y) / ry;
            (dx * dx + dy * dy <= 1.).then_some(c)
        });
    }

    pub fn line(&mut self, x: f32, y: f32, x2: f32, y2: f32, width: f32, c: u32) {
        let r = width * 0.5;
        let (dx, dy) = (x2 - x, y2 - y);
        let len2 = (dx * dx + dy * dy).max(f32::EPSILON);
        self.paint(
            [
                x.min(x2) - r,
                y.min(y2) - r,
                dx.abs() + width,
                dy.abs() + width,
            ],
            |px, py| {
                let t = (((px - x) * dx + (py - y) * dy) / len2).clamp(0., 1.);
                let (u, v) = (px - x - t * dx, py - y - t * dy);
                (u * u + v * v <= r * r).then_some(c)
            },
        );
    }

    pub fn poly(&mut self, points: &[(f32, f32)], c: u32) {
        let Some(&(x, y)) = points.first() else {
            return;
        };
        let (mut x1, mut x2, mut y1, mut y2) = (x, x, y, y);
        for &(a, b) in points {
            x1 = x1.min(a);
            x2 = x2.max(a);
            y1 = y1.min(b);
            y2 = y2.max(b);
        }
        self.paint([x1, y1, x2 - x1, y2 - y1], |px, py| {
            let mut inside = false;
            let (mut ax, mut ay) = points[points.len() - 1];
            for &(bx, by) in points {
                if (ay > py) != (by > py) && px < ax + (bx - ax) * (py - ay) / (by - ay) {
                    inside = !inside;
                }
                (ax, ay) = (bx, by);
            }
            inside.then_some(c)
        });
    }

    pub fn mix(a: u32, b: u32, t: f32) -> u32 {
        let t = t.clamp(0., 1.);
        let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
        u32::from_be_bytes(std::array::from_fn(|i| {
            (a[i] as f32 * (1. - t) + b[i] as f32 * t).round() as u8
        }))
    }

    pub fn gradient(&mut self, x: f32, y: f32, w: f32, h: f32, top: u32, bottom: u32) {
        self.paint([x, y, w, h], |_, py| {
            Some(Self::mix(top, bottom, (py - y) / h))
        });
    }
}
