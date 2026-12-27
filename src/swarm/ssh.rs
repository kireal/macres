//! One system OpenSSH child per explicitly selected host. The destination
//! is a single validated argument after --. No local shell and no user input
//! in the command sent to the other Mac.
use super::{Failure, Reading, config::Host, protocol::Decoder};
use std::{
    io::{self, Read, Write},
    os::fd::AsRawFd,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

const SCRIPT: &str = include_str!("collect.zsh");
const READY_TIMEOUT: Duration = Duration::from_secs(45);
const SAMPLE_TIMEOUT: Duration = Duration::from_secs(11);
const MAX_LINE: usize = 1024;
const MAX_BANNER: usize = 8192;
const MAX_ERROR: usize = 4096;

fn command(host: &Host) -> Command {
    let mut cmd = Command::new("/usr/bin/ssh");
    cmd.args(["-T", "-a", "-x", "-S", "none"]);
    for option in [
        "BatchMode=yes",
        "StrictHostKeyChecking=yes",
        "UpdateHostKeys=no",
        "ConnectTimeout=5",
        "ConnectionAttempts=1",
        "ServerAliveInterval=5",
        "ServerAliveCountMax=2",
        "ClearAllForwardings=yes",
        "PermitLocalCommand=no",
        "ControlMaster=no",
        "ControlPersist=no",
        "RemoteCommand=none",
        "LogLevel=ERROR",
    ] {
        cmd.args(["-o", option]);
    }
    // The script is embedded at compile time. Keep it portable across the
    // common remote login shells by sending a single quoted argument.
    cmd.args(["--", host.address()]);
    cmd.arg(format!(
        "/bin/zsh -df -c '{}'",
        SCRIPT.replace('\'', "'\\''")
    ));
    cmd.env("LC_ALL", "C");
    cmd
}

fn nonblocking(fd: &impl AsRawFd) -> io::Result<()> {
    let fd = fd.as_raw_fd();
    // SAFETY: fcntl uses an open pipe descriptor we own. Preserve its
    // current flags and keep every operation on the worker non-blocking.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn read_pipe(pipe: &mut impl Read, buf: &mut [u8]) -> io::Result<usize> {
    match pipe.read(buf) {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
            ) =>
        {
            Ok(0)
        }
        result => result,
    }
}

fn classify(stderr: &[u8], code: Option<i32>) -> Failure {
    // SSH errors may contain usernames, addresses and identity paths.
    // Return only a fixed local message.
    let text = String::from_utf8_lossy(stderr).to_ascii_lowercase();
    if text.contains("identification has changed") || text.contains("offending ") {
        Failure::ChangedKey
    } else if text.contains("host key verification failed") || text.contains("host key is known") {
        Failure::CheckKey
    } else if text.contains("agent refused") || text.contains("signing failed") {
        Failure::Agent
    } else if text.contains("permission denied")
        || text.contains("authentication failed")
        || text.contains("too many authentication")
    {
        Failure::Login
    } else if text.contains("could not resolve hostname")
        || text.contains("name or service not known")
    {
        Failure::Resolve
    } else if text.contains("connection refused") {
        Failure::Refused
    } else if text.contains("bad configuration") || text.contains("bad owner or permissions") {
        Failure::Config
    } else if matches!(code, Some(71 | 126 | 127))
        || text.contains("command not found")
        || text.contains("no such file or directory")
    {
        Failure::Unsupported
    } else {
        Failure::Offline
    }
}

pub(super) struct Session {
    child: Child,
    line: Vec<u8>,
    banner: usize,
    errors: Vec<u8>,
    decoder: Decoder,
    received: Option<Instant>,
    interrupted: u8,
    started: Instant,
}

impl Session {
    pub fn connect(host: &Host) -> Result<Self, Failure> {
        Self::start(command(host)).map_err(|_| Failure::Client)
    }

    fn start(mut cmd: Command) -> io::Result<Self> {
        let child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let session = Self {
            child,
            line: vec![],
            banner: 0,
            errors: vec![],
            decoder: Decoder::default(),
            received: None,
            interrupted: 0,
            started: Instant::now(),
        };
        nonblocking(session.child.stdout.as_ref().unwrap())?;
        nonblocking(session.child.stderr.as_ref().unwrap())?;
        nonblocking(session.child.stdin.as_ref().unwrap())?;
        Ok(session)
    }

    fn read_errors(&mut self) -> Result<(), Failure> {
        let mut bytes = [0; MAX_ERROR];
        let n = read_pipe(self.child.stderr.as_mut().unwrap(), &mut bytes)
            .map_err(|_| Failure::Client)?;
        if self.received.is_some() {
            // Drain stderr during sampling, without retaining shell messages.
            return Ok(());
        }
        self.errors.extend_from_slice(&bytes[..n]);
        if self.errors.len() > MAX_ERROR {
            self.errors.drain(..self.errors.len() - MAX_ERROR);
        }
        Ok(())
    }

    pub fn last_frame(&self) -> Option<Instant> {
        self.received
    }

    fn handle_line(&mut self, now: Instant) -> Result<Option<Reading>, Failure> {
        let data = std::mem::take(&mut self.line);
        if self.received.is_none() && !data.starts_with(b"MR1 ") {
            self.banner += data.len() + 1;
            if self.banner > MAX_BANNER {
                return Err(Failure::Format);
            }
            return Ok(None);
        }
        let text = std::str::from_utf8(&data).map_err(|_| Failure::Format)?;
        let row = self.decoder.parse(text).map_err(|_| Failure::Format)?;
        // Once a sample arrives, startup diagnostics cannot describe the
        // cause of a later disconnect. Do not present a delayed frame as live.
        self.errors.clear();
        let delayed = self
            .received
            .is_some_and(|last| now.saturating_duration_since(last) >= Duration::from_secs(4));
        // A single empty acknowledgement lets the sender take another sample.
        self.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(b"\n")
            .map_err(|_| Failure::Offline)?;
        let prior = self.received.replace(now);
        let row = if delayed { None } else { row };
        // The remote sampler deliberately sheds readings on a slow link.
        // If it never catches up, report a useful action instead of waiting
        // forever in Sampling or cycling an agent approval prompt.
        if prior.is_some() && row.is_none() {
            self.interrupted += 1;
            if self.interrupted >= 3 {
                return Err(Failure::Slow);
            }
        } else {
            self.interrupted = 0;
        }
        Ok(row)
    }

    pub fn poll(&mut self, now: Instant) -> Result<Option<Reading>, Failure> {
        self.read_errors()?;
        if let Some(status) = self.child.try_wait().map_err(|_| Failure::Client)? {
            self.read_errors()?;
            if self.received.is_some() {
                return Err(Failure::Offline);
            }
            if status.success() {
                return Err(Failure::Unsupported);
            }
            return Err(classify(&self.errors, status.code()));
        }
        let mut buf = [0; 2048];
        let n = read_pipe(self.child.stdout.as_mut().unwrap(), &mut buf)
            .map_err(|_| Failure::Client)?;
        let mut row = None;
        for b in &buf[..n] {
            if *b == b'\n' {
                if row.is_some() {
                    return Err(Failure::Format);
                }
                row = self.handle_line(now)?;
            } else if self.line.len() < MAX_LINE {
                self.line.push(*b);
            } else {
                return Err(Failure::Format);
            }
        }
        match self.received {
            None if now.saturating_duration_since(self.started) >= READY_TIMEOUT => {
                Err(Failure::Timeout)
            }
            Some(last) if now.saturating_duration_since(last) >= SAMPLE_TIMEOUT => {
                Err(Failure::Offline)
            }
            _ => Ok(row),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.child.stdin.take();
        // Only ever act on this owned child. Reap it on all exits, including
        // a failed fcntl, host removal, sleep, a pause and normal app exit.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destinations_never_change_the_remote_command_or_add_flags() {
        let args = |name| {
            command(&Host::new(name, "").unwrap())
                .get_args()
                .map(|s| s.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        let a = args("alice@studio.local");
        let b = args("192.0.2.31");
        assert_eq!(a.len(), b.len());
        assert_eq!(&a[..a.len() - 2], &b[..b.len() - 2]);
        assert_eq!(a[a.len() - 3], "--");
        assert_eq!(a[a.len() - 2], "alice@studio.local");
        assert_eq!(a.last(), b.last());
        for required in [
            "-a",
            "-T",
            "-x",
            "StrictHostKeyChecking=yes",
            "BatchMode=yes",
            "ClearAllForwardings=yes",
            "UpdateHostKeys=no",
            "PermitLocalCommand=no",
        ] {
            assert!(a.iter().any(|arg| arg == required), "{required}");
        }
        assert!(a.last().unwrap().starts_with("/bin/zsh -df -c '"));
        assert!(!SCRIPT.contains('\''));
    }

    #[test]
    fn verification_identity_and_connectivity_failures_remain_distinct() {
        for (error, kind) in [
            (
                "WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!\nHost key verification failed.",
                Failure::ChangedKey,
            ),
            ("Host key verification failed.", Failure::CheckKey),
            (
                "signing failed: agent refused operation\nPermission denied (publickey)",
                Failure::Agent,
            ),
            ("Permission denied (publickey).", Failure::Login),
            (
                "connect to host desk port 22: Connection refused",
                Failure::Refused,
            ),
            ("Could not resolve hostname studio", Failure::Resolve),
            ("Operation timed out", Failure::Offline),
        ] {
            assert_eq!(classify(error.as_bytes(), Some(255)), kind);
        }
        assert_eq!(classify(b"", Some(71)), Failure::Unsupported);
    }

    #[test]
    fn real_pipes_accept_a_banner_fragmented_frames_and_empty_acknowledgements() {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(
            r#"printf 'hello\nMR1 0 100 60 10 20 0B 0B 0B 0B\n'
            read line && test -z "$line" || exit 1
            printf 'MR1 1 10'
            printf '2 90 10 20 4K 0B 0B 8K\n'
            read line && test -z "$line" || exit 1
            read line"#,
        );
        let mut session = Session::start(cmd).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(row) = session.poll(Instant::now()).unwrap() {
                assert_eq!(row.cpu, Some(10.));
                assert_eq!(row.disk, Some([0, 4096]));
                break;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            session.poll(Instant::now() + Duration::from_secs(15)),
            Err(Failure::Offline)
        );
    }

    #[test]
    fn startup_warnings_do_not_turn_a_later_disconnect_into_a_login_error() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args([
            "-c",
            r#"echo 'permission denied' >&2
            echo 'MR1 0 50 70 10 20 0B 0B 0B 0B'
            read ack || exit 1
            echo 'command not found' >&2
            exit 255"#,
        ]);
        let mut session = Session::start(cmd).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            if let Err(error) = session.poll(Instant::now()) {
                assert_eq!(error, Failure::Offline);
                assert!(session.last_frame().is_some());
                assert!(session.errors.is_empty());
                break;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn delayed_delivery_is_a_baseline_even_if_the_remote_interval_looks_normal() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "while read ack; do :; done"]);
        let mut session = Session::start(cmd).unwrap();
        let now = Instant::now();
        for (seq, time) in [(0, 0), (1, 6), (2, 8)] {
            session.line = format!("MR1 {seq} {} 75 10 20 4K 0B 8K 0B", 100 + seq * 2).into_bytes();
            let value = session
                .handle_line(now + Duration::from_secs(time))
                .unwrap();
            assert_eq!(value.is_some(), seq == 2);
        }
    }

    #[test]
    fn a_persistently_slow_link_reports_a_problem_without_waiting_forever() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "while read ack; do :; done"]);
        let mut session = Session::start(cmd).unwrap();
        let now = Instant::now();
        for n in 0..=3 {
            session.line =
                format!("MR1 {} {} 75 10 20 4K 0B 8K 0B", n * 2, 100 + n * 4).into_bytes();
            let outcome = session.handle_line(now + Duration::from_secs(n * 4));
            assert_eq!(outcome, if n < 3 { Ok(None) } else { Err(Failure::Slow) });
        }
    }

    #[test]
    fn oversized_input_and_unresponsive_children_are_bounded() {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "printf '%01200d' 1; read line"]);
        let mut s = Session::start(cmd).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        while s.poll(Instant::now()) != Err(Failure::Format) {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", "read line"]);
        let mut s = Session::start(cmd).unwrap();
        assert_eq!(
            s.poll(Instant::now() + Duration::from_secs(46)),
            Err(Failure::Timeout)
        );
    }

    #[test]
    #[ignore = "Read two real aggregate frames on this Mac without opening an SSH connection"]
    fn live_local_mac_collector() {
        let mut cmd = Command::new("/bin/zsh");
        cmd.args(["-df", "-c", SCRIPT]);
        let mut session = Session::start(cmd).unwrap();
        let end = Instant::now() + Duration::from_secs(12);
        loop {
            if let Some(row) = session.poll(Instant::now()).unwrap() {
                assert!(row.cpu.is_some_and(|cpu| (0.0..=100.0).contains(&cpu)));
                assert!(
                    row.memory
                        .is_some_and(|[used, total]| 0 < used && used <= total)
                );
                assert!(row.network.is_some() && row.disk.is_some());
                break;
            }
            assert!(Instant::now() < end, "No aggregate frame");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
