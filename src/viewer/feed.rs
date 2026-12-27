//! A single requested GPU readback and one shared, short-lived PNG.
//! No wait or encoding work runs on the UI thread.
use super::*;

const WAIT: Duration = Duration::from_secs(2);
// A missing frame may recover before the next sample. Limit retries even
// when an oversized or occluded window cannot supply one.
const RETRY: Duration = Duration::from_millis(500);
pub(super) type Job = (u64, Arc<egui::ColorImage>);

#[derive(Default)]
pub(super) struct Feed {
    state: Mutex<State>,
    ready: Condvar,
    requested: AtomicU64,
    pub stopped: AtomicBool,
}

#[derive(Default)]
struct State {
    allowed: bool,
    interval: Duration,
    // A new request supersedes a capture. Only a privacy change can
    // interrupt another browser still receiving a previously allowed image.
    permission: u64,
    serial: u64,
    started: Option<Instant>,
    pending: bool,
    image: Option<Arc<Vec<u8>>>,
}

pub(super) enum Reply {
    Private,
    Waiting,
    Png(u64, Arc<Vec<u8>>, Duration),
}

impl Feed {
    pub fn watching(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.allowed && s.started.is_some_and(|t| t.elapsed() < s.interval + WAIT)
    }

    pub fn configure(&self, allowed: bool, interval: Duration) {
        let mut s = self.state.lock().unwrap();
        s.interval = interval;
        if s.allowed != allowed {
            s.allowed = allowed;
            // Invalidate both the last response and callbacks already in Metal.
            self.requested.store(0, Ordering::Release);
            s.permission += 1;
            s.serial += 1;
            s.started = None;
            s.pending = false;
            s.image = None;
            self.ready.notify_all();
        }
    }

    pub fn allowed(&self, permission: u64) -> bool {
        let s = self.state.lock().unwrap();
        s.allowed && s.permission == permission
    }

    // Called only from an authenticated HTTP worker. Share a single image
    // and its sampling deadline among all the browsers viewing this window.
    pub fn request(&self, ctx: &Context) -> Reply {
        let mut s = self.state.lock().unwrap();
        if !s.allowed || self.stopped.load(Ordering::Acquire) {
            return Reply::Private;
        }
        if let Some(t) = s.started {
            let age = t.elapsed();
            if s.pending && age >= WAIT {
                s.pending = false;
                self.ready.notify_all();
            }
            let reuse = if s.image.is_some() { s.interval } else { RETRY };
            if !s.pending && age < reuse {
                return Self::latest(&s);
            }
        }
        let wake = !s.pending;
        if wake {
            s.serial += 1;
            s.started = Some(Instant::now());
            s.pending = true;
            s.image = None;
            self.requested.store(s.serial, Ordering::Release);
        }
        let (serial, permission) = (s.serial, s.permission);
        let deadline = s.started.unwrap() + WAIT;
        if wake {
            // Never acquire an egui lock while holding the frame lock.
            drop(s);
            ctx.request_repaint();
            s = self.state.lock().unwrap();
        }
        let (s, _) = self
            .ready
            .wait_timeout_while(s, deadline.saturating_duration_since(Instant::now()), |s| {
                s.pending && s.serial == serial
            })
            .unwrap();
        if !s.allowed || s.permission != permission {
            return Reply::Private;
        }
        if s.serial != serial {
            return Reply::Waiting;
        }
        Self::latest(&s)
    }

    fn latest(s: &State) -> Reply {
        match (&s.image, s.started) {
            (Some(png), Some(t)) => Reply::Png(
                s.permission,
                png.clone(),
                s.interval.saturating_sub(t.elapsed()),
            ),
            _ => Reply::Waiting,
        }
    }

    pub fn capture(&self, ctx: &Context, tx: &Arc<SyncSender<Job>>) {
        let serial = self.requested.swap(0, Ordering::AcqRel);
        if serial == 0 {
            return;
        }
        if !self.in_flight(serial) {
            return;
        }
        let size = ctx.viewport_rect().size() * ctx.pixels_per_point();
        if !frame::fits([size.x.ceil() as usize, size.y.ceil() as usize]) {
            self.finish(serial, None);
            return;
        }
        let weak = Arc::downgrade(tx);
        ctx.request_screenshot(move |image| {
            if let Some(tx) = weak.upgrade() {
                let _ = tx.try_send((serial, image));
            }
        });
        ctx.request_repaint();
    }

    fn in_flight(&self, serial: u64) -> bool {
        let s = self.state.lock().unwrap();
        s.serial == serial && s.pending && s.started.is_some_and(|t| t.elapsed() < WAIT)
    }

    fn finish(&self, serial: u64, data: Option<Vec<u8>>) {
        let mut s = self.state.lock().unwrap();
        if s.serial == serial {
            s.image = data.map(Arc::new);
            s.pending = false;
            self.ready.notify_all();
        }
    }

    pub fn encode(&self, jobs: Receiver<Job>) {
        let mut job = jobs.recv().ok();
        while let Some((serial, image)) = job {
            if self.in_flight(serial) {
                self.finish(serial, frame::encode(&image));
            }
            drop(image);
            // Let the last PNG go after a quiet interval. From then on,
            // both workers sleep indefinitely until a new request or stop.
            job = match jobs.recv_timeout(Duration::from_secs(6)) {
                Ok(next) => Some(next),
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.state.lock().unwrap().image = None;
                    jobs.recv().ok()
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => None,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stalled_capture_is_waiting_and_can_retry_before_the_five_second_tick() {
        let feed = Arc::new(Feed::default());
        feed.configure(true, Duration::from_secs(5));
        let request = || {
            let feed = feed.clone();
            thread::spawn(move || feed.request(&Context::default()))
        };
        let wait_for = |serial| {
            let end = Instant::now() + Duration::from_secs(1);
            while feed.requested.load(Ordering::Acquire) != serial {
                assert!(Instant::now() < end);
                thread::sleep(Duration::from_millis(1));
            }
        };
        let first = request();
        wait_for(2);
        // Move the original deadline into the past without sleeping.
        feed.state.lock().unwrap().started = Some(Instant::now() - WAIT);
        let second = request();
        wait_for(3);
        feed.finish(3, None);
        assert!(matches!(first.join().unwrap(), Reply::Waiting));
        assert!(matches!(second.join().unwrap(), Reply::Waiting));
        feed.state.lock().unwrap().started = Some(Instant::now() - RETRY);
        let third = request();
        wait_for(4);
        feed.finish(4, Some(vec![1, 2, 3]));
        assert!(matches!(third.join().unwrap(), Reply::Png(..)));
    }
}
