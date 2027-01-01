//! Read-only Docker Engine API over standard local Unix sockets. Never
//! resolve DOCKER_HOST, Docker contexts or an executable on the user's PATH.
use super::{Container, Engine};
use serde::Deserialize;
use std::{
    collections::HashSet,
    ffi::{CString, c_char, c_long},
    os::unix::{
        ffi::OsStrExt,
        fs::{FileTypeExt, MetadataExt},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const LIST_LIMIT: usize = 4 * 1024 * 1024;
const STATS_LIMIT: usize = 512 * 1024;
const MAX_ROWS: usize = 256;
const ENGINE_BUDGET: Duration = Duration::from_secs(2);
const CALL_BUDGET: Duration = Duration::from_millis(800);

unsafe extern "C" {
    fn mr_docker_get(
        socket: *const c_char,
        url: *const c_char,
        timeout_ms: c_long,
        out: *mut u8,
        capacity: usize,
        status: *mut c_long,
    ) -> usize;
}

struct EngineClient<'a> {
    socket: CString,
    deadline: Instant,
    cancelled: &'a AtomicBool,
}

impl<'a> EngineClient<'a> {
    fn new(path: &Path, cancelled: &'a AtomicBool) -> Option<Self> {
        let socket = CString::new(path.as_os_str().as_bytes()).ok()?;
        Some(Self {
            socket,
            deadline: Instant::now() + ENGINE_BUDGET,
            cancelled,
        })
    }

    fn remaining(&self) -> Duration {
        if self.cancelled.load(Ordering::Relaxed) {
            return Duration::ZERO;
        }
        self.deadline.saturating_duration_since(Instant::now())
    }

    fn get(&self, endpoint: &str, limit: usize) -> Result<Vec<u8>, c_long> {
        let timeout = self.remaining().min(CALL_BUDGET).as_millis() as c_long;
        if timeout == 0 {
            return Err(0);
        }
        let url = CString::new(format!("http://localhost/{endpoint}")).map_err(|_| 0)?;
        let mut status = 0;
        let mut body = Vec::<u8>::with_capacity(limit);
        // SAFETY: both C strings and the exclusive buffer live through this
        // synchronous call. The bridge sets status and bounds each write.
        let n = unsafe {
            mr_docker_get(
                self.socket.as_ptr(),
                url.as_ptr(),
                timeout,
                body.as_mut_ptr(),
                limit,
                &mut status,
            )
        };
        if n == 0 || n > limit {
            return Err(status);
        }
        // SAFETY: the callback wrote exactly these n contiguous bytes.
        unsafe { body.set_len(n) };
        Ok(body)
    }

    fn list(&self, version: &str) -> Result<Vec<Listing>, c_long> {
        let body = self.get(&format!("{version}/containers/json"), LIST_LIMIT)?;
        serde_json::from_slice(&body).map_err(|_| 0)
    }

    fn snapshot(&self, name: &str) -> Engine {
        let mut engine = Engine {
            name: name.into(),
            ..Default::default()
        };
        // Avoid an extra round trip for common engines. If this API
        // version is rejected, negotiate with that local engine.
        let mut version = String::from("v1.44");
        let mut listings = self.list(&version);
        if matches!(listings, Err(400))
            && let Ok(body) = self.get("version", 64 * 1024)
            && let Some(advertised) = engine_version(&body)
            && advertised != version
        {
            version = advertised;
            listings = self.list(&version);
        }
        let Ok(listings) = listings else {
            engine.status = Some("Engine unavailable · check the local Docker socket".into());
            return engine;
        };
        if listings.len() > MAX_ROWS {
            engine.status = Some(format!(
                "Showing up to {MAX_ROWS} of {} containers",
                listings.len()
            ));
        }
        for item in listings.into_iter().take(MAX_ROWS) {
            let Some(mut row) = item.into_row() else {
                continue;
            };
            if !self.remaining().is_zero() {
                let endpoint = format!(
                    "{version}/containers/{}/stats?stream=false&one-shot=true",
                    row.id
                );
                if let Ok(body) = self.get(&endpoint, STATS_LIMIT)
                    && let Ok(stats) = serde_json::from_slice::<Stats>(&body)
                {
                    row.sampled_at = Some(Instant::now());
                    stats.apply(&mut row);
                }
            }
            engine.rows.push(row);
        }
        engine
    }
}

/// Accept only version 1 endpoints with one-shot stats support. Rebuild
/// the path from the parsed number rather than interpolating server data.
fn engine_version(body: &[u8]) -> Option<String> {
    #[derive(Deserialize)]
    struct Version {
        #[serde(rename = "ApiVersion")]
        api: String,
    }
    let v = serde_json::from_slice::<Version>(body).ok()?;
    let minor = v.api.strip_prefix("1.")?.parse::<u16>().ok()?;
    (minor >= 41).then(|| format!("v1.{minor}"))
}

// Deserialize only the fields the table needs. The Engine's container list
// can also contain command lines, labels, port mappings and mounts.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Listing {
    id: String,
    names: Option<Vec<String>>,
    image: Option<String>,
    status: Option<String>,
    state: Option<String>,
}

fn display(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(256).collect()
}

impl Listing {
    fn into_row(self) -> Option<Container> {
        // Do not issue requests for ambiguous prefixes or untrusted paths.
        if self.id.len() != 64 || !self.id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let name = self
            .names
            .as_ref()
            .and_then(|names| names.first())
            .map(|s| display(s.trim_start_matches('/')))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.id[..12].to_owned());
        Some(Container {
            id: self.id,
            name,
            image: display(&self.image.unwrap_or_default()),
            status: display(&self.status.or(self.state).unwrap_or_default()),
            ..Default::default()
        })
    }
}

#[derive(Deserialize)]
struct Stats {
    cpu_stats: Option<Cpu>,
    memory_stats: Option<Memory>,
    pids_stats: Option<Tasks>,
    blkio_stats: Option<Block>,
}
#[derive(Deserialize)]
struct Cpu {
    cpu_usage: Option<Usage>,
}
#[derive(Deserialize)]
struct Usage {
    total_usage: Option<u64>,
}
#[derive(Deserialize)]
struct Tasks {
    current: Option<u64>,
}
#[derive(Deserialize)]
struct Memory {
    usage: Option<u64>,
    limit: Option<u64>,
    stats: Option<Cache>,
}
#[derive(Deserialize)]
struct Cache {
    total_inactive_file: Option<u64>,
    inactive_file: Option<u64>,
}
#[derive(Deserialize)]
struct Block {
    io_service_bytes_recursive: Option<Vec<Io>>,
}
#[derive(Deserialize)]
struct Io {
    op: String,
    value: u64,
}

impl Stats {
    fn apply(self, row: &mut Container) {
        row.cpu_usec = self
            .cpu_stats
            .and_then(|s| s.cpu_usage?.total_usage)
            .map(|ns| ns / 1000);
        row.pids = self.pids_stats.and_then(|s| s.current);
        if let Some(mem) = self.memory_stats {
            row.limit = mem.limit.filter(|v| *v > 0);
            let cache = mem
                .stats
                .and_then(|s| s.total_inactive_file.or(s.inactive_file));
            row.memory = mem
                .usage
                .map(|usage| usage - cache.filter(|&v| v < usage).unwrap_or(0));
        }
        if let Some(io) = self.blkio_stats.and_then(|s| s.io_service_bytes_recursive) {
            let total = |op: &str| {
                io.iter()
                    .filter(|v| v.op.eq_ignore_ascii_case(op))
                    .map(|v| v.value)
                    .reduce(u64::saturating_add)
            };
            row.read = total("Read");
            row.write = total("Write");
        }
    }
}

fn candidates(home: Option<PathBuf>) -> Vec<(&'static str, PathBuf)> {
    let mut paths = vec![];
    if let Some(home) = home.filter(|h| h.is_absolute()) {
        paths.extend([
            ("OrbStack", home.join(".orbstack/run/docker.sock")),
            ("Docker Desktop", home.join(".docker/run/docker.sock")),
            ("Colima", home.join(".colima/default/docker.sock")),
        ]);
    }
    paths.push(("Local Docker", PathBuf::from("/var/run/docker.sock")));
    paths
}

fn snapshots(paths: Vec<(&str, PathBuf)>, cancelled: &AtomicBool) -> Vec<Engine> {
    let mut seen = HashSet::new();
    let mut engines = vec![];
    for (name, socket) in paths {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        // /var/run/docker.sock is often a symlink to a user-owned socket.
        let Ok(metadata) = socket.metadata() else {
            continue;
        };
        if !metadata.file_type().is_socket() || !seen.insert((metadata.dev(), metadata.ino())) {
            continue;
        }
        if let Some(client) = EngineClient::new(&socket, cancelled) {
            engines.push(client.snapshot(name));
        }
    }
    engines
}

pub(super) fn collect(cancelled: &AtomicBool) -> Vec<Engine> {
    snapshots(
        candidates(std::env::var_os("HOME").map(PathBuf::from)),
        cancelled,
    )
}

#[cfg(test)]
mod tests;
