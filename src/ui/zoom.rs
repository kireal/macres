//! Window zoom in eighths of the native logical size. None follows the window.
use super::style::*;
use egui::*;

pub(super) const LEVELS: std::ops::RangeInclusive<u8> = 4..=20;

/// Retina scaling is already handled by egui. Limit the current zoom to
/// what fits, keeping the preferred size for when the window grows again.
pub(super) fn scale(size: Vec2, preferred: Option<u8>) -> f32 {
    let fit = (size.x / 960.).min(size.y / 630.).max(0.625);
    let target = match preferred {
        Some(level) => f32::from(level) / 8.,
        None => (size.x / 1510.).min(size.y / 930.).max(1.),
    };
    let level = (target.min(fit) * 8. + 0.01) as u8;
    f32::from(level.clamp(*LEVELS.start(), *LEVELS.end())) / 8.
}

pub(super) fn controls(ui: &Ui, footer: Rect, unit: f32, preferred: &mut Option<u8>) -> Rect {
    let zoom = ui.ctx().zoom_factor();
    let size = ui.max_rect().size() * zoom;
    let current = (zoom * 8.).round() as u8;
    let can_grow = zoom < scale(size, Some(*LEVELS.end()));
    let can_shrink = current > *LEVELS.start();
    let p = ui.painter();
    let pal = palette(ui.ctx());
    let y = footer.center().y;
    let bar = Rect::from_center_size(pos2(footer.right() - 58. * unit, y), vec2(116., 26.) * unit);
    field(p, bar, pal.edge, pal.raised);
    let percent = format!("{}%", zoom * 100.);
    for (id, area, label, enabled, hint, next) in [
        (
            "zoom-out",
            bar.with_max_x(bar.left() + 28. * unit),
            "−",
            can_shrink,
            if can_shrink {
                "Zoom out to show more"
            } else {
                "Minimum zoom"
            },
            Some(current - 1),
        ),
        (
            "zoom-auto",
            bar.shrink2(vec2(28. * unit, 0.)),
            percent.as_str(),
            true,
            if preferred.is_some() {
                "Restore automatic zoom"
            } else {
                "Automatic zoom fits the window"
            },
            None,
        ),
        (
            "zoom-in",
            bar.with_min_x(bar.right() - 28. * unit),
            "+",
            can_grow,
            if can_grow {
                "Zoom in"
            } else {
                "Maximum zoom for this window"
            },
            Some(current + 1),
        ),
    ] {
        let response = if enabled {
            click(ui, area, id)
        } else {
            ui.interact(area, ui.scope_id().with(id), Sense::hover())
        };
        let hot = enabled && (response.hovered() || response.has_focus());
        if hot {
            field(p, area, pal.active_edge, pal.active_bg);
        }
        let color = if !enabled {
            pal.dim
        } else if hot || (next.is_none() && preferred.is_some()) {
            pal.accent
        } else {
            pal.text
        };
        let font = if next.is_none() {
            mono(12. * unit)
        } else {
            sans(17. * unit)
        };
        center(p, area.center().x, y, label, font, color);
        if response.on_hover_text(hint).clicked() && enabled {
            *preferred = next;
            ui.ctx().set_zoom_factor(scale(size, next));
        }
    }
    footer.with_max_x(bar.left() - 12.)
}
