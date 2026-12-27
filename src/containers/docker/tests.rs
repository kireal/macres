use super::*;
use crate::containers::Baseline;
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Write},
    os::unix::{fs::DirBuilderExt, net::UnixListener},
    sync::atomic::AtomicU32,
    thread,
};

struct Sandbox(PathBuf);

impl Sandbox {
    fn create() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        // Keep the Unix path short even under a long macOS TMPDIR.
        let path = PathBuf::from(format!("/tmp/macres-docker-{}-{id}", std::process::id()));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        Self(path)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(responses: Vec<(String, u16, String)>, check: impl FnOnce(&Path)) {
    let dir = Sandbox::create();
    let path = dir.0.join("docker.sock");
    let socket = UnixListener::bind(&path).unwrap();
    socket.set_nonblocking(true).unwrap();
    let server = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(6);
        for (target, code, body) in responses {
            let mut connection = loop {
                if let Ok((stream, _)) = socket.accept() {
                    break stream;
                }
                assert!(Instant::now() < until, "Missing GET {target}");
                thread::sleep(Duration::from_millis(1));
            };
            // On macOS accepted sockets inherit O_NONBLOCK from the listener.
            // The client may still be composing its request at accept time.
            connection.set_nonblocking(false).unwrap();
            connection
                .set_write_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut input = BufReader::new(&connection);
            let mut first = String::new();
            input.read_line(&mut first).unwrap();
            assert_eq!(first.trim(), format!("GET /{target} HTTP/1.1"));
            loop {
                let mut line = String::new();
                assert_ne!(input.read_line(&mut line).unwrap(), 0);
                if line.trim().is_empty() {
                    break;
                }
            }
            write!(connection,"HTTP/1.1 {code} Fixture\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",body.len()).unwrap();
        }
    });
    check(&path);
    server.join().unwrap();
}

#[test]
fn one_shot_stats_over_a_local_socket_support_multi_cpu_and_engine_aliases() {
    let id = "ab".repeat(32);
    let list = json!([
        {"Id": id,"Names":["/renderer"],"Image":"sample/test:1","Command":"ignored","Status":"Up 10 minutes","Labels":{"example":"ignored"}},
        {"Id":"invalid","Names":["not an ID"]}]).to_string();
    let replies = (0..=1u64).flat_map(|n| [
        ("v1.44/containers/json".into(), 200,list.clone()),
        (format!("v1.44/containers/{id}/stats?stream=false&one-shot=true"),200,json!({
            "cpu_stats":{"cpu_usage":{"total_usage":2_000_000_000+n*3_000_000_000}},
            "memory_stats":{"usage":2000,"limit":4096,"stats":{"inactive_file":128}},
            "pids_stats":{"current":44},
            "blkio_stats":{"io_service_bytes_recursive":[{"op":"Read","value":300+n*8},{"op":"Read","value":5+n*2},{"op":"Write","value":4+n*32},{"op":"Total","value":9999}]},
        }).to_string()),
    ]).collect();
    fixture(replies, |socket| {
        let alias = socket.with_extension("alias");
        std::os::unix::fs::symlink(socket, &alias).unwrap();
        let mut baseline = Baseline::default();
        let start = Instant::now();
        for i in 0..=1 {
            let mut engines = snapshots(
                vec![("OrbStack", socket.into()), ("Local Docker", alias.clone())],
                &AtomicBool::new(false),
            );
            assert_eq!(engines.len(), 1);
            let source = &mut engines[0];
            assert_eq!(source.name, "OrbStack");
            assert_eq!(source.rows.len(), 1);
            let row = &mut source.rows[0];
            assert!(row.sampled_at.is_some());
            assert!(!format!("{row:?}").contains("ignored"));
            assert_eq!((&*row.id, &*row.name), (&*id, "renderer"));
            assert_eq!(
                (row.memory, row.limit, row.pids),
                (Some(1872), Some(4096), Some(44))
            );
            // Make the per-row interval exact, independent of client and server timing.
            row.sampled_at = Some(start + Duration::from_secs(i * 2));
            baseline.update(start + Duration::from_secs(i * 3), &mut engines, false);
            let row = &engines[0].rows[0];
            if i == 0 {
                assert_eq!((row.cpu_pct, row.read, row.write), (None, None, None));
            } else {
                assert_eq!(
                    (row.cpu_pct, row.read, row.write),
                    (Some(150.), Some(5), Some(16))
                );
            }
        }
    });
}

#[test]
fn old_engines_and_disappearing_containers_keep_their_metadata() {
    let id = "be".repeat(32);
    fixture(
        vec![
            ("v1.44/containers/json".into(), 400, "{}".into()),
            (
                "version".into(),
                200,
                json!({"ApiVersion":"1.41"}).to_string(),
            ),
            (
                "v1.41/containers/json".into(),
                200,
                json!([{"Id":id,"State":"running","Names":null}]).to_string(),
            ),
            (
                format!("v1.41/containers/{id}/stats?stream=false&one-shot=true"),
                404,
                "{}".into(),
            ),
        ],
        |socket| {
            let e = EngineClient::new(socket, &AtomicBool::new(false))
                .unwrap()
                .snapshot("Colima");
            assert!(e.status.is_none());
            assert_eq!(e.rows[0].name, id[..12]);
            assert_eq!(e.rows[0].status, "running");
            assert!(e.rows[0].memory.is_none() && e.rows[0].cpu_usec.is_none());
        },
    );
}

#[test]
fn missing_and_zero_counters_stay_distinct_and_cache_is_counted_once() {
    for (body, memory, read, write) in [
        (json!({}), None, None, None),
        (
            json!({"memory_stats":{"usage":123,"stats":{"total_inactive_file":7,"inactive_file":2}},
            "blkio_stats":{"io_service_bytes_recursive":[{"op":"write","value":0}]}}),
            Some(116),
            None,
            Some(0),
        ),
        (
            json!({"memory_stats":{"usage":1,"stats":{"inactive_file":255}}}),
            Some(1),
            None,
            None,
        ),
    ] {
        let mut row = Container::default();
        serde_json::from_value::<Stats>(body)
            .unwrap()
            .apply(&mut row);
        assert_eq!((row.memory, row.read, row.write), (memory, read, write));
    }
}

#[test]
fn cancelled_checks_skip_requests_and_unavailable_engines_never_look_idle() {
    fixture(
        vec![("v1.44/containers/json".into(), 200, "bad json".into())],
        |socket| {
            let sources = vec![("Test", socket.to_owned())];
            assert!(snapshots(sources.clone(), &AtomicBool::new(true)).is_empty());
            let engines = snapshots(sources, &AtomicBool::new(false));
            assert!(engines[0].status.is_some());
        },
    );
    fixture(
        vec![("v1.44/containers/json".into(), 200, "[]".into())],
        |socket| {
            let e = EngineClient::new(socket, &AtomicBool::new(false))
                .unwrap()
                .snapshot("Test");
            assert!(e.rows.is_empty() && e.status.is_none());
        },
    );
}

#[test]
fn excessive_or_redirected_local_responses_are_rejected() {
    for code in [200, 302] {
        fixture(
            vec![("v1.44/containers/json".into(), code, "x".repeat(128))],
            |socket| {
                let cancelled = AtomicBool::new(false);
                let client = EngineClient::new(socket, &cancelled).unwrap();
                assert!(
                    client
                        .get("v1.44/containers/json", if code == 200 { 127 } else { 256 })
                        .is_err()
                );
            },
        );
    }
}

#[test]
fn advertised_api_must_be_a_compatible_number() {
    for (api, expected) in [
        ("1.40", None),
        ("1.41", Some("v1.41")),
        ("1.57", Some("v1.57")),
        ("1.58/path", None),
        ("2.0", None),
    ] {
        assert_eq!(
            engine_version(&serde_json::to_vec(&json!({"ApiVersion":api})).unwrap()).as_deref(),
            expected
        );
    }
}
