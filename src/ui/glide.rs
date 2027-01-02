//! Animation is a display offset. A reading is never buffered for playback.
use super::Motion;
use crate::history::History;
use eframe::egui::{Context, Id};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(29);
const EASE: Duration = Duration::from_millis(215);

impl Motion {
    pub(super) fn set_for_frame(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("chart-motion"), self));
    }

    pub(super) fn for_frame(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(Id::unique("chart-motion")))
            .unwrap_or(Self::Off)
    }
}

/// Sampling timestamps include sleep. Only measure elapsed time against the
/// monotonic arrival instant, using the recorded interval as a duration.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub history: &'a History,
    pub changed: Option<Instant>,
}

impl Source<'_> {
    /// Sparklines and host details only animate when Glide is selected.
    pub fn glide(self, ctx: &Context, window: u64, now: Instant, width: f32) -> f32 {
        if Motion::for_frame(ctx) != Motion::Glide {
            return 1.;
        }
        self.scroll(ctx, window, now, width)
    }

    pub fn scroll(self, ctx: &Context, window: u64, now: Instant, width: f32) -> f32 {
        let (Some(changed), Some(step)) = (self.changed, self.history.last_interval()) else {
            return 1.;
        };
        let span = window.min(self.history.elapsed_seconds());
        fraction(
            ctx,
            now.saturating_duration_since(changed),
            step,
            span as f32 / width.max(1.),
        )
    }

    /// Charts may scroll the whole interval. Readouts settle promptly.
    pub fn progress(self, ctx: &Context, window: u64, now: Instant, mode: Motion) -> (f32, f32) {
        let Some(changed) = self.changed.filter(|_| mode != Motion::Off) else {
            return (1., 1.);
        };
        let t = now
            .saturating_duration_since(changed)
            .div_duration_f32(EASE)
            .min(1.);
        let eased = t * t * (3. - 2. * t);
        if t < 1. {
            ctx.request_repaint_after(FRAME);
        }
        let chart = if mode == Motion::Glide {
            self.scroll(ctx, window, now, ctx.content_rect().width())
        } else {
            eased
        };
        (chart, eased)
    }
}

/// Use the visible time span, so a new chart still scrolls smoothly when
/// the selected window spans an hour. Stop requesting frames at rest.
pub(super) fn fraction(
    ctx: &Context,
    elapsed: Duration,
    step: Duration,
    seconds_per_point: f32,
) -> f32 {
    if elapsed >= step {
        return 1.;
    }
    // Repaint after a quarter point of movement, at most once per frame.
    let delay = Duration::from_secs_f32((seconds_per_point * 0.25).min(0.6)).max(FRAME);
    ctx.request_repaint_after(delay.min(step - elapsed));
    elapsed.div_duration_f32(step)
}
