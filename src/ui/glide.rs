//! Playback clock for charts that scroll between readings.
//! Each interval plays for as long as it was measured and starts where the
//! previous one ended. The chart then moves at a constant speed even though
//! readings arrive with some jitter.
use crate::history::History;
use eframe::egui::{Context, Id};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

/// Wait this long after a first or late reading, so that ordinary jitter
/// never leaves playback without the next one.
const BUFFER: Duration = Duration::from_millis(30);
/// Play slightly faster while the chart trails its readings by more than this.
const MAX_LAG: Duration = Duration::from_millis(150);

/// How charts move in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Still,
    Eased,
    Glide,
}

impl Mode {
    pub fn set(self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("chart-motion"), self));
    }

    pub fn get(ctx: &Context) -> Self {
        ctx.data(|d| d.get_temp(Id::unique("chart-motion")))
            .unwrap_or_default()
    }
}

/// A history to draw, and the position between its last two readings.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub history: &'a History,
    pub glide: f32,
}

/// Position of a chart whose latest reading was applied at `changed`. Call it
/// only for a chart on screen, because it asks for the next frame.
pub(super) fn position(ctx: &Context, clock: &Clock, changed: Option<Instant>, window: u64) -> f32 {
    match Mode::get(ctx) {
        Mode::Still => 1.,
        Mode::Eased => changed.map_or(1., |at| ease(ctx, at)),
        Mode::Glide => {
            let now = Instant::now();
            let position = clock.position(now);
            if position < 1. {
                ctx.request_repaint_after(clock.next_frame(now, window));
            }
            position
        }
    }
}

/// A short burst on new data only, paced by the display.
pub(super) fn ease(ctx: &Context, changed: Instant) -> f32 {
    let t = (changed.elapsed().as_secs_f32() / 0.215).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint_after(Duration::from_millis(10));
    }
    t * t * (3.0 - 2.0 * t)
}

/// Readings that arrived while the previous interval was still playing.
pub(super) struct Queue<T> {
    pub clock: Clock,
    waiting: VecDeque<(Instant, T)>,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self {
            clock: Clock::default(),
            waiting: VecDeque::new(),
        }
    }
}

impl<T> Queue<T> {
    pub fn push(&mut self, now: Instant, item: T) {
        self.waiting.push_back((now, item));
    }

    /// The next reading to draw and its arrival. Advance the clock with both.
    pub fn next(&mut self, now: Instant, mode: Mode) -> Option<(Instant, T)> {
        if mode != Mode::Glide {
            self.clock = Clock::default();
        } else if self.clock.playing(now) && self.waiting.len() <= 2 {
            return None;
        }
        let next = self.waiting.pop_front();
        if next.is_none() {
            self.clock.starve(now);
        }
        next
    }

    /// When to come back for a reading that is still waiting.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        (!self.waiting.is_empty()).then(|| self.clock.remaining(now))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Clock {
    start: Option<Instant>,
    length: Duration,
    /// The interval ended before the next reading was available.
    starved: bool,
}

impl Clock {
    pub fn new(start: Instant, interval: Option<Duration>) -> Self {
        Self {
            start: Some(start),
            length: interval.unwrap_or_default(),
            starved: false,
        }
    }

    fn end(&self) -> Option<Instant> {
        Some(self.start? + self.length)
    }

    pub fn playing(&self, now: Instant) -> bool {
        !self.length.is_zero() && self.end().is_some_and(|end| now < end)
    }

    /// Begin the interval that ends with the reading taken at `at`.
    pub fn advance(&mut self, now: Instant, at: Instant, interval: Option<Duration>) {
        // Starting from the exact end keeps the time since the last frame.
        let start = self
            .end()
            .filter(|&end| !self.starved && now.saturating_duration_since(end) < MAX_LAG)
            .unwrap_or(now + BUFFER);
        *self = Self::new(start, interval);
        if start.saturating_duration_since(at) > MAX_LAG {
            self.length = self.length.mul_f32(0.97);
        }
    }

    /// Call after draining readings. A late one starts when it arrives.
    pub fn starve(&mut self, now: Instant) {
        self.starved |= self.start.is_some() && !self.playing(now);
    }

    pub fn position(&self, now: Instant) -> f32 {
        match self.start {
            Some(start) if !self.length.is_zero() => now
                .saturating_duration_since(start)
                .div_duration_f32(self.length)
                .min(1.),
            _ => 1.,
        }
    }

    /// Long windows scroll slowly. Wait until a curve has moved a fraction of
    /// a pixel. Short ones ask early and let the display pace each frame.
    pub fn next_frame(&self, now: Instant, window: u64) -> Duration {
        Duration::from_millis(window / 6).min(self.remaining(now))
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        self.end()
            .map_or(Duration::ZERO, |end| end.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play jittered readings at 60 fps and return the motion in each frame,
    /// in seconds of chart time.
    fn play(arrivals: &[(u64, u64)]) -> Vec<f64> {
        let origin = Instant::now();
        let ms = Duration::from_millis;
        let mut clock = Clock::default();
        let mut next = 1;
        let mut previous = None;
        let mut motion = vec![];
        for frame in 0.. {
            let now = origin + Duration::from_micros(frame * 16_667);
            if !clock.playing(now) {
                if next == arrivals.len() {
                    return motion;
                }
                let (at, lag) = arrivals[next];
                if now >= origin + ms(at + lag) {
                    let step = ms(at - arrivals[next - 1].0);
                    clock.advance(now, origin + ms(at), Some(step));
                    next += 1;
                }
            }
            clock.starve(now);
            if next > 1 {
                let (at, step) = (
                    arrivals[next - 1].0,
                    arrivals[next - 1].0 - arrivals[next - 2].0,
                );
                let shown = at as f64 - step as f64 * (1. - f64::from(clock.position(now)));
                if let Some(old) = previous.replace(shown) {
                    motion.push((shown - old) / 1000.);
                }
            }
        }
        unreachable!()
    }

    #[test]
    fn jittered_readings_scroll_at_a_constant_speed() {
        let steps = [
            1000, 995, 998, 1017, 978, 987, 1040, 978, 1011, 1030, 987, 973,
        ];
        let lags = [14, 3, 5, 4, 10, 5, 0, 4, 10, 14, 10, 4];
        let mut at = 0;
        let arrivals: Vec<_> = steps
            .iter()
            .zip(lags)
            .map(|(step, lag)| {
                at += step;
                (at, lag)
            })
            .collect();
        let motion = play(&arrivals);
        // Skip the buffer before the first interval.
        for (i, &step) in motion.iter().enumerate().skip(3) {
            assert!((step - 0.0167).abs() < 0.0025, "frame {i} moved {step}");
        }
    }

    #[test]
    fn a_late_reading_waits_without_skipping_ahead() {
        let motion = play(&[(0, 0), (1000, 5), (2000, 400), (3000, 5), (4000, 5)]);
        assert!(motion.iter().all(|&step| (0. ..0.02).contains(&step)));
        assert!(motion.iter().filter(|&&step| step == 0.).count() > 15);
    }

    #[test]
    fn a_queue_waits_only_while_gliding() {
        let now = Instant::now();
        let ms = Duration::from_millis;
        let mut queue = Queue::default();
        queue.push(now, 1);
        let (arrived, item) = queue.next(now, Mode::Glide).unwrap();
        assert_eq!(item, 1);
        queue.clock.advance(now, arrived, Some(ms(1000)));
        queue.push(now + ms(990), 2);
        assert!(queue.next(now + ms(990), Mode::Glide).is_none());
        assert_eq!(queue.wait(now + ms(990)), Some(ms(40)));
        assert_eq!(queue.next(now + ms(1031), Mode::Glide).unwrap().1, 2);
        // Leaving Glide releases everything at once.
        queue.clock.advance(now + ms(1031), now, Some(ms(1000)));
        queue.push(now + ms(1040), 3);
        queue.push(now + ms(1041), 4);
        assert_eq!(queue.next(now + ms(1042), Mode::Still).unwrap().1, 3);
        assert_eq!(queue.next(now + ms(1042), Mode::Still).unwrap().1, 4);
        assert!(queue.wait(now + ms(1042)).is_none());
    }

    #[test]
    fn a_gap_has_nothing_to_play() {
        let now = Instant::now();
        let mut clock = Clock::default();
        clock.advance(now, now, None);
        assert_eq!(clock.position(now), 1.);
        assert!(!clock.playing(now));
    }
}
