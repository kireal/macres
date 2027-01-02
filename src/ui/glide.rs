//! Animation is a display offset. A reading is never buffered for playback.
use super::Motion;
use crate::history::History;
use eframe::egui::{Context, Id, Ui, cache::FramePublisher};
use std::time::{Duration, Instant};

pub(super) const FRAME: Duration = Duration::from_millis(29);
const CHART_EASE: Duration = Duration::from_millis(215);
// Settle before the fastest sample (500 ms). Labels always show measured values.
const METER_EASE: Duration = Duration::from_millis(450);

impl Motion {
    pub(super) fn set_for_frame(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("chart-motion"), self));
    }

    pub(super) fn for_frame(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(Id::unique("chart-motion")))
            .unwrap_or(Self::Off)
    }
}

/// A snapshot holds its own charts still without pausing other panels.
pub(super) fn with_frozen<T>(ui: &mut Ui, frozen: bool, draw: impl FnOnce(&mut Ui) -> T) -> T {
    if !frozen {
        return draw(ui);
    }
    let motion = Motion::for_frame(ui.ctx());
    Motion::Off.set_for_frame(ui.ctx());
    let result = draw(ui);
    motion.set_for_frame(ui.ctx());
    result
}

pub(super) fn set_interval(ctx: &Context, millis: u64) {
    ctx.data_mut(|d| d.insert_temp(Id::unique("glide-interval"), Duration::from_millis(millis)));
}

/// Sampling timestamps include sleep. Only use the monotonic arrival
/// instant when scheduling repaints.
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

    fn scroll(self, ctx: &Context, window: u64, now: Instant, width: f32) -> f32 {
        let (Some(changed), Some(step)) = (self.changed, self.history.last_interval()) else {
            return 1.;
        };
        let span = window.min(self.history.elapsed_seconds());
        fraction(ctx, now, changed, step, span as f32 / width.max(1.), None)
    }

    /// Charts may scroll the whole interval. Bar fills settle promptly.
    pub fn progress(self, ctx: &Context, window: u64, now: Instant, mode: Motion) -> (f32, f32) {
        let Some(changed) = self.changed.filter(|_| mode != Motion::Off) else {
            return (1., 1.);
        };
        if self.history.last_interval().is_none() {
            return (1., 1.);
        }
        let elapsed = now.saturating_duration_since(changed);
        let ease = |duration| {
            let t = elapsed.div_duration_f32(duration).min(1.);
            t * t * (3. - 2. * t)
        };
        let chart = if mode == Motion::Glide {
            self.scroll(ctx, window, now, ctx.content_rect().width())
        } else {
            if elapsed < CHART_EASE {
                ctx.request_repaint_after(FRAME);
            }
            ease(CHART_EASE)
        };
        (chart, ease(METER_EASE))
    }
}

/// A speed change moves the next deadline. Spread the distance left on
/// screen over the time remaining, keeping only the last visible position.
/// A task bucket can grow with a second poll, so store distance in seconds.
pub(super) fn fraction(
    ctx: &Context,
    now: Instant,
    changed: Instant,
    step: Duration,
    seconds_per_point: f32,
    bucket: Option<Instant>,
) -> f32 {
    type Positions = FramePublisher<(Instant, Duration), (Instant, f32)>;
    let start = bucket.unwrap_or(changed);
    // The distance to the previous point stays fixed as the bucket grows.
    let key = (start, step.saturating_sub(changed.duration_since(start)));
    let (progress, remaining) = ctx.memory_mut(|m| {
        let period = m.data.get_temp::<Duration>(Id::unique("glide-interval"));
        let end = period.map_or(start + step, |p| changed + p);
        let positions = m.caches.cache::<Positions>();
        let (at, distance) = positions.get(&key).copied().unwrap_or((start, 0.));
        // A dialog can reuse the frame time after a row sampled a later instant.
        // Never rewind a shared curve or discard its progress after a speed change.
        let now = now.max(at);
        let progress = if now >= end {
            1.
        } else {
            let from = (distance / step.as_secs_f32()).min(1.);
            let t = now.saturating_duration_since(at).div_duration_f32(end - at);
            from + (1. - from) * t
        };
        positions.set(key, (now, progress * step.as_secs_f32()));
        (progress, end.saturating_duration_since(now))
    });
    if progress < 1. {
        // Advance by a quarter point, accounting for a change in speed.
        let speed = (1. - progress) * step.as_secs_f32() / remaining.as_secs_f32();
        let delay = Duration::from_secs_f32((seconds_per_point * 0.25 / speed).min(0.6));
        ctx.request_repaint_after(delay.max(FRAME).min(remaining));
    }
    progress
}
