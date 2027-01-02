//! CPU rasterizer for `egui` meshes.
//!
//! Blends premultiplied sRGB like `egui-wgpu` (`out = src + dst * (1 - src.a)`), without
//! its dithering, and writes opaque `BGRA8` pixels.

use egui::{
    ClippedPrimitive, Color32, ColorImage, ImageData, Mesh, TextureFilter, TextureId,
    TextureOptions, TextureWrapMode, TexturesDelta,
    epaint::{Primitive, Vertex, WHITE_UV},
};
use std::{collections::HashMap, ops::Range, sync::Arc};

struct CpuTexture {
    revision: u64,
    image: Arc<ColorImage>,
    options: TextureOptions,
}

#[derive(Default)]
pub struct Rasterizer {
    textures: HashMap<TextureId, CpuTexture>,
    /// Shared counter so reusing a freed texture ID also invalidates its tiles.
    texture_revision: u64,
}

/// The side of a tile in pixels.
const TILE: usize = 64;

/// A hash of everything drawn over each tile of a frame, in order.
/// Equal hashes mean equal pixels, up to a 64-bit collision.
#[derive(Default, PartialEq)]
pub struct Tiles {
    size: [usize; 2],
    hashes: Vec<u64>,
}

impl Tiles {
    /// The tiles that a buffer holding `old` must draw again.
    pub fn changed_since(&self, old: &Self) -> Damage {
        if self.size != old.size {
            return Damage::all(self.size);
        }
        Damage {
            columns: self.size[0].div_ceil(TILE),
            tiles: self
                .hashes
                .iter()
                .zip(&old.hashes)
                .map(|(now, before)| now != before)
                .collect(),
        }
    }
}

/// What the two buffers hold.
#[derive(Default)]
pub struct Contents {
    pub shown: Tiles,
    back: Tiles,
}

impl Contents {
    /// Take the contents of the buffer to draw next. New buffers hold nothing.
    pub fn begin(&mut self, size: [usize; 2]) -> Tiles {
        let back = std::mem::take(&mut self.back);
        if self.shown.size == size {
            back
        } else {
            Tiles::default()
        }
    }

    pub fn present(&mut self, tiles: Tiles) {
        self.back = std::mem::replace(&mut self.shown, tiles);
    }
}

pub struct Damage {
    columns: usize,
    tiles: Vec<bool>,
}

impl Damage {
    pub fn all(size: [usize; 2]) -> Self {
        let [columns, rows] = size.map(|n| n.div_ceil(TILE));
        Self {
            columns,
            tiles: vec![true; columns * rows],
        }
    }

    fn touches(&self, clip: ClipRect) -> bool {
        let (mut rows, cols) = clip.tiles();
        rows.any(|row| {
            let offset = row * self.columns;
            self.tiles[offset + cols.start..offset + cols.end].contains(&true)
        })
    }

    /// Visit the damaged parts of `bounds`, one run of tiles at a time.
    #[inline(always)]
    fn visit(&self, bounds: ClipRect, mut draw: impl FnMut(ClipRect)) {
        let (rows, columns) = bounds.tiles();
        for row in rows {
            let mut start = columns.start;
            for col in columns.clone() {
                if !self.tiles[row * self.columns + col] {
                    start = col + 1;
                } else if col + 1 == columns.end || !self.tiles[row * self.columns + col + 1] {
                    let run = ClipRect {
                        min_x: (start * TILE) as i32,
                        min_y: (row * TILE) as i32,
                        max_x: ((col + 1) * TILE) as i32,
                        max_y: ((row + 1) * TILE) as i32,
                    };
                    draw(bounds.intersect(run));
                }
            }
        }
    }
}

#[inline(always)]
fn mix(hash: u64, value: u64) -> u64 {
    (hash.rotate_left(5) ^ value).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

impl Rasterizer {
    pub fn apply_textures_set(&mut self, delta: &TexturesDelta) {
        self.texture_revision += u64::from(!delta.set.is_empty());
        for (id, image_deltas) in &delta.set {
            for image_delta in image_deltas {
                let ImageData::Color(src) = &image_delta.image;
                if let Some([px, py]) = image_delta.pos {
                    if let Some(existing) = self.textures.get_mut(id) {
                        existing.options = image_delta.options;
                        existing.revision = self.texture_revision;
                        let dst = Arc::make_mut(&mut existing.image);
                        let [dst_w, dst_h] = dst.resolution();
                        let [src_w, src_h] = src.resolution();
                        let copy_w = src_w.min(dst_w.saturating_sub(px));
                        let copy_h = src_h.min(dst_h.saturating_sub(py));
                        let dst_pixels = dst.pixels_mut();
                        let src_pixels = src.pixels();
                        for row in 0..copy_h {
                            let dst_off = (py + row) * dst_w + px;
                            let src_off = row * src_w;
                            dst_pixels[dst_off..dst_off + copy_w]
                                .copy_from_slice(&src_pixels[src_off..src_off + copy_w]);
                        }
                    }
                } else {
                    self.textures.insert(
                        *id,
                        CpuTexture {
                            revision: self.texture_revision,
                            image: Arc::clone(src),
                            options: image_delta.options,
                        },
                    );
                }
            }
        }
    }

    pub fn apply_textures_free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    /// Hash a frame so that [`Self::paint`] can redraw only what changed.
    pub fn tiles(
        &self,
        size: [usize; 2],
        pixels_per_point: f32,
        clear_color: Color32,
        primitives: &[ClippedPrimitive],
    ) -> Tiles {
        let [columns, rows] = size.map(|n| n.div_ceil(TILE));
        let mut seed = mix(0, pixels_per_point.to_bits().into());
        seed = mix(seed, u32::from_le_bytes(clear_color.to_array()).into());
        let mut hashes = vec![seed; columns * rows];
        for (mesh, clip) in meshes(primitives, pixels_per_point, size) {
            let mut seed = match mesh.texture_id {
                TextureId::Managed(id) => mix(0, id),
                TextureId::User(id) => mix(1, id),
            };
            for edge in [clip.min_x, clip.min_y, clip.max_x, clip.max_y] {
                seed = mix(seed, edge as u64);
            }
            let revision = self
                .textures
                .get(&mesh.texture_id)
                .map_or(0, |t| t.revision);
            let with_texture = mix(seed, revision);
            for shape in shapes(mesh) {
                let bounds = shape.bounds(pixels_per_point, clip);
                if bounds.is_empty() {
                    continue;
                }
                let mut hash = if shape.uses_texture(mesh.texture_id) {
                    with_texture
                } else {
                    seed
                };
                for v in shape.vertices() {
                    let pair =
                        |a: f32, b: f32| u64::from(a.to_bits()) << 32 | u64::from(b.to_bits());
                    hash = mix(hash, pair(v.pos.x, v.pos.y));
                    hash = mix(hash, pair(v.uv.x, v.uv.y));
                    hash = mix(hash, u32::from_le_bytes(v.color.to_array()).into());
                }
                let (rows, cols) = bounds.tiles();
                for row in rows {
                    for col in cols.clone() {
                        let tile = &mut hashes[row * columns + col];
                        *tile = mix(*tile, hash);
                    }
                }
            }
        }
        Tiles { size, hashes }
    }

    /// Draw the damaged tiles of a frame, exactly as a full redraw would.
    pub fn paint(
        &self,
        fb: &mut Framebuffer<'_>,
        pixels_per_point: f32,
        clear_color: Color32,
        primitives: &[ClippedPrimitive],
        damage: &Damage,
    ) {
        let size = [fb.width, fb.height];
        let whole = ClipRect {
            min_x: 0,
            min_y: 0,
            max_x: fb.width as i32,
            max_y: fb.height as i32,
        };
        let clear = Color32::from_rgb(clear_color.r(), clear_color.g(), clear_color.b());
        damage.visit(whole, |area| rasterize_solid_rect(fb, area, clear));
        for (mesh, clip) in meshes(primitives, pixels_per_point, size) {
            if !damage.touches(clip) {
                continue;
            }
            let tex = self.textures.get(&mesh.texture_id);
            rasterize_mesh(fb, mesh, clip, pixels_per_point, tex, damage);
        }
    }
}

/// Meshes with something to draw, and their clip in pixels.
fn meshes(
    primitives: &[ClippedPrimitive],
    ppp: f32,
    [width, height]: [usize; 2],
) -> impl Iterator<Item = (&Mesh, ClipRect)> {
    primitives.iter().filter_map(move |p| {
        let Primitive::Mesh(mesh) = &p.primitive else {
            return None;
        };
        let clip = ClipRect {
            min_x: (p.clip_rect.min.x * ppp).round().max(0.0) as i32,
            min_y: (p.clip_rect.min.y * ppp).round().max(0.0) as i32,
            max_x: (p.clip_rect.max.x * ppp).round().min(width as f32) as i32,
            max_y: (p.clip_rect.max.y * ppp).round().min(height as f32) as i32,
        };
        (!clip.is_empty()).then_some((mesh, clip))
    })
}

#[derive(Clone, Copy)]
pub struct ClipRect {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

impl ClipRect {
    fn is_empty(self) -> bool {
        self.min_x >= self.max_x || self.min_y >= self.max_y
    }

    fn intersect(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.max(other.min_x),
            min_y: self.min_y.max(other.min_y),
            max_x: self.max_x.min(other.max_x),
            max_y: self.max_y.min(other.max_y),
        }
    }

    /// The rows and columns of the tiles this touches.
    #[inline(always)]
    fn tiles(self) -> (Range<usize>, Range<usize>) {
        if self.is_empty() {
            return (0..0, 0..0);
        }
        let range = |min, max| min as usize / TILE..(max as usize).div_ceil(TILE);
        (range(self.min_y, self.max_y), range(self.min_x, self.max_x))
    }
}

/// Opaque `BGRA8` pixels. Rows may be padded to `stride` pixels.
pub struct Framebuffer<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
}

impl Framebuffer<'_> {
    #[inline(always)]
    fn row_mut(&mut self, y: usize) -> &mut [u32] {
        let start = y * self.stride;
        &mut self.pixels[start..start + self.width]
    }

    pub fn to_color_image(&self) -> ColorImage {
        let rows = self.pixels.chunks(self.stride).take(self.height);
        let pixels = rows
            .flat_map(|row| &row[..self.width])
            .map(|p| {
                let [b, g, r, _] = p.to_le_bytes();
                Color32::from_rgb(r, g, b)
            })
            .collect();
        ColorImage::new([self.width, self.height], pixels)
    }
}

#[inline(always)]
const fn pack_bgra(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Exact `round(x / 255.0)` for all `x` in `0..=65025`.
#[inline(always)]
const fn div255(x: u32) -> u32 {
    let t = x + 128;
    (t + (t >> 8)) >> 8
}

#[inline(always)]
fn blend_premul(dst: u32, sr: u32, sg: u32, sb: u32, sa: u32) -> u32 {
    let inv_a = 255 - sa;
    let db = dst & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let r = (sr + div255(dr * inv_a)).min(255);
    let g = (sg + div255(dg * inv_a)).min(255);
    let b = (sb + div255(db * inv_a)).min(255);
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

#[inline(always)]
fn blend_color32(dst: u32, src: Color32) -> u32 {
    let [sr, sg, sb, sa] = src.to_array();
    if sa == 255 {
        pack_bgra(sr, sg, sb)
    } else if sa == 0 && (sr | sg | sb) == 0 {
        dst
    } else {
        blend_premul(dst, sr as u32, sg as u32, sb as u32, sa as u32)
    }
}

#[inline(always)]
fn mul_color32(a: Color32, b: Color32) -> Color32 {
    let [ar, ag, ab, aa] = a.to_array();
    let [br, bg, bb, ba] = b.to_array();
    Color32::from_rgba_premultiplied(
        div255(ar as u32 * br as u32) as u8,
        div255(ag as u32 * bg as u32) as u8,
        div255(ab as u32 * bb as u32) as u8,
        div255(aa as u32 * ba as u32) as u8,
    )
}

enum Shape<'a> {
    /// The left top and right bottom corners of an axis-aligned, evenly tinted rectangle.
    Rect([&'a Vertex; 2]),
    Triangle([&'a Vertex; 3]),
}

impl Shape<'_> {
    fn vertices(&self) -> &[&Vertex] {
        match self {
            Self::Rect(v) => v,
            Self::Triangle(v) => v,
        }
    }

    // Solid fills share the font atlas but never sample its changing glyphs.
    fn uses_texture(&self, id: TextureId) -> bool {
        id != TextureId::default() || self.vertices().iter().any(|v| v.uv != WHITE_UV)
    }

    /// The pixels in `clip` whose centers may be inside this shape.
    fn bounds(&self, ppp: f32, clip: ClipRect) -> ClipRect {
        let (mut min, mut max) = (egui::Pos2::new(f32::MAX, f32::MAX), egui::Pos2::ZERO);
        for v in self.vertices() {
            min = min.min(v.pos);
            max = max.max(v.pos);
        }
        let first = |edge: f32| (edge * ppp - 0.5).ceil() as i32;
        clip.intersect(ClipRect {
            min_x: first(min.x),
            min_y: first(min.y),
            max_x: first(max.x),
            max_y: first(max.y),
        })
    }
}

fn shapes(mesh: &Mesh) -> impl Iterator<Item = Shape<'_>> {
    let mut rest = &mesh.indices[..];
    std::iter::from_fn(move || {
        loop {
            // Consecutive triangle pairs forming an axis-aligned rectangle cover
            // nearly all backgrounds, borders, bars, text glyphs, icons and images.
            if let Some(corners) = rest.first_chunk().and_then(|six| rect_corners(mesh, six)) {
                rest = &rest[6..];
                return Some(Shape::Rect(corners));
            }
            let three: &[u32; 3] = rest.first_chunk()?;
            rest = &rest[3..];
            let [a, b, c] = three.map(|i| mesh.vertices.get(i as usize));
            if let (Some(a), Some(b), Some(c)) = (a, b, c) {
                return Some(Shape::Triangle([a, b, c]));
            }
        }
    })
}

#[inline(always)]
fn rect_corners<'a>(mesh: &'a Mesh, &[a, b, c, d, e, f]: &[u32; 6]) -> Option<[&'a Vertex; 2]> {
    let [lt, rt, lb, rb] = if d == c && e == b {
        [a, b, c, f]
    } else if d == a && e == c {
        [a, b, f, c]
    } else {
        return None;
    }
    .map(|i| mesh.vertices.get(i as usize));
    let (lt, rt, lb, rb) = (lt?, rt?, lb?, rb?);
    (lt.pos.y == rt.pos.y
        && lb.pos.y == rb.pos.y
        && lt.pos.x == lb.pos.x
        && rt.pos.x == rb.pos.x
        && lt.pos.x <= rt.pos.x
        && lt.pos.y <= lb.pos.y
        && lt.color == rt.color
        && lt.color == lb.color
        && lt.color == rb.color
        && lt.uv.y == rt.uv.y
        && lb.uv.y == rb.uv.y
        && lt.uv.x == lb.uv.x
        && rt.uv.x == rb.uv.x)
        .then_some([lt, rb])
}

fn rasterize_mesh(
    fb: &mut Framebuffer<'_>,
    mesh: &Mesh,
    clip: ClipRect,
    ppp: f32,
    tex: Option<&CpuTexture>,
    damage: &Damage,
) {
    for shape in shapes(mesh) {
        let tex = tex.filter(|_| shape.uses_texture(mesh.texture_id));
        let whole = shape.bounds(ppp, clip);
        damage.visit(whole, |area| match shape {
            Shape::Rect([lt, rb]) => {
                let (x0, y0) = (lt.pos.x * ppp, lt.pos.y * ppp);
                let (x1, y1) = (rb.pos.x * ppp, rb.pos.y * ppp);
                match tex {
                    Some(tex) => rasterize_textured_rect(
                        fb, x0, y0, x1, y1, lt.uv.x, lt.uv.y, rb.uv.x, rb.uv.y, lt.color, tex,
                        whole, area,
                    ),
                    None => rasterize_solid_rect(fb, area, lt.color),
                }
            }
            Shape::Triangle([a, b, c]) => {
                rasterize_triangle(fb, a, b, c, ppp, tex, whole, area);
            }
        });
    }
}

fn rasterize_solid_rect(fb: &mut Framebuffer<'_>, area: ClipRect, color: Color32) {
    let [sr, sg, sb, sa] = color.to_array();
    if sa == 0 && (sr | sg | sb) == 0 {
        return;
    }
    let (y0, y1) = (area.min_y, area.max_y);
    let (ux0, ux1) = (area.min_x as usize, area.max_x as usize);

    if sa == 255 {
        let bgra = pack_bgra(sr, sg, sb);
        for y in y0..y1 {
            fb.row_mut(y as usize)[ux0..ux1].fill(bgra);
        }
    } else {
        for y in y0..y1 {
            for dst in &mut fb.row_mut(y as usize)[ux0..ux1] {
                *dst = blend_color32(*dst, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_textured_rect(
    fb: &mut Framebuffer<'_>,
    x_min: f32,
    y_min: f32,
    x_max: f32,
    y_max: f32,
    u_min: f32,
    v_min: f32,
    u_max: f32,
    v_max: f32,
    color: Color32,
    tex: &CpuTexture,
    whole: ClipRect,
    area: ClipRect,
) {
    let [cr, cg, cb, ca] = color.to_array();
    if ca == 0 && (cr | cg | cb) == 0 {
        return;
    }
    let rect_w = x_max - x_min;
    let rect_h = y_max - y_min;
    if rect_w <= 0.0 || rect_h <= 0.0 {
        return;
    }

    let [tex_w, tex_h] = tex.image.resolution();
    if tex_w == 0 || tex_h == 0 {
        return;
    }
    let tex_pixels = tex.image.pixels();
    let tw_f = tex_w as f32;
    let th_f = tex_h as f32;

    let du_tex_dx = (u_max - u_min) * tw_f / rect_w;
    let dv_tex_dy = (v_max - v_min) * th_f / rect_h;
    let u_start = u_min * tw_f + ((whole.min_x as f32 + 0.5) - x_min) * du_tex_dx;
    let v_start = v_min * th_f + ((whole.min_y as f32 + 0.5) - y_min) * dv_tex_dy;

    // Sample positions start at `whole`, so they don't depend on `area`.
    let (skip_x, skip_y) = (area.min_x - whole.min_x, area.min_y - whole.min_y);
    let (y0, y1) = (area.min_y, area.max_y);
    let (ux0, ux1) = (area.min_x as usize, area.max_x as usize);
    let span_w = ux1 - ux0;
    let span_h = (y1 - y0) as usize;
    let white = color == Color32::WHITE;
    let tint = |t| if white { t } else { mul_color32(t, color) };

    // Decide once for the whole clipped quad. A dirty tile of a slightly
    // scaled image must sample exactly as it would in a full redraw.
    let aligned = |start: f32, step: f32, len: i32, limit: usize| {
        let origin = start - 0.5;
        let first = origin.round();
        ((origin - first).abs() < 0.02
            && (step - 1.).abs() * (len as f32) < 0.02
            && first >= 0.
            && first + len as f32 <= limit as f32)
            .then_some(first as usize)
    };
    if tex.options.wrap_mode == TextureWrapMode::ClampToEdge
        && let Some(x) = aligned(u_start, du_tex_dx, whole.max_x - whole.min_x, tex_w)
        && let Some(y) = aligned(v_start, dv_tex_dy, whole.max_y - whole.min_y, tex_h)
    {
        let tx = x + skip_x as usize;
        let ty = y + skip_y as usize;
        for row in 0..span_h {
            let src = &tex_pixels[(ty + row) * tex_w + tx..][..span_w];
            let dst = &mut fb.row_mut(y0 as usize + row)[ux0..ux1];
            for (dst, &t) in dst.iter_mut().zip(src) {
                if t != Color32::TRANSPARENT {
                    *dst = blend_color32(*dst, tint(t));
                }
            }
        }
        return;
    }

    // Otherwise step through the texture in 16.16 fixed point.
    let filter = if du_tex_dx.abs() < 1.0 && dv_tex_dy.abs() < 1.0 {
        tex.options.magnification
    } else {
        tex.options.minification
    };
    let wrap = tex.options.wrap_mode;
    let du_fp = (du_tex_dx * 65536.0) as i64;
    let u0_fp = (u_start * 65536.0) as i64 + du_fp * i64::from(skip_x);
    let dv_fp = (dv_tex_dy * 65536.0) as i64;
    let v0_fp = (v_start * 65536.0) as i64 + dv_fp * i64::from(skip_y);
    let tw_i = tex_w as i32;
    let th_i = tex_h as i32;

    match filter {
        TextureFilter::Nearest => {
            let mut v_fp = v0_fp;
            for y in y0..y1 {
                let ty = wrap_coord((v_fp >> 16) as i32, th_i, wrap);
                let src_row = &tex_pixels[ty * tex_w..(ty + 1) * tex_w];
                let dst_row = &mut fb.row_mut(y as usize)[ux0..ux1];
                let mut u_fp = u0_fp;
                for dst in dst_row {
                    let tx = wrap_coord((u_fp >> 16) as i32, tw_i, wrap);
                    let t = src_row[tx];
                    if t != Color32::TRANSPARENT {
                        *dst = blend_color32(*dst, tint(t));
                    }
                    u_fp += du_fp;
                }
                v_fp += dv_fp;
            }
        }
        TextureFilter::Linear => {
            let mut v_fp = v0_fp - 32768;
            let u_start_shifted = u0_fp - 32768;
            for y in y0..y1 {
                let iy = (v_fp >> 16) as i32;
                let fy = (((v_fp & 0xFFFF) + 128) >> 8) as u32;
                let ty0 = wrap_coord(iy, th_i, wrap);
                let ty1 = wrap_coord(iy + 1, th_i, wrap);
                let row0 = &tex_pixels[ty0 * tex_w..(ty0 + 1) * tex_w];
                let row1 = &tex_pixels[ty1 * tex_w..(ty1 + 1) * tex_w];
                let dst_row = &mut fb.row_mut(y as usize)[ux0..ux1];
                let mut u_fp = u_start_shifted;
                for dst in dst_row {
                    let ix = (u_fp >> 16) as i32;
                    let fx = (((u_fp & 0xFFFF) + 128) >> 8) as u32;
                    let tx0 = wrap_coord(ix, tw_i, wrap);
                    let tx1 = wrap_coord(ix + 1, tw_i, wrap);
                    let t = bilerp_color32(row0[tx0], row0[tx1], row1[tx0], row1[tx1], fx, fy);
                    if t != Color32::TRANSPARENT {
                        *dst = blend_color32(*dst, tint(t));
                    }
                    u_fp += du_fp;
                }
                v_fp += dv_fp;
            }
        }
    }
}

#[inline(always)]
fn wrap_coord(coord: i32, size: i32, mode: TextureWrapMode) -> usize {
    match mode {
        TextureWrapMode::ClampToEdge => coord.clamp(0, size - 1) as usize,
        TextureWrapMode::Repeat => coord.rem_euclid(size) as usize,
        TextureWrapMode::MirroredRepeat => {
            let period = 2 * size;
            let p = coord.rem_euclid(period);
            p.min(period - 1 - p) as usize
        }
    }
}

#[inline(always)]
fn bilerp_color32(tl: Color32, tr: Color32, bl: Color32, br: Color32, fx: u32, fy: u32) -> Color32 {
    if tl == tr && tl == bl && tl == br {
        return tl;
    }
    let ifx = 256 - fx;
    let ify = 256 - fy;
    let [tlr, tlg, tlb, tla] = tl.to_array();
    let [trr, trg, trb, tra] = tr.to_array();
    let [blr, blg, blb, bla] = bl.to_array();
    let [brr, brg, brb, bra] = br.to_array();

    let interp = |c00: u8, c10: u8, c01: u8, c11: u8| -> u8 {
        let top = c00 as u32 * ifx + c10 as u32 * fx;
        let bot = c01 as u32 * ifx + c11 as u32 * fx;
        ((top * ify + bot * fy + 32768) >> 16) as u8
    };
    Color32::from_rgba_premultiplied(
        interp(tlr, trr, blr, brr),
        interp(tlg, trg, blg, brg),
        interp(tlb, trb, blb, brb),
        interp(tla, tra, bla, bra),
    )
}

#[inline(always)]
fn sample_tex(tex: &CpuTexture, u: f32, v: f32, nearest: bool) -> Color32 {
    let [w, h] = tex.image.resolution();
    if w == 0 || h == 0 {
        return Color32::WHITE;
    }
    let wi = w as i32;
    let hi = h as i32;
    let wrap = tex.options.wrap_mode;
    let pixels = tex.image.pixels();
    if nearest {
        let tx = wrap_coord((u * w as f32).floor() as i32, wi, wrap);
        let ty = wrap_coord((v * h as f32).floor() as i32, hi, wrap);
        pixels[ty * w + tx]
    } else {
        let px = u * w as f32 - 0.5;
        let py = v * h as f32 - 0.5;
        let ix = px.floor() as i32;
        let iy = py.floor() as i32;
        let fx = ((px - ix as f32) * 256.0 + 0.5) as u32;
        let fy = ((py - iy as f32) * 256.0 + 0.5) as u32;
        let tx0 = wrap_coord(ix, wi, wrap);
        let tx1 = wrap_coord(ix + 1, wi, wrap);
        let ty0 = wrap_coord(iy, hi, wrap);
        let ty1 = wrap_coord(iy + 1, hi, wrap);
        bilerp_color32(
            pixels[ty0 * w + tx0],
            pixels[ty0 * w + tx1],
            pixels[ty1 * w + tx0],
            pixels[ty1 * w + tx1],
            fx,
            fy,
        )
    }
}

#[inline(always)]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (bx - ax) * (py - ay) - (by - ay) * (px - ax)
}

#[inline(always)]
fn is_top_left(ax: f32, ay: f32, bx: f32, by: f32) -> bool {
    // In screen space (Y down) with positive-area winding:
    // top edge goes left-to-right (dy == 0 && dx > 0); left edge goes bottom-to-top (dy < 0).
    (by < ay) || (by == ay && bx > ax)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_triangle(
    fb: &mut Framebuffer<'_>,
    v0_in: &Vertex,
    v1_in: &Vertex,
    v2_in: &Vertex,
    ppp: f32,
    tex: Option<&CpuTexture>,
    whole: ClipRect,
    redraw: ClipRect,
) {
    let v0 = *v0_in;
    let mut v1 = *v1_in;
    let mut v2 = *v2_in;

    let x0 = v0.pos.x * ppp;
    let y0 = v0.pos.y * ppp;
    let mut x1 = v1.pos.x * ppp;
    let mut y1 = v1.pos.y * ppp;
    let mut x2 = v2.pos.x * ppp;
    let mut y2 = v2.pos.y * ppp;

    let mut area = edge_fn(x0, y0, x1, y1, x2, y2);
    if area.abs() < 1e-4 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut v1, &mut v2);
        std::mem::swap(&mut x1, &mut x2);
        std::mem::swap(&mut y1, &mut y2);
        area = -area;
    }

    // Step from the corner of `whole`, so rounding doesn't depend on `redraw`.
    let (min_x, max_x, min_y) = (whole.min_x, whole.max_x, whole.min_y);

    let inv_area = 1.0 / area;

    // Edge coefficients: e_k(px, py) = a_k * px + b_k * py + c_k
    // e0 = edge(v1, v2) -> weight for v0
    // e1 = edge(v2, v0) -> weight for v1
    // e2 = edge(v0, v1) -> weight for v2
    let step_x0 = -(y2 - y1);
    let step_y0 = x2 - x1;
    let step_x1 = -(y0 - y2);
    let step_y1 = x0 - x2;
    let step_x2 = -(y1 - y0);
    let step_y2 = x1 - x0;

    let tl0 = is_top_left(x1, y1, x2, y2);
    let tl1 = is_top_left(x2, y2, x0, y0);
    let tl2 = is_top_left(x0, y0, x1, y1);

    let start_px = min_x as f32 + 0.5;
    let start_py = min_y as f32 + 0.5;

    let mut e0_row = edge_fn(x1, y1, x2, y2, start_px, start_py);
    let mut e1_row = edge_fn(x2, y2, x0, y0, start_px, start_py);
    let mut e2_row = edge_fn(x0, y0, x1, y1, start_px, start_py);

    let flat_color = v0.color == v1.color && v0.color == v2.color;
    let span_limit = max_x - min_x;

    // Helper: compute tight [t_start, t_end) within 0..span_limit where all 3 edge equations pass.
    let compute_span = |e0: f32, e1: f32, e2: f32| -> Option<(i32, i32)> {
        let mut t_lo: f32 = 0.0;
        let mut t_hi: f32 = (span_limit - 1) as f32;
        for (e, sx, tl) in [(e0, step_x0, tl0), (e1, step_x1, tl1), (e2, step_x2, tl2)] {
            if sx > 0.0 {
                let bound = -e / sx;
                if bound > t_lo {
                    t_lo = bound;
                }
            } else if sx < 0.0 {
                let bound = -e / sx;
                if bound < t_hi {
                    t_hi = bound;
                }
            } else if e < 0.0 || (!tl && e == 0.0) {
                return None;
            }
        }
        // Division can round a pixel on the inclusive left edge just past
        // its center. Let the edge tests below decide that first pixel.
        let mut start = t_lo.floor() as i32;
        let mut end = (t_hi.floor() as i32 + 1).min(span_limit);
        if start >= end {
            return None;
        }
        let inside = |t: i32| {
            let tf = t as f32;
            let v0 = e0 + tf * step_x0;
            let v1 = e1 + tf * step_x1;
            let v2 = e2 + tf * step_x2;
            (if tl0 { v0 >= 0.0 } else { v0 > 0.0 })
                && (if tl1 { v1 >= 0.0 } else { v1 > 0.0 })
                && (if tl2 { v2 >= 0.0 } else { v2 > 0.0 })
        };
        while start < end && !inside(start) {
            start += 1;
        }
        while end > start && !inside(end - 1) {
            end -= 1;
        }
        (start < end).then_some((min_x + start, min_x + end))
    };

    if tex.is_none() && flat_color {
        let color = v0.color;
        for y in min_y..redraw.max_y {
            if y >= redraw.min_y
                && let Some((s, e)) = compute_span(e0_row, e1_row, e2_row)
                && let (s, e) = (s.max(redraw.min_x), e.min(redraw.max_x))
                && s < e
            {
                let span = &mut fb.row_mut(y as usize)[s as usize..e as usize];
                if color.a() == 255 {
                    span.fill(pack_bgra(color.r(), color.g(), color.b()));
                } else {
                    for dst in span {
                        *dst = blend_color32(*dst, color);
                    }
                }
            }
            e0_row += step_y0;
            e1_row += step_y1;
            e2_row += step_y2;
        }
        return;
    }

    // Interpolate color and UV together: antialiased fringes, gradients and
    // textured shapes such as banner fades and rounded avatars.
    let attributes = |v: &egui::epaint::Vertex| {
        let [r, g, b, a] = v.color.to_array().map(f32::from);
        [r, g, b, a, v.uv.x, v.uv.y]
    };
    let (a0, a1, a2) = (attributes(&v0), attributes(&v1), attributes(&v2));
    let mix = |w0: f32, w1: f32, w2: f32| -> [f32; 6] {
        std::array::from_fn(|k| a0[k] * w0 + a1[k] * w1 + a2[k] * w2)
    };
    let dx = mix(step_x0 * inv_area, step_x1 * inv_area, step_x2 * inv_area);
    let dy = mix(step_y0 * inv_area, step_y1 * inv_area, step_y2 * inv_area);
    let texture = tex.map(|tex| {
        let [w, h] = tex.image.resolution().map(|n| n as f32);
        let step = (dx[4].abs().max(dy[4].abs()) * w).max(dx[5].abs().max(dy[5].abs()) * h);
        let filter = if step < 1.0 {
            tex.options.magnification
        } else {
            tex.options.minification
        };
        (tex, filter == TextureFilter::Nearest)
    });

    for y in min_y..redraw.max_y {
        if y >= redraw.min_y
            && let Some((s, e)) = compute_span(e0_row, e1_row, e2_row)
            && s < redraw.max_x
            && e > redraw.min_x
        {
            let sf = (s - min_x) as f32;
            let mut at = mix(
                (e0_row + sf * step_x0) * inv_area,
                (e1_row + sf * step_x1) * inv_area,
                (e2_row + sf * step_x2) * inv_area,
            );
            for _ in s..redraw.min_x {
                for k in 0..6 {
                    at[k] += dx[k];
                }
            }
            let (s, e) = (s.max(redraw.min_x), e.min(redraw.max_x));
            for dst in &mut fb.row_mut(y as usize)[s as usize..e as usize] {
                let channel = |k: usize| (at[k] + 0.5).clamp(0.0, 255.0) as u8;
                let mut color = Color32::from_rgba_premultiplied(
                    channel(0),
                    channel(1),
                    channel(2),
                    channel(3),
                );
                if let Some((tex, nearest)) = texture {
                    color = mul_color32(sample_tex(tex, at[4], at[5], nearest), color);
                }
                *dst = blend_color32(*dst, color);
                for k in 0..6 {
                    at[k] += dx[k];
                }
            }
        }
        e0_row += step_y0;
        e1_row += step_y1;
        e2_row += step_y2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect, pos2};

    // Pad every row, as an IOSurface does, and leave the padding alone.
    fn paint(
        rast: &Rasterizer,
        [width, height]: [usize; 2],
        clear: Color32,
        primitives: &[ClippedPrimitive],
    ) -> ColorImage {
        let stride = width + 3;
        let mut pixels = vec![7; stride * height];
        let mut fb = Framebuffer {
            pixels: &mut pixels,
            width,
            height,
            stride,
        };
        let damage = rast
            .tiles([width, height], 1.0, clear, primitives)
            .changed_since(&Tiles::default());
        rast.paint(&mut fb, 1.0, clear, primitives, &damage);
        let image = fb.to_color_image();
        assert!(pixels.chunks(stride).all(|row| row[width..] == [7; 3]));
        image
    }

    #[test]
    fn solid_and_translucent_rects_match_premultiplied_srgb() {
        let rast = Rasterizer::default();
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(
            Rect::from_min_max(pos2(2.0, 2.0), pos2(6.0, 6.0)),
            Color32::from_rgba_premultiplied(100, 0, 0, 128),
        );
        let prim = ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::ZERO, pos2(10.0, 10.0)),
            primitive: Primitive::Mesh(mesh),
        };
        let img = paint(&rast, [10, 10], Color32::from_rgb(0, 0, 200), &[prim]);
        // Outside rect: clear color (0, 0, 200)
        assert_eq!(img[(0, 0)], Color32::from_rgb(0, 0, 200));
        // Inside rect: r = 100 + 0, b = 0 + round(200 * 127 / 255) = 100
        assert_eq!(img[(3, 3)], Color32::from_rgb(100, 0, 100));
        assert_eq!(img[(6, 6)], Color32::from_rgb(0, 0, 200));
    }

    #[test]
    fn atlas_changes_only_invalidate_tiles_that_sample_it() {
        use egui::epaint::ImageDelta;
        let mut rast = Rasterizer::default();
        let mut mesh = Mesh::default();
        let id = mesh.texture_id;
        let area = |x| Rect::from_min_size(pos2(x, 0.), egui::vec2(TILE as f32, 1.));
        mesh.add_colored_rect(area(0.), Color32::RED);
        mesh.add_rect_with_uv(
            area(TILE as f32),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let primitives = [ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        }];
        let tiles = |r: &Rasterizer| r.tiles([2 * TILE, 1], 1., Color32::BLACK, &primitives);
        let mut delta = TexturesDelta::default();
        delta.set.entry(id).or_default().push(ImageDelta::full(
            ColorImage::filled([2, 1], Color32::WHITE),
            TextureOptions::NEAREST,
        ));
        rast.apply_textures_set(&delta);
        let before = tiles(&rast);
        delta.clear();
        delta.set.entry(id).or_default().push(ImageDelta::partial(
            [1, 0],
            ColorImage::filled([1, 1], Color32::BLACK),
            TextureOptions::NEAREST,
        ));
        rast.apply_textures_set(&delta);
        assert_eq!(tiles(&rast).changed_since(&before).tiles, [false, true]);
        delta.free.insert(id);
        rast.apply_textures_free(&delta);
        assert!(!rast.textures.contains_key(&id));
        delta.clear();
    }

    #[test]
    fn fractional_left_edge_includes_the_pixel_on_it() {
        let mut mesh = Mesh::default();
        for pos in [pos2(0.5, 1.), pos2(10.3, 0.3), pos2(11., 1.)] {
            mesh.colored_vertex(pos, Color32::WHITE);
        }
        mesh.add_triangle(0, 1, 2);
        let tri = ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        };
        let image = paint(&Rasterizer::default(), [11, 1], Color32::BLACK, &[tri]);
        assert_eq!(image[(6, 0)], Color32::BLACK);
        assert_eq!(image[(7, 0)], Color32::WHITE);
    }

    #[test]
    fn adjacent_triangles_have_no_crack_or_double_blend() {
        let rast = Rasterizer::default();
        let mut mesh = Mesh::default();
        let color = Color32::from_rgba_premultiplied(80, 40, 0, 128);
        // Diagonal split of [0, 0]..[8, 8] with non-axis-aligned triangle order to force general path
        mesh.vertices = vec![
            Vertex {
                pos: pos2(0.0, 0.0),
                uv: WHITE_UV,
                color,
            },
            Vertex {
                pos: pos2(8.0, 0.0),
                uv: WHITE_UV,
                color,
            },
            Vertex {
                pos: pos2(8.0, 8.0),
                uv: WHITE_UV,
                color,
            },
            Vertex {
                pos: pos2(0.0, 8.0),
                uv: WHITE_UV,
                color,
            },
        ];
        // Break the canonical quad pattern by reversing the second triangle
        mesh.indices = vec![0, 1, 2, 2, 3, 0];
        let prim = ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::ZERO, pos2(8.0, 8.0)),
            primitive: Primitive::Mesh(mesh),
        };
        let img = paint(&rast, [8, 8], Color32::BLACK, &[prim]);
        // Every single pixel must be blended exactly once (no crack, no double-blend seam).
        let expected = Color32::from_rgb(80, 40, 0);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(img[(x, y)], expected, "mismatch at ({x}, {y})");
            }
        }
    }

    /// The aligned blit, the fixed-point sampler and the triangle path must agree.
    #[test]
    fn textured_paths_agree_on_unscaled_pixels() {
        let texels: Vec<_> = (0..64u8)
            .map(|i| Color32::from_rgba_unmultiplied(i * 4, 255 - i * 3, i, i * 4))
            .collect();
        let id = TextureId::User(1);
        let clear = Color32::from_rgb(30, 60, 90);
        for tint in [
            Color32::WHITE,
            Color32::from_rgba_premultiplied(90, 60, 30, 128),
        ] {
            let expected: Vec<_> = texels
                .iter()
                .map(|&t| {
                    let p = blend_color32(pack_bgra(30, 60, 90), mul_color32(t, tint));
                    let [b, g, r, _] = p.to_le_bytes();
                    Color32::from_rgb(r, g, b)
                })
                .collect();
            for wrap in [TextureWrapMode::ClampToEdge, TextureWrapMode::Repeat] {
                let mut rast = Rasterizer::default();
                rast.textures.insert(
                    id,
                    CpuTexture {
                        revision: 1,
                        image: Arc::new(ColorImage::new([8, 8], texels.clone())),
                        options: TextureOptions {
                            wrap_mode: wrap,
                            ..TextureOptions::NEAREST
                        },
                    },
                );
                let mut mesh = Mesh::with_texture(id);
                let area = Rect::from_min_max(Pos2::ZERO, pos2(8., 8.));
                mesh.add_rect_with_uv(area, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), tint);
                let mut triangles = mesh.clone();
                triangles.indices = vec![0, 1, 2, 3, 2, 1];
                for mesh in [mesh, triangles] {
                    let prim = ClippedPrimitive {
                        clip_rect: area,
                        primitive: Primitive::Mesh(mesh),
                    };
                    assert_eq!(paint(&rast, [8, 8], clear, &[prim]).pixels(), expected);
                }
            }
        }
    }

    /// Two buffers updated in turn must always look like a full redraw.
    #[test]
    fn partial_redraws_match_full_redraws() {
        let ctx = egui::Context::default();
        let icon = |red| {
            let texel = |i: u8| Color32::from_rgb(red, i * 20, 255 - i * 30);
            ColorImage::new([4, 2], (0..8).map(texel).collect())
        };
        // At 2x, stretch 1024 texels across 1025 pixels. A moving crosshair
        // repaints just part of this strip and must use the same sampler.
        let stripes = ctx.load_texture(
            "stripes",
            ColorImage::new([1024, 1], [Color32::BLACK, Color32::WHITE].repeat(512)),
            TextureOptions::LINEAR,
        );
        let mut texture = ctx.load_texture("icon", icon(200), TextureOptions::LINEAR);
        let mut rast = Rasterizer::default();
        let mut contents = Contents::default();
        let mut buffers = [vec![], vec![]];
        let (mut skipped, mut partial) = (0, 0);
        for frame in 0..90 {
            // Resize there and back, so that a stale buffer would have the right size.
            let size = if frame == 65 { [400, 300] } else { [1025, 480] };
            let ppp = if frame > 75 { 1.5 } else { 2.0 };
            let clear = Color32::from_gray(if frame > 80 { 40 } else { 20 });
            let mut events = vec![];
            match frame {
                // Rest on the button until its tooltip opens, then cross the chart.
                5..30 => events.push(egui::Event::PointerMoved(pos2(30., 20.))),
                30..70 if frame % 4 != 0 => {
                    events.push(egui::Event::PointerMoved(pos2(frame as f32 * 3.3, 130.)));
                }
                70 => events.push(egui::Event::PointerGone),
                _ => {}
            }
            if frame == 50 {
                texture.set(icon(90), TextureOptions::LINEAR);
            }
            if frame == 74 {
                contents = Contents::default();
                buffers = [vec![], vec![]];
            }
            let mut input = egui::RawInput {
                time: Some(f64::from(frame) * 0.1),
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(size[0] as f32, size[1] as f32) / ppp,
                )),
                events,
                ..Default::default()
            };
            let viewport = input.viewports.entry(egui::ViewportId::ROOT);
            viewport.or_default().native_pixels_per_point = Some(ppp);
            let mut out = ctx.run_ui(input, |ui| {
                let _ = ui.button("Hover").on_hover_text("A tooltip over the chart");
                ui.label(format!("Sample {}", frame / 20));
                ui.painter().image(
                    texture.id(),
                    Rect::from_min_max(pos2(9.3, 150.), pos2(280., 171.)),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                ui.painter().image(
                    stripes.id(),
                    Rect::from_min_max(pos2(0., 110.), pos2(512.5, 110.5)),
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                let wave = |x: f32| pos2(x, 130. + 40. * (x * 0.07 + (frame / 20) as f32).sin());
                let line = (0..100).map(|i| wave(i as f32 * 3.1)).collect();
                let stroke = egui::Stroke::new(1.3, Color32::from_rgb(90, 180, 250));
                ui.painter().line(line, stroke);
                let mut fade = Mesh::default();
                fade.colored_vertex(pos2(3.3, 90.7), Color32::RED);
                fade.colored_vertex(pos2(290.1, 101.3), Color32::TRANSPARENT);
                fade.colored_vertex(pos2(41.9, 140.2), Color32::BLUE);
                fade.add_triangle(0, 1, 2);
                ui.painter().add(fade);
                if let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| p.y > 90.) {
                    ui.painter().vline(p.x, 90.0..=170., stroke);
                    ui.painter().circle_filled(wave(p.x), 3., Color32::WHITE);
                }
            });
            let primitives = ctx.tessellate(std::mem::take(&mut out.shapes), ppp);
            rast.apply_textures_set(&out.textures_delta);
            out.textures_delta.clear();

            let draw = |pixels: &mut [u32], damage: &Damage| {
                let mut fb = Framebuffer {
                    pixels,
                    width: size[0],
                    height: size[1],
                    stride: size[0],
                };
                rast.paint(&mut fb, ppp, clear, &primitives, damage);
            };
            let tiles = rast.tiles(size, ppp, clear, &primitives);
            let mut expected = vec![0; size[0] * size[1]];
            draw(&mut expected, &tiles.changed_since(&Tiles::default()));
            if contents.shown == tiles {
                skipped += 1;
            } else {
                if buffers[0].len() != expected.len() {
                    buffers = [vec![7; expected.len()], vec![7; expected.len()]];
                }
                let damage = tiles.changed_since(&contents.begin(size));
                partial += usize::from(damage.tiles.contains(&false));
                buffers.swap(0, 1);
                draw(&mut buffers[1], &damage);
                contents.present(tiles);
            }
            assert!(buffers[1] == expected, "frame {frame} differs");
        }
        assert!(
            skipped > 20 && partial > 20,
            "{skipped} skipped, {partial} partial"
        );
    }
}
