//! Fast, pixel-accurate CPU software rasterizer for `egui` meshes.
//!
//! Matches `egui-wgpu`'s `fs_main_gamma_framebuffer` shader and premultiplied sRGB
//! blend equation (`out = src + dst * (1 - src.a)`), outputting opaque `BGRA8` pixels
//! directly into a locked `IOSurface` (or offscreen capture buffer).

use egui::{
    ClippedPrimitive, Color32, ColorImage, ImageData, Mesh, TextureFilter, TextureId,
    TextureOptions, TextureWrapMode, TexturesDelta,
    epaint::{Primitive, WHITE_UV},
};
use std::{collections::HashMap, sync::Arc};

struct CpuTexture {
    image: Arc<ColorImage>,
    options: TextureOptions,
}

pub struct Rasterizer {
    textures: HashMap<TextureId, CpuTexture>,
}

impl Default for Rasterizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rasterizer {
    pub fn new() -> Self {
        Self {
            textures: HashMap::new(),
        }
    }

    pub fn apply_textures_set(&mut self, delta: &TexturesDelta) {
        for (id, image_deltas) in &delta.set {
            for image_delta in image_deltas {
                let ImageData::Color(src) = &image_delta.image;
                if let Some([px, py]) = image_delta.pos {
                    if let Some(existing) = self.textures.get_mut(id) {
                        existing.options = image_delta.options;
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
                    } else {
                        self.textures.insert(
                            *id,
                            CpuTexture {
                                image: Arc::clone(src),
                                options: image_delta.options,
                            },
                        );
                    }
                } else {
                    self.textures.insert(
                        *id,
                        CpuTexture {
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

    pub fn paint(
        &self,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        stride_px: usize,
        pixels_per_point: f32,
        clear_color: Color32,
        primitives: &[ClippedPrimitive],
    ) {
        if width == 0 || height == 0 || stride_px < width {
            return;
        }
        let clear_bgra = pack_bgra(clear_color.r(), clear_color.g(), clear_color.b());
        for y in 0..height {
            let row = &mut pixels[y * stride_px..y * stride_px + width];
            row.fill(clear_bgra);
        }

        let mut fb = Framebuffer {
            pixels,
            width,
            stride_px,
        };

        for ClippedPrimitive {
            clip_rect,
            primitive,
        } in primitives
        {
            let Primitive::Mesh(mesh) = primitive else {
                continue;
            };
            if mesh.indices.len() < 3 || mesh.vertices.is_empty() {
                continue;
            }
            let min_x = (clip_rect.min.x * pixels_per_point).round().max(0.0) as i32;
            let min_y = (clip_rect.min.y * pixels_per_point).round().max(0.0) as i32;
            let max_x = (clip_rect.max.x * pixels_per_point)
                .round()
                .min(width as f32) as i32;
            let max_y = (clip_rect.max.y * pixels_per_point)
                .round()
                .min(height as f32) as i32;
            if min_x >= max_x || min_y >= max_y {
                continue;
            }
            let clip = ClipRect {
                min_x,
                min_y,
                max_x,
                max_y,
            };
            let tex = self.textures.get(&mesh.texture_id);
            rasterize_mesh(&mut fb, mesh, clip, pixels_per_point, tex);
        }
    }
}

/// Convert a rendered opaque BGRA8 framebuffer into an `egui::ColorImage` for screenshots.
pub fn framebuffer_to_color_image(
    pixels: &[u32],
    width: usize,
    height: usize,
    stride_px: usize,
) -> ColorImage {
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        let row = &pixels[y * stride_px..y * stride_px + width];
        for &p in row {
            out.push(Color32::from_rgba_premultiplied(
                ((p >> 16) & 0xFF) as u8,
                ((p >> 8) & 0xFF) as u8,
                (p & 0xFF) as u8,
                255,
            ));
        }
    }
    ColorImage::new([width, height], out)
}

#[derive(Clone, Copy)]
struct ClipRect {
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
}

struct Framebuffer<'a> {
    pixels: &'a mut [u32],
    width: usize,
    stride_px: usize,
}

impl Framebuffer<'_> {
    #[inline(always)]
    fn row_mut(&mut self, y: usize) -> &mut [u32] {
        let off = y * self.stride_px;
        &mut self.pixels[off..off + self.width]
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

#[inline(always)]
fn is_white_uv(uv: egui::Pos2) -> bool {
    uv.x == WHITE_UV.x && uv.y == WHITE_UV.y
}

fn rasterize_mesh(
    fb: &mut Framebuffer<'_>,
    mesh: &Mesh,
    clip: ClipRect,
    ppp: f32,
    tex: Option<&CpuTexture>,
) {
    let verts = &mesh.vertices;
    let indices = &mesh.indices;
    let default_tex = mesh.texture_id == TextureId::default();
    let mut i = 0;

    while i + 2 < indices.len() {
        // Detect consecutive triangle pairs forming an axis-aligned rectangle (covers
        // nearly all rects, backgrounds, borders, bars, text glyphs, icons, and images).
        if i + 5 < indices.len() {
            let a = indices[i] as usize;
            let b = indices[i + 1] as usize;
            let c = indices[i + 2] as usize;
            let d = indices[i + 3] as usize;
            let e = indices[i + 4] as usize;
            let f = indices[i + 5] as usize;

            let quad = if d == c
                && e == b
                && a < verts.len()
                && b < verts.len()
                && c < verts.len()
                && f < verts.len()
            {
                Some((&verts[a], &verts[b], &verts[c], &verts[f]))
            } else if d == a
                && e == c
                && a < verts.len()
                && b < verts.len()
                && c < verts.len()
                && f < verts.len()
            {
                Some((&verts[a], &verts[b], &verts[f], &verts[c]))
            } else {
                None
            };

            if let Some((v_lt, v_rt, v_lb, v_rb)) = quad
                && v_lt.pos.y == v_rt.pos.y
                && v_lb.pos.y == v_rb.pos.y
                && v_lt.pos.x == v_lb.pos.x
                && v_rt.pos.x == v_rb.pos.x
                && v_lt.pos.x <= v_rt.pos.x
                && v_lt.pos.y <= v_lb.pos.y
                && v_lt.color == v_rt.color
                && v_lt.color == v_lb.color
                && v_lt.color == v_rb.color
            {
                let color = v_lt.color;
                let untextured = default_tex
                    && is_white_uv(v_lt.uv)
                    && is_white_uv(v_rt.uv)
                    && is_white_uv(v_lb.uv)
                    && is_white_uv(v_rb.uv);

                if untextured {
                    rasterize_solid_rect(
                        fb,
                        v_lt.pos.x * ppp,
                        v_lt.pos.y * ppp,
                        v_rt.pos.x * ppp,
                        v_lb.pos.y * ppp,
                        color,
                        clip,
                    );
                    i += 6;
                    continue;
                } else if v_lt.uv.y == v_rt.uv.y
                    && v_lb.uv.y == v_rb.uv.y
                    && v_lt.uv.x == v_lb.uv.x
                    && v_rt.uv.x == v_rb.uv.x
                    && let Some(tex) = tex
                {
                    rasterize_textured_rect(
                        fb,
                        v_lt.pos.x * ppp,
                        v_lt.pos.y * ppp,
                        v_rt.pos.x * ppp,
                        v_lb.pos.y * ppp,
                        v_lt.uv.x,
                        v_lt.uv.y,
                        v_rt.uv.x,
                        v_lb.uv.y,
                        color,
                        tex,
                        clip,
                    );
                    i += 6;
                    continue;
                }
            }
        }

        let i0 = indices[i] as usize;
        let i1 = indices[i + 1] as usize;
        let i2 = indices[i + 2] as usize;
        if i0 < verts.len() && i1 < verts.len() && i2 < verts.len() {
            rasterize_triangle(
                fb,
                &verts[i0],
                &verts[i1],
                &verts[i2],
                ppp,
                default_tex,
                tex,
                clip,
            );
        }
        i += 3;
    }
}

fn rasterize_solid_rect(
    fb: &mut Framebuffer<'_>,
    x_min: f32,
    y_min: f32,
    x_max: f32,
    y_max: f32,
    color: Color32,
    clip: ClipRect,
) {
    let [sr, sg, sb, sa] = color.to_array();
    if sa == 0 && (sr | sg | sb) == 0 {
        return;
    }
    let x0 = ((x_min - 0.5).ceil() as i32).max(clip.min_x);
    let x1 = ((x_max - 0.5).ceil() as i32).min(clip.max_x);
    let y0 = ((y_min - 0.5).ceil() as i32).max(clip.min_y);
    let y1 = ((y_max - 0.5).ceil() as i32).min(clip.max_y);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let (ux0, ux1) = (x0 as usize, x1 as usize);

    if sa == 255 {
        let bgra = pack_bgra(sr, sg, sb);
        for y in y0..y1 {
            fb.row_mut(y as usize)[ux0..ux1].fill(bgra);
        }
    } else {
        let (sr, sg, sb, inv_a) = (sr as u32, sg as u32, sb as u32, 255 - sa as u32);
        for y in y0..y1 {
            let span = &mut fb.row_mut(y as usize)[ux0..ux1];
            for dst in span {
                let d = *dst;
                let db = d & 0xFF;
                let dg = (d >> 8) & 0xFF;
                let dr = (d >> 16) & 0xFF;
                let r = (sr + div255(dr * inv_a)).min(255);
                let g = (sg + div255(dg * inv_a)).min(255);
                let b = (sb + div255(db * inv_a)).min(255);
                *dst = 0xFF00_0000 | (r << 16) | (g << 8) | b;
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
    clip: ClipRect,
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
    let x0 = ((x_min - 0.5).ceil() as i32).max(clip.min_x);
    let x1 = ((x_max - 0.5).ceil() as i32).min(clip.max_x);
    let y0 = ((y_min - 0.5).ceil() as i32).max(clip.min_y);
    let y1 = ((y_max - 0.5).ceil() as i32).min(clip.max_y);
    if x0 >= x1 || y0 >= y1 {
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
    let u_start = u_min * tw_f + ((x0 as f32 + 0.5) - x_min) * du_tex_dx;
    let v_start = v_min * th_f + ((y0 as f32 + 0.5) - y_min) * dv_tex_dy;

    let span_w = (x1 - x0) as usize;
    let span_h = (y1 - y0) as usize;
    let ux0 = x0 as usize;
    let ux1 = x1 as usize;
    let is_white_tint = color == Color32::WHITE;

    // Fast path 2a: 1:1 pixel-aligned blit (nearly all font glyphs & 1:1 icons).
    if (du_tex_dx - 1.0).abs() < 1e-3
        && (dv_tex_dy - 1.0).abs() < 1e-3
        && tex.options.wrap_mode == TextureWrapMode::ClampToEdge
    {
        let u_aligned = u_start - 0.5;
        let v_aligned = v_start - 0.5;
        let tx0_f = u_aligned.round();
        let ty0_f = v_aligned.round();
        if (u_aligned - tx0_f).abs() < 0.02 && (v_aligned - ty0_f).abs() < 0.02 {
            let tx0 = tx0_f as i32;
            let ty0 = ty0_f as i32;
            if tx0 >= 0
                && ty0 >= 0
                && (tx0 as usize + span_w) <= tex_w
                && (ty0 as usize + span_h) <= tex_h
            {
                let utx0 = tx0 as usize;
                let uty0 = ty0 as usize;
                if is_white_tint {
                    for row_idx in 0..span_h {
                        let src_row = &tex_pixels[(uty0 + row_idx) * tex_w + utx0..][..span_w];
                        let dst_row = &mut fb.row_mut(y0 as usize + row_idx)[ux0..ux1];
                        for (dst, &t) in dst_row.iter_mut().zip(src_row.iter()) {
                            if t == Color32::TRANSPARENT {
                                continue;
                            }
                            *dst = blend_color32(*dst, t);
                        }
                    }
                } else {
                    let (cr, cg, cb, ca) = (cr as u32, cg as u32, cb as u32, ca as u32);
                    for row_idx in 0..span_h {
                        let src_row = &tex_pixels[(uty0 + row_idx) * tex_w + utx0..][..span_w];
                        let dst_row = &mut fb.row_mut(y0 as usize + row_idx)[ux0..ux1];
                        for (dst, &t) in dst_row.iter_mut().zip(src_row.iter()) {
                            if t == Color32::TRANSPARENT {
                                continue;
                            }
                            let [tr, tg, tb, ta] = t.to_array();
                            if t == Color32::WHITE {
                                if ca == 255 {
                                    *dst = pack_bgra(cr as u8, cg as u8, cb as u8);
                                } else {
                                    *dst = blend_premul(*dst, cr, cg, cb, ca);
                                }
                            } else {
                                let sr = div255(tr as u32 * cr);
                                let sg = div255(tg as u32 * cg);
                                let sb = div255(tb as u32 * cb);
                                let sa = div255(ta as u32 * ca);
                                if sa == 255 {
                                    *dst = pack_bgra(sr as u8, sg as u8, sb as u8);
                                } else if sa != 0 || (sr | sg | sb) != 0 {
                                    *dst = blend_premul(*dst, sr, sg, sb, sa);
                                }
                            }
                        }
                    }
                }
                return;
            }
        }
    }

    // Fast path 2b: Scaled / fractional axis-aligned textured rect using 16.16 fixed-point UVs.
    let filter = if du_tex_dx.abs() < 1.0 && dv_tex_dy.abs() < 1.0 {
        tex.options.magnification
    } else {
        tex.options.minification
    };
    let wrap = tex.options.wrap_mode;
    let u0_fp = (u_start * 65536.0) as i64;
    let du_fp = (du_tex_dx * 65536.0) as i64;
    let v0_fp = (v_start * 65536.0) as i64;
    let dv_fp = (dv_tex_dy * 65536.0) as i64;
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
                        let s = if is_white_tint {
                            t
                        } else {
                            mul_color32(t, color)
                        };
                        *dst = blend_color32(*dst, s);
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
                        let s = if is_white_tint {
                            t
                        } else {
                            mul_color32(t, color)
                        };
                        *dst = blend_color32(*dst, s);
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
    v0_in: &egui::epaint::Vertex,
    v1_in: &egui::epaint::Vertex,
    v2_in: &egui::epaint::Vertex,
    ppp: f32,
    default_tex: bool,
    tex: Option<&CpuTexture>,
    clip: ClipRect,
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

    let min_x = ((x0.min(x1).min(x2) - 0.5).ceil() as i32).max(clip.min_x);
    let max_x = ((x0.max(x1).max(x2) - 0.5).ceil() as i32).min(clip.max_x);
    let min_y = ((y0.min(y1).min(y2) - 0.5).ceil() as i32).max(clip.min_y);
    let max_y = ((y0.max(y1).max(y2) - 0.5).ceil() as i32).min(clip.max_y);
    if min_x >= max_x || min_y >= max_y {
        return;
    }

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

    let untextured =
        (default_tex && is_white_uv(v0.uv) && is_white_uv(v1.uv) && is_white_uv(v2.uv))
            || tex.is_none();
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
        let mut start = (t_lo.ceil() as i32).max(0);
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
        (start < end).then_some((start, end))
    };

    if untextured && flat_color {
        let color = v0.color;
        let [sr, sg, sb, sa] = color.to_array();
        if sa == 0 && (sr | sg | sb) == 0 {
            return;
        }
        if sa == 255 {
            let bgra = pack_bgra(sr, sg, sb);
            for y in min_y..max_y {
                if let Some((s, e)) = compute_span(e0_row, e1_row, e2_row) {
                    let row = fb.row_mut(y as usize);
                    row[(min_x + s) as usize..(min_x + e) as usize].fill(bgra);
                }
                e0_row += step_y0;
                e1_row += step_y1;
                e2_row += step_y2;
            }
        } else {
            let (sr, sg, sb, inv_a) = (sr as u32, sg as u32, sb as u32, 255 - sa as u32);
            for y in min_y..max_y {
                if let Some((s, e)) = compute_span(e0_row, e1_row, e2_row) {
                    let row = fb.row_mut(y as usize);
                    for dst in &mut row[(min_x + s) as usize..(min_x + e) as usize] {
                        let d = *dst;
                        let db = d & 0xFF;
                        let dg = (d >> 8) & 0xFF;
                        let dr = (d >> 16) & 0xFF;
                        let r = (sr + div255(dr * inv_a)).min(255);
                        let g = (sg + div255(dg * inv_a)).min(255);
                        let b = (sb + div255(db * inv_a)).min(255);
                        *dst = 0xFF00_0000 | (r << 16) | (g << 8) | b;
                    }
                }
                e0_row += step_y0;
                e1_row += step_y1;
                e2_row += step_y2;
            }
        }
        return;
    }

    let c0 = v0.color.to_array();
    let c1 = v1.color.to_array();
    let c2 = v2.color.to_array();
    let dw0_dx = step_x0 * inv_area;
    let dw1_dx = step_x1 * inv_area;
    let dw2_dx = step_x2 * inv_area;

    if untextured {
        // Interpolated vertex colors (AA fringes, gradients).
        let dr_dx = c0[0] as f32 * dw0_dx + c1[0] as f32 * dw1_dx + c2[0] as f32 * dw2_dx;
        let dg_dx = c0[1] as f32 * dw0_dx + c1[1] as f32 * dw1_dx + c2[1] as f32 * dw2_dx;
        let db_dx = c0[2] as f32 * dw0_dx + c1[2] as f32 * dw1_dx + c2[2] as f32 * dw2_dx;
        let da_dx = c0[3] as f32 * dw0_dx + c1[3] as f32 * dw1_dx + c2[3] as f32 * dw2_dx;

        for y in min_y..max_y {
            if let Some((s, e)) = compute_span(e0_row, e1_row, e2_row) {
                let sf = s as f32;
                let w0 = (e0_row + sf * step_x0) * inv_area;
                let w1 = (e1_row + sf * step_x1) * inv_area;
                let w2 = (e2_row + sf * step_x2) * inv_area;
                let mut r = c0[0] as f32 * w0 + c1[0] as f32 * w1 + c2[0] as f32 * w2;
                let mut g = c0[1] as f32 * w0 + c1[1] as f32 * w1 + c2[1] as f32 * w2;
                let mut b = c0[2] as f32 * w0 + c1[2] as f32 * w1 + c2[2] as f32 * w2;
                let mut a = c0[3] as f32 * w0 + c1[3] as f32 * w1 + c2[3] as f32 * w2;
                let row = fb.row_mut(y as usize);
                for dst in &mut row[(min_x + s) as usize..(min_x + e) as usize] {
                    let sr = (r + 0.5).clamp(0.0, 255.0) as u32;
                    let sg = (g + 0.5).clamp(0.0, 255.0) as u32;
                    let sb = (b + 0.5).clamp(0.0, 255.0) as u32;
                    let sa = (a + 0.5).clamp(0.0, 255.0) as u32;
                    if sa == 255 {
                        *dst = pack_bgra(sr as u8, sg as u8, sb as u8);
                    } else if sa != 0 || (sr | sg | sb) != 0 {
                        *dst = blend_premul(*dst, sr, sg, sb, sa);
                    }
                    r += dr_dx;
                    g += dg_dx;
                    b += db_dx;
                    a += da_dx;
                }
            }
            e0_row += step_y0;
            e1_row += step_y1;
            e2_row += step_y2;
        }
        return;
    }

    // General textured triangle (e.g. feathered banner fades, rounded avatars).
    let tex = tex.unwrap();
    let du_dx = v0.uv.x * dw0_dx + v1.uv.x * dw1_dx + v2.uv.x * dw2_dx;
    let dv_dx = v0.uv.y * dw0_dx + v1.uv.y * dw1_dx + v2.uv.y * dw2_dx;
    let du_dy = (v0.uv.x * step_y0 + v1.uv.x * step_y1 + v2.uv.x * step_y2) * inv_area;
    let dv_dy = (v0.uv.y * step_y0 + v1.uv.y * step_y1 + v2.uv.y * step_y2) * inv_area;
    let [tw, th] = tex.image.resolution();
    let tex_step = (du_dx.abs() * tw as f32)
        .max(du_dy.abs() * tw as f32)
        .max(dv_dx.abs() * th as f32)
        .max(dv_dy.abs() * th as f32);
    let nearest = if tex_step < 1.0 {
        tex.options.magnification == TextureFilter::Nearest
    } else {
        tex.options.minification == TextureFilter::Nearest
    };

    let dr_dx = c0[0] as f32 * dw0_dx + c1[0] as f32 * dw1_dx + c2[0] as f32 * dw2_dx;
    let dg_dx = c0[1] as f32 * dw0_dx + c1[1] as f32 * dw1_dx + c2[1] as f32 * dw2_dx;
    let db_dx = c0[2] as f32 * dw0_dx + c1[2] as f32 * dw1_dx + c2[2] as f32 * dw2_dx;
    let da_dx = c0[3] as f32 * dw0_dx + c1[3] as f32 * dw1_dx + c2[3] as f32 * dw2_dx;

    for y in min_y..max_y {
        if let Some((s, e)) = compute_span(e0_row, e1_row, e2_row) {
            let sf = s as f32;
            let w0 = (e0_row + sf * step_x0) * inv_area;
            let w1 = (e1_row + sf * step_x1) * inv_area;
            let w2 = (e2_row + sf * step_x2) * inv_area;
            let mut u = v0.uv.x * w0 + v1.uv.x * w1 + v2.uv.x * w2;
            let mut v = v0.uv.y * w0 + v1.uv.y * w1 + v2.uv.y * w2;
            let mut r = c0[0] as f32 * w0 + c1[0] as f32 * w1 + c2[0] as f32 * w2;
            let mut g = c0[1] as f32 * w0 + c1[1] as f32 * w1 + c2[1] as f32 * w2;
            let mut b = c0[2] as f32 * w0 + c1[2] as f32 * w1 + c2[2] as f32 * w2;
            let mut a = c0[3] as f32 * w0 + c1[3] as f32 * w1 + c2[3] as f32 * w2;
            let row = fb.row_mut(y as usize);
            for dst in &mut row[(min_x + s) as usize..(min_x + e) as usize] {
                let t = sample_tex(tex, u, v, nearest);
                if t != Color32::TRANSPARENT {
                    let vc = if flat_color {
                        v0.color
                    } else {
                        Color32::from_rgba_premultiplied(
                            (r + 0.5).clamp(0.0, 255.0) as u8,
                            (g + 0.5).clamp(0.0, 255.0) as u8,
                            (b + 0.5).clamp(0.0, 255.0) as u8,
                            (a + 0.5).clamp(0.0, 255.0) as u8,
                        )
                    };
                    let s = if vc == Color32::WHITE {
                        t
                    } else {
                        mul_color32(t, vc)
                    };
                    *dst = blend_color32(*dst, s);
                }
                u += du_dx;
                v += dv_dx;
                if !flat_color {
                    r += dr_dx;
                    g += dg_dx;
                    b += db_dx;
                    a += da_dx;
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
    use egui::{Pos2, Rect, epaint::Vertex, pos2};

    #[test]
    fn solid_and_translucent_rects_match_premultiplied_srgb() {
        let mut rast = Rasterizer::new();
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(
            Rect::from_min_max(pos2(2.0, 2.0), pos2(6.0, 6.0)),
            Color32::from_rgba_premultiplied(100, 0, 0, 128),
        );
        let prim = ClippedPrimitive {
            clip_rect: Rect::from_min_max(Pos2::ZERO, pos2(10.0, 10.0)),
            primitive: Primitive::Mesh(mesh),
        };
        let mut fb = vec![0u32; 10 * 10];
        rast.paint(
            &mut fb,
            10,
            10,
            10,
            1.0,
            Color32::from_rgb(0, 0, 200),
            &[prim],
        );
        let img = framebuffer_to_color_image(&fb, 10, 10, 10);
        // Outside rect: clear color (0, 0, 200)
        assert_eq!(img[(0, 0)], Color32::from_rgb(0, 0, 200));
        // Inside rect: r = 100 + 0, b = 0 + round(200 * 127 / 255) = 100
        assert_eq!(img[(3, 3)], Color32::from_rgb(100, 0, 100));
        assert_eq!(img[(6, 6)], Color32::from_rgb(0, 0, 200));
        // Ensure apply_textures_set / free roundtrip
        let mut delta = TexturesDelta::default();
        delta
            .set
            .entry(TextureId::Managed(1))
            .or_default()
            .push(egui::epaint::ImageDelta::full(
                ColorImage::filled([2, 2], Color32::WHITE),
                TextureOptions::NEAREST,
            ));
        rast.apply_textures_set(&delta);
        assert!(rast.textures.contains_key(&TextureId::Managed(1)));
        delta.free.insert(TextureId::Managed(1));
        rast.apply_textures_free(&delta);
        assert!(!rast.textures.contains_key(&TextureId::Managed(1)));
        delta.clear();
    }

    #[test]
    fn adjacent_triangles_have_no_crack_or_double_blend() {
        let rast = Rasterizer::new();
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
        let mut fb = vec![0u32; 8 * 8];
        rast.paint(&mut fb, 8, 8, 8, 1.0, Color32::BLACK, &[prim]);
        let img = framebuffer_to_color_image(&fb, 8, 8, 8);
        // Every single pixel must be blended exactly once (no crack, no double-blend seam).
        let expected = Color32::from_rgb(80, 40, 0);
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(img[(x, y)], expected, "mismatch at ({x}, {y})");
            }
        }
    }
}
