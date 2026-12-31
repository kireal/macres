//! Load application icons for visible rows, entirely off the UI thread.
//! A process is identified by PID and creation time. The worker shares one
//! texture per full executable path, including across multiple app instances.

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::ffi::CString;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant};
const SIDE: usize = 32;
const PIXELS: usize = SIDE * SIDE;
const QUEUE: usize = 64;
const MAX_RETRIES: u8 = 1;
type Process = (u32, u64);
enum Icon {
    Pending,
    Unavailable,
    Retry(Instant, u8),
    Ready(TextureHandle),
}
enum IconSource {
    Bundle,
    Process,
}

pub struct IconCache {
    requests: SyncSender<(Process, u8)>,
    replies: Receiver<(Process, Icon)>,
    processes: Cache<Process, Icon, 256>,
}

impl IconCache {
    pub fn new(ctx: &Context) -> Self {
        let (requests, jobs) = sync_channel(QUEUE);
        let (done, replies) = sync_channel(QUEUE);
        let ctx = ctx.clone();
        // Dropping the UI disconnects both channels and ends the worker.
        // If thread creation fails the table simply keeps its fallback sprites.
        let _ = std::thread::Builder::new()
            .name("macres-icons".into())
            .spawn(move || {
                let mut images = Cache::<String, TextureHandle, 128>::new();
                let mut process_images = Cache::<u64, TextureHandle, 64>::new();
                while let Ok((key, attempts)) = jobs.recv() {
                    let image = process_path(key).map_or(Icon::Unavailable, |path| {
                        // Launch Services can register an app after its first
                        // process is visible, or a helper can precede the app.
                        let image = images.get_or_try_load(path, |path| {
                            let (pixels, hash, source) = extract(path, key.0)?;
                            let texture = if matches!(source, IconSource::Process) {
                                if let Some(existing) = process_images.get(&hash) {
                                    existing.clone()
                                } else {
                                    let fresh = ctx.load_texture(
                                        "process icon",
                                        pixels,
                                        TextureOptions::LINEAR,
                                    );
                                    process_images.insert(hash, fresh.clone());
                                    fresh
                                }
                            } else {
                                ctx.load_texture("process icon", pixels, TextureOptions::LINEAR)
                            };
                            Some((texture, source))
                        });
                        match image {
                            Some(texture) => Icon::Ready(texture),
                            None if attempts < MAX_RETRIES => {
                                Icon::Retry(Instant::now() + Duration::from_secs(15), attempts + 1)
                            }
                            None => Icon::Unavailable,
                        }
                    });
                    if done.send((key, image)).is_err() {
                        break;
                    }
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            });
        Self {
            requests,
            replies,
            processes: Cache::new(),
        }
    }

    /// Nonblocking, including the first call for an executable. Pending and
    /// unavailable icons use the same fallback and never requeue every frame.
    pub fn get(&mut self, pid: u32, started: u64, name: &str) -> Option<TextureId> {
        while let Ok((key, image)) = self.replies.try_recv() {
            if let Some(slot) = self.processes.get(&key) {
                *slot = image;
            }
        }
        if pid <= 4 || started == 0 || name.is_empty() {
            return None;
        }
        let key = (pid, started);
        let attempts = match self.processes.get(&key) {
            Some(Icon::Ready(texture)) => return Some(texture.id()),
            Some(Icon::Retry(at, attempts)) if Instant::now() >= *at => *attempts,
            Some(_) => return None,
            None => 0,
        };
        if self.requests.try_send((key, attempts)).is_ok() {
            self.processes.insert(key, Icon::Pending);
        }
        None
    }
}

// Touches are O(1). Search for the oldest entry only on a miss at capacity.
struct Cache<K, V, const LIMIT: usize> {
    entries: HashMap<K, (u64, V)>,
    clock: u64,
}

impl<K: Clone + Eq + Hash, V, const LIMIT: usize> Cache<K, V, LIMIT> {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            clock: 0,
        }
    }

    fn get(&mut self, key: &K) -> Option<&mut V> {
        let (last_used, value) = self.entries.get_mut(key)?;
        self.clock += 1;
        *last_used = self.clock;
        Some(value)
    }

    fn get_or_try_load(
        &mut self,
        key: K,
        load: impl FnOnce(&K) -> Option<(V, IconSource)>,
    ) -> Option<V>
    where
        V: Clone,
    {
        if let Some(value) = self.get(&key) {
            return Some(value.clone());
        }
        let (fresh, source) = load(&key)?;
        // A nested login item can register its own icon before the outer app.
        // A PID-only match belongs exclusively to that process instance.
        if matches!(source, IconSource::Bundle) {
            self.insert(key, fresh.clone());
        }
        Some(fresh)
    }

    fn insert(&mut self, key: K, value: V) {
        if self.entries.len() >= LIMIT
            && !self.entries.contains_key(&key)
            && let Some((oldest, _)) = self.entries.iter().min_by_key(|(_, (age, _))| *age)
        {
            self.entries.remove(&oldest.clone());
        }
        self.clock += 1;
        self.entries.insert(key, (self.clock, value));
    }
}

fn process_path((pid, started): Process) -> Option<String> {
    let path = crate::telemetry::process_path(pid, started)?;
    let (app, _) = path.split_once(".app/")?;
    Some(format!("{app}.app"))
}

fn extract(path: &str, pid: u32) -> Option<(ColorImage, u64, IconSource)> {
    unsafe extern "C" {
        fn mr_icon(path: *const libc::c_char, pid: i32, rgba: *mut u8, side: usize) -> u8;
    }
    let path = CString::new(path).ok()?;
    let mut pixels = [0u8; PIXELS * 4];
    // SAFETY: the native code draws synchronously into our RGBA8 buffer.
    let source = match unsafe { mr_icon(path.as_ptr(), pid as i32, pixels.as_mut_ptr(), SIDE) } {
        1 => IconSource::Bundle,
        2 => IconSource::Process,
        _ => return None,
    };
    let mut hasher = DefaultHasher::new();
    pixels.hash(&mut hasher);
    Some((
        ColorImage::from_rgba_premultiplied([SIDE, SIDE], &pixels),
        hasher.finish(),
        source,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_evicts_the_cold_process_and_separates_reused_pids() {
        let mut cache = Cache::<Process, u8, 2>::new();
        cache.insert((21, 100), 1);
        cache.insert((34, 100), 2);
        assert_eq!(cache.get(&(21, 100)), Some(&mut 1));
        cache.insert((21, 200), 3);
        assert!(cache.get(&(34, 100)).is_none());
        assert_eq!(cache.get(&(21, 100)), Some(&mut 1));
        assert_eq!(cache.get(&(21, 200)), Some(&mut 3));
        assert_eq!(cache.entries.len(), 2);
    }

    #[test]
    fn early_helper_miss_does_not_hide_the_registered_application_icon() {
        let mut cache = Cache::<&str, u8, 4>::new();
        assert_eq!(cache.get_or_try_load("Editor.app", |_| None), None);
        assert_eq!(
            cache.get_or_try_load("Editor.app", |_| Some((7, IconSource::Bundle))),
            Some(7)
        );
        assert_eq!(
            cache.get_or_try_load("Editor.app", |_| unreachable!()),
            Some(7)
        );
    }

    #[test]
    fn nested_login_item_icon_stays_out_of_the_shared_bundle_cache() {
        let mut cache = Cache::<&str, u8, 4>::new();
        assert_eq!(
            cache.get_or_try_load("Editor.app", |_| Some((1, IconSource::Process))),
            Some(1)
        );
        assert!(cache.get(&"Editor.app").is_none());
        assert_eq!(
            cache.get_or_try_load("Editor.app", |_| Some((2, IconSource::Bundle))),
            Some(2)
        );
        assert_eq!(cache.get(&"Editor.app"), Some(&mut 2));
    }

    #[test]
    fn mismatched_creation_time_never_resolves_a_reused_pid() {
        assert!(process_path((std::process::id(), u64::MAX)).is_none());
    }
}
