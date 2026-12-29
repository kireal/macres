//! The theme switcher reuses each guide’s real portrait and palette.
use super::{glyph::Glyph, style::*};
use eframe::egui::*;

// The app icon and Dock identity are constant. The title in the app is
// drawn with the same materials as the instruments below it.
pub(super) fn brand(p: &Painter, r: Rect, logo: TextureId, pal: &Palette) -> Rect {
    let big = r.height() > 44.;
    let x = r.right() + 7.;
    let y = r.center().y;
    let mark = r.shrink(4.);
    let at = |x: f32, y: f32| mark.min + vec2(x, y) * mark.size();
    match pal.id {
        Skin::Terminal => {
            let size = if big { 24. } else { 21. };
            let start = r.left() + 5.;
            p.add(Shape::line(
                vec![
                    pos2(start, y - 8.),
                    pos2(start + 9., y),
                    pos2(start, y + 8.),
                ],
                Stroke::new(3., pal.accent),
            ));
            let label = left(p, start + 18., y, "macres", mono(size), pal.bright);
            let cursor = rect(label.right() + 4., y - size * 0.40, size * 0.48, size * 0.8);
            fill(p, cursor, pal.accent);
            return label.with_max_x(cursor.right());
        }
        Skin::Night => {
            p.image(
                logo,
                r,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        Skin::Expanse => {
            // A flight path crossing the orbit twice.
            p.circle_stroke(
                mark.center(),
                mark.width() * 0.39,
                Stroke::new(1.6, pal.accent),
            );
            p.line_segment(
                [at(0.06, 0.78), at(0.94, 0.22)],
                Stroke::new(1.6, pal.accent),
            );
            p.circle_filled(at(0.17, 0.71), 4.2, pal.header);
            p.circle_filled(at(0.17, 0.71), 2.6, pal.secondary);
            p.add(Shape::convex_polygon(
                vec![at(0.40, 0.40), at(0.81, 0.30), at(0.56, 0.66)],
                pal.bright,
                Stroke::NONE,
            ));
        }
        Skin::Winamp | Skin::MacOS => {
            let mac = pal.id == Skin::MacOS;
            if mac {
                p.rect_filled(mark, 10., pal.accent);
                p.circle_filled(at(0.23, 0.23), 1.6, Color32::WHITE);
            } else {
                field(p, mark, pal.readout_edge, pal.inset);
                hline(p, mark.left() + 3., y, mark.width() - 6., pal.line);
            }
            let line = [
                (0.12, 0.58),
                (0.29, 0.58),
                (0.40, 0.29),
                (0.54, 0.78),
                (0.66, 0.45),
                (0.73, 0.58),
                (0.88, 0.58),
            ];
            p.add(Shape::line(
                line.map(|(x, y)| at(x, y)).to_vec(),
                Stroke::new(2.5, if mac { Color32::WHITE } else { pal.warning }),
            ));
            if mac {
                return left(
                    p,
                    x,
                    y,
                    "MacRes",
                    sans(if big { 26. } else { 23. }),
                    pal.bright,
                );
            }
        }
    }
    let font = pal.display(if big { 43. } else { 38. });
    let first = left(p, x, y, "MAC", font.clone(), pal.bright);
    left(p, first.right(), y, "RES", font, pal.accent)
}

// All sources are trusted, build-time-encoded RGBA8 artwork.
pub(super) fn texture(
    ctx: &Context,
    name: &str,
    bytes: &'static [u8],
    sampling: TextureOptions,
) -> TextureHandle {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("embedded PNG");
    let mut rgba = vec![0; reader.output_buffer_size().expect("bounded artwork")];
    let info = reader.next_frame(&mut rgba).expect("embedded RGBA");
    let size = [info.width as usize, info.height as usize];
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied(size, &rgba),
        sampling,
    )
}

#[derive(Default)]
pub(super) struct Artwork {
    skies: [std::cell::OnceCell<TextureHandle>; Skin::ALL.len()],
}

impl Artwork {
    pub fn header(&self, p: &Painter, r: Rect, opening: Rect, skin: Skin) {
        if matches!(skin, Skin::Winamp | Skin::Terminal) {
            return;
        }
        let image = self.skies[skin as usize].get_or_init(|| {
            let (bytes, sampling): (&[u8], _) = match skin {
                Skin::Night => (
                    include_bytes!(concat!(env!("OUT_DIR"), "/skyline.png")),
                    TextureOptions::NEAREST,
                ),
                Skin::Expanse => (
                    include_bytes!(concat!(env!("OUT_DIR"), "/orbit.png")),
                    TextureOptions::LINEAR,
                ),
                Skin::MacOS => (
                    include_bytes!(concat!(env!("OUT_DIR"), "/coast.png")),
                    TextureOptions::LINEAR,
                ),
                Skin::Winamp | Skin::Terminal => unreachable!(),
            };
            texture(p.ctx(), skin.name(), bytes, sampling)
        });
        if skin == Skin::Night {
            let width = (r.height() * 12.).min(r.width() - 635.);
            let sky = Rect::from_center_size(r.center() - vec2(10., 0.), vec2(width, r.height()));
            p.image(
                image.id(),
                sky,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            return;
        }

        // Frame the subject between the scope switch and the guide. Crop
        // the edges on narrow windows rather than squeezing the whole scene.
        let gap = opening.width().max(0.);
        let width = if skin == Skin::MacOS {
            r.height() * 12.
        } else {
            (r.height() * 12.).min((gap * 3.65).max(380.))
        };
        let visible = (gap + 190.).min(width);
        let origin = opening.center().x - 0.5 * visible;
        let span = visible / width;
        let shift = if skin == Skin::Expanse {
            (0.14 * (1. - span)).min(0.055)
        } else {
            0.
        };
        let mut mesh = Mesh::with_texture(image.id());
        for (x, alpha) in [(0., 0), (80., 255), (visible - 80., 255), (visible, 0)] {
            let u = 0.5 + shift + (x - 0.5 * visible) / width;
            for (y, v) in [(r.top(), 0.), (r.bottom(), 1.)] {
                mesh.vertices.push(epaint::Vertex {
                    pos: pos2(origin + x, y),
                    uv: pos2(u, v),
                    color: Color32::from_white_alpha(alpha),
                });
            }
        }
        for i in [0, 2, 4] {
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 2, i + 1, i + 3);
        }
        p.add(mesh);
    }
}

pub(super) const PICKER_HEIGHT: f32 = 148.;

pub(super) fn picker(
    ui: &Ui,
    r: Rect,
    current: Skin,
    guides: &super::byte::Byte,
    error: Option<&str>,
) -> Option<Skin> {
    let pal = current.palette();
    let p = ui.painter();
    let y = r.top() + 16.;
    left(p, r.left(), y, "Theme", sans(15.), pal.bright);
    let guide = current.guide();
    let hint = format!("{}  ·  {}", guide.name(), guide.role());
    right(
        p,
        r.right(),
        y,
        error.unwrap_or(&hint),
        sans(12.5),
        if error.is_some() {
            pal.warning
        } else {
            pal.muted
        },
    );
    let gap = 8.;
    let pitch = (r.width() + gap) / Skin::ALL.len() as f32;
    let mut next = None;
    for (i, id) in Skin::ALL.into_iter().enumerate() {
        let tile = rect(
            r.left() + i as f32 * pitch,
            r.top() + 32.,
            pitch - gap,
            105.,
        );
        let selected = id == current;
        let res = click(ui, tile, ("theme", id));
        let guide = id.guide();
        res.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                selected,
                format!("{} with {}", id.name(), guide.name()),
            )
        });
        let hot = res.has_focus() || res.hovered();
        let border = if selected {
            pal.accent
        } else if hot {
            pal.muted
        } else {
            pal.edge
        };
        let bg = if selected {
            pal.active_bg
        } else if hot {
            pal.raised
        } else {
            pal.inset
        };
        p.rect(
            tile,
            6.,
            bg,
            Stroke::new(if selected { 2. } else { 1. }, border),
            StrokeKind::Inside,
        );
        let preview = tile.shrink(4.).with_max_y(tile.bottom() - 46.);
        guides.preview(p, preview, id);
        let y = tile.bottom() - 33.;
        let fg = if selected { pal.accent } else { pal.bright };
        let name = rect(
            tile.left() + 8.,
            y - 9.,
            tile.width() - if selected { 32. } else { 16. },
            18.,
        );
        let font = sans(13.5);
        let width = p
            .layout_no_wrap(id.name().into(), font.clone(), fg)
            .size()
            .x;
        let scale = (name.width() / width).min(1.);
        left(p, name.left(), y, id.name(), sans(font.size * scale), fg);
        if selected {
            let check = pos2(tile.right() - 16., y);
            p.circle_filled(check, 7.5, fg);
            Glyph::Check.paint(p, check, 10., pal.panel);
        }
        left(
            p,
            tile.left() + 8.,
            y + 18.,
            guide.name(),
            sans(12.),
            pal.muted,
        );
        let swatch = id.palette();
        for (j, c) in [swatch.panel, swatch.accent, swatch.secondary, swatch.memory]
            .into_iter()
            .enumerate()
        {
            let at = pos2(tile.right() - 47. + j as f32 * 11., y + 18.);
            p.circle(at, 4., c, Stroke::new(0.6, pal.edge));
        }
        if res.on_hover_text(guide.hello()).clicked() {
            next = Some(id);
        }
    }
    hline(p, r.left(), r.bottom(), r.width(), pal.line);
    next
}
