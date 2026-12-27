//! Opt-in machine detail. A slow engine must never stall the host sampler.
//! One SSH child handles an open detail, one bounded response at a time.
use super::{config::Host, ssh};
use eframe::egui::Context;
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

pub(super) const SCRIPT: &str = concat!("/bin/sh -c '", include_str!("containers.sh"), "' macres");
const INTERVAL: Duration = Duration::from_secs(5);
const LIMIT: usize = 256;
const BAD: &str = "Container readings unavailable";
const OFFLINE: &str = "Container SSH stopped · toggle to retry";
const ENGINE: &str = "Docker unavailable or access denied";

#[derive(Clone, Debug)]
pub struct Row {
    pub name: String,
    pub cpu: Option<f32>,
    pub memory: Option<u64>,
}

fn memory(text: &str) -> Option<u64> {
    let token = text.split('/').next()?.trim();
    let n = token.find(|c: char| c != '.' && !c.is_ascii_digit())?;
    let unit = match &token[n..] {
        "B" => 1.,
        "KiB" => 1024.,
        "MiB" => 1024_f64.powi(2),
        "GiB" => 1024_f64.powi(3),
        "TiB" => 1024_f64.powi(4),
        "PiB" => 1024_f64.powi(5),
        _ => return None,
    };
    let bytes = token[..n].parse::<f64>().ok()? * unit;
    (bytes < u64::MAX as f64).then(|| bytes.round() as u64)
}

impl Row {
    fn parse(line: &str) -> Option<Self> {
        let (name, rest) = line.split_once('|')?;
        let (cpu, ram) = rest.split_once('|')?;
        if name.is_empty()
            || name.len() > 255
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
            || ram.contains('|')
        {
            return None;
        }
        let cpu = cpu
            .strip_suffix('%')
            .and_then(|n| n.parse::<f32>().ok())
            .filter(|v| (0.0..=1_000_000.).contains(v));
        Some(Self {
            name: name.into(),
            cpu,
            memory: memory(ram),
        })
    }
}

type Snapshot = Result<Vec<Row>, &'static str>;

/// A virtual file descriptor pair signals both requests and cancellation.
/// Dropping the UI side interrupts a blocked read or pending authentication.
pub struct Client {
    worker: thread::JoinHandle<()>,
    request: UnixStream,
    results: Receiver<Snapshot>,
    sent: Option<Instant>,
    waiting: bool,
}

impl Client {
    pub fn start(host: &Host, ctx: &Context) -> Option<Self> {
        Self::spawn(ssh::command_for(host, SCRIPT), ctx)
    }
    fn spawn(cmd: Command, ctx: &Context) -> Option<Self> {
        let (request, mut control) = UnixStream::pair().ok()?;
        request.set_nonblocking(true).ok()?;
        control
            .set_read_timeout(Some(Duration::from_secs(20)))
            .ok()?;
        let (sender, results) = mpsc::sync_channel(1);
        let wake = ctx.clone();
        let worker = thread::Builder::new()
            .name("MacRes container detail".into())
            .spawn(move || {
                let job = || -> Result<(), &'static str> {
                    if control.read_exact(&mut [0]).is_err() {
                        return Ok(());
                    }
                    let mut child = Reader::start(cmd)?;
                    child.ready(&control)?;
                    loop {
                        let rows = child.sample(&control)?;
                        if sender.try_send(Ok(rows)).is_err() {
                            break;
                        }
                        wake.request_repaint();
                        if control.read_exact(&mut [0]).is_err() {
                            break;
                        }
                    }
                    Ok(())
                };
                if let Err(why) = job()
                    && sender.try_send(Err(why)).is_ok()
                {
                    wake.request_repaint();
                }
            })
            .ok()?;
        Some(Self {
            worker,
            request,
            results,
            sent: None,
            waiting: false,
        })
    }

    // Tabbing away only drops the socket, so the UI never waits for SSH.
    // On process exit also reap the child before macOS tears down threads.
    pub fn stop(self) {
        drop(self.results);
        drop(self.request);
        let _ = self.worker.join();
    }

    pub fn poll(&mut self, ctx: &Context) -> Option<Snapshot> {
        let result = match self.results.try_recv() {
            Ok(Err(reason)) => return Some(Err(reason)),
            Ok(rows) => {
                self.waiting = false;
                Some(rows)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => return Some(Err(OFFLINE)),
        };
        if !self.waiting {
            let delay = self
                .sent
                .map(|t| INTERVAL.saturating_sub(t.elapsed()))
                .unwrap_or_default();
            if delay.is_zero() {
                if self.request.write_all(b"c").is_err() {
                    return Some(Err(OFFLINE));
                }
                self.sent = Some(Instant::now());
                self.waiting = true;
            } else {
                ctx.request_repaint_after(delay);
            }
        }
        result
    }
}

struct Reader(Child);
impl Reader {
    fn start(mut cmd: Command) -> Result<Self, &'static str> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map(Self)
            .map_err(|_| OFFLINE)
    }
    fn ready(&mut self, stop: &UnixStream) -> Result<(), &'static str> {
        self.packet(stop, true).map(|_| ())
    }

    fn sample(&mut self, stop: &UnixStream) -> Snapshot {
        self.0
            .stdin
            .as_mut()
            .ok_or(OFFLINE)?
            .write_all(b"c\n")
            .map_err(|_| OFFLINE)?;
        self.packet(stop, false)
    }

    fn packet(&mut self, stop: &UnixStream, intro: bool) -> Snapshot {
        let stdout = self.0.stdout.as_mut().ok_or(OFFLINE)?;
        let end = Instant::now() + Duration::from_secs(if intro { 45 } else { 10 });
        let mut remaining = if intro { 8192 } else { 128 * 1024 };
        let mut rows = Vec::new();
        let mut buf = [0; 4096];
        let mut line = Vec::with_capacity(128);
        while crate::socket::ready_until(stdout, stop, Some(end)) {
            let n = stdout.read(&mut buf).map_err(|_| OFFLINE)?;
            if n == 0 {
                return Err(OFFLINE);
            }
            if n > remaining {
                return Err(BAD);
            }
            remaining -= n;
            for (i, &ch) in buf[..n].iter().enumerate() {
                if ch != b'\n' {
                    if line.len() >= 512 {
                        return Err(BAD);
                    }
                    line.push(ch);
                    continue;
                }
                let text = std::str::from_utf8(&line).map_err(|_| BAD)?;
                match text {
                    "MC1 ready" if intro && i + 1 == n => return Ok(rows),
                    "MC1 end" if !intro && i + 1 == n => return Ok(rows),
                    "MC1 cli" => return Err("Docker CLI unavailable"),
                    "MC1 socket" => return Err("No local Docker socket"),
                    "MC1 failed" => return Err(ENGINE),
                    _ if text.starts_with("MC1 ") => return Err(BAD),
                    _ if intro => (),
                    _ if rows.len() >= LIMIT => return Err("Over 256 running containers"),
                    _ => rows.push(Row::parse(text).ok_or(BAD)?),
                }
                line.clear();
            }
        }
        Err(OFFLINE)
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        self.0.stdin.take();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn container_samples_keep_only_bounded_name_cpu_and_working_memory() {
        let sample = Row::parse("db-1.test|109.50%|1.25GiB / 8GiB").unwrap();
        assert_eq!(sample.memory, Some(1280 << 20));
        assert_eq!(sample.cpu, Some(109.5));
        assert_eq!(Row::parse("web|0.00%|0B / 1GiB").unwrap().memory, Some(0));
        assert!(Row::parse("job|NaN%|--").unwrap().cpu.is_none());
        assert!(Row::parse("job|--|--").unwrap().memory.is_none());
        assert!(Row::parse("bad/name|1%|2KiB").is_none());
        assert!(Row::parse("db|1%|2KiB|extra").is_none());
        assert!(!include_str!("containers.sh").contains('\''));
        assert!(
            Command::new("/bin/sh")
                .args(["-n", "-c", include_str!("containers.sh")])
                .status()
                .unwrap()
                .success()
        );
    }

    #[test]
    fn one_channel_empty_live_denied_and_stop_are_distinct() {
        let cmd = "echo welcome; echo 'MC1 ready'; read req; echo 'MC1 end'; read req; echo 'db|11.25%|12MiB / 2GiB'; echo 'MC1 end'; read req; echo 'MC1 failed'";
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", cmd]);
        let mut reader = Reader::start(shell).unwrap();
        let (client, stop) = UnixStream::pair().unwrap();
        reader.ready(&stop).unwrap();
        assert!(reader.sample(&stop).unwrap().is_empty());
        let rows = reader.sample(&stop).unwrap();
        assert_eq!(rows[0].name, "db");
        assert_eq!(rows[0].memory, Some(12 << 20));
        assert_eq!(reader.sample(&stop).unwrap_err(), ENGINE);
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "read req; read req"]);
        let mut stalled = Reader::start(cmd).unwrap();
        drop(client);
        assert_eq!(stalled.sample(&stop).unwrap_err(), OFFLINE);
    }

    #[test]
    fn stopped_socket_does_not_mask_a_second_running_engine() {
        use std::{
            fs,
            os::unix::{
                fs::{DirBuilderExt, PermissionsExt},
                net::UnixListener,
            },
        };
        let dir = std::path::PathBuf::from(format!(
            "/tmp/macres-engines-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let dead = dir.join(".orbstack/run");
        let live = dir.join(".docker/run");
        for d in [&dead, &live] {
            fs::create_dir_all(d).unwrap();
        }
        drop(UnixListener::bind(dead.join("docker.sock")).unwrap());
        let _listening = UnixListener::bind(live.join("docker.sock")).unwrap();
        let stub = dir.join("engine");
        fs::write(
            &stub,
            r#"#!/bin/sh
[ "$1" = --config ] && [ "$2" = /var/empty ] && [ "$3" = --host ] || exit 1
case "$4" in */.docker/run/docker.sock) ;; *) exit 1;; esac
case "$5" in
    version) echo ready ;;
    stats) echo "demo|21.5%|4MiB / 2GiB" ;;
    *) exit 1 ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
        let original = include_str!("containers.sh");
        let script = original[original.find("engine() {").unwrap()..]
            .replace("/var/run/docker.sock", "$HOME/no-global.sock");
        let mut cmd = Command::new("/bin/sh");
        cmd.env_clear()
            .env("HOME", &dir)
            .env("docker", stub)
            .env("PATH", "/bin:/usr/bin")
            .args(["-c", &script]);
        let mut reader = Reader::start(cmd).unwrap();
        let (_other, stop) = UnixStream::pair().unwrap();
        reader.ready(&stop).unwrap();
        for _ in 0..2 {
            let rows = reader.sample(&stop).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].name, "demo");
            assert_eq!(rows[0].memory, Some(4 << 20));
        }
        drop(reader);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quitting_reaps_an_active_reader_before_exit() {
        let mut shell = Command::new("/bin/sh");
        shell.args([
            "-c",
            "echo 'MC1 ready'; read request; echo 'MC1 end'; read request; read more",
        ]);
        let ctx = Context::default();
        let mut client = Client::spawn(shell, &ctx).unwrap();
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(result) = client.poll(&ctx) {
                assert!(result.unwrap().is_empty());
                break;
            }
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(2));
        }
        client.sent = None;
        assert!(client.poll(&ctx).is_none());
        let started = Instant::now();
        client.stop();
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
