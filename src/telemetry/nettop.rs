//! Adapted from vladkens/macmon src/app/nettop.rs (MIT).
//! Per-process network rates from `nettop`, which reads the sockets of every process without root.
//!
//! One child runs while sampling is enabled and prints, every second, the bytes each
//! process received and sent since its previous sample. It writes to a pseudo-terminal: on a pipe
//! its output comes in blocks many seconds apart, and with its input closed it spins at over a
//! core. The terminal is its controlling one, so however MacRes ends, the kernel closes it and
//! hangs nettop up.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::ptr::null_mut;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::host::ProcessSample;

/// Per process (`-P`), as CSV for ever (`-L 0`), a sample a second in delta mode, numbers in bytes,
/// of the interfaces but loopback, as the disk and network rates of the metrics box leave it out.
const ARGS: [&str; 11] = [
    "-P",
    "-L",
    "0",
    "-s",
    "1",
    "-d",
    "-x",
    "-t",
    "external",
    "-J",
    "bytes_in,bytes_out",
];

/// Time without output that ends a sample: nettop prints all its lines at once.
const QUIET: Duration = Duration::from_millis(100);

/// Least time a sample counts for: lines read late come close together, but nettop takes its
/// samples a second apart.
const MIN_SAMPLE: Duration = Duration::from_millis(500);

/// Bytes in and out per second by pid.
type Rates = HashMap<i32, u64>;

/// The pid and the bytes in and out of a line `name.pid,bytes_in,bytes_out,`; the name may hold
/// dots and commas. None for the header (`,bytes_in,bytes_out,`) and anything else.
fn parse_line(line: &str) -> Option<(i32, u64)> {
    let mut fields = line.strip_suffix(',')?.rsplitn(3, ',');
    let mut bytes = || fields.next()?.parse::<u64>().ok();
    let (bytes_out, bytes_in) = (bytes()?, bytes()?);
    let (_, pid) = fields.next()?.rsplit_once('.')?;
    Some((pid.parse().ok()?, bytes_in.saturating_add(bytes_out)))
}

/// Samples read from nettop's lines. Each starts with a header line; the first holds the bytes
/// since each process started, not since a previous sample, and gives no rates.
#[derive(Debug, Default)]
struct Samples {
    /// When the header of the sample being read came.
    start: Option<Instant>,
    /// Time since the previous sample started, None for the first one.
    elapsed: Option<Duration>,
    /// Bytes by pid of the sample being read, None once it is taken.
    bytes: Option<HashMap<i32, u64>>,
}

impl Samples {
    /// Takes a line read at `at`. A header starts a new sample and returns the rates of the one
    /// before it, unless they were taken.
    fn line(&mut self, line: &str, at: Instant) -> Option<Rates> {
        if line != ",bytes_in,bytes_out," {
            if let (Some(bytes), Some((pid, n))) = (&mut self.bytes, parse_line(line)) {
                let total = bytes.entry(pid).or_default();
                *total = total.saturating_add(n);
            }

            return None;
        }

        let rates = self.take();
        self.elapsed = self.start.map(|start| at.saturating_duration_since(start));
        (self.start, self.bytes) = (Some(at), Some(HashMap::new()));
        rates
    }

    /// Rates of the sample being read, now that it is complete; None for the first sample and for
    /// one taken already.
    fn take(&mut self) -> Option<Rates> {
        let bytes = self.bytes.take()?;
        let secs = self.elapsed?.max(MIN_SAMPLE).as_secs_f64();
        let rates = bytes
            .into_iter()
            .map(|(pid, n)| (pid, (n as f64 / secs) as u64));
        Some(rates.collect())
    }
}

/// Whether `fd` has something to read (or is closed) within `timeout`.
fn readable(fd: i32, timeout: Duration) -> bool {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    unsafe { libc::poll(&mut poll, 1, timeout.as_millis() as i32) > 0 }
}

/// Reads nettop's output from `terminal` into `rates` until it ends, then clears them: no
/// readings rather than old ones.
fn read(terminal: File, rates: &Mutex<Option<(Instant, Rates)>>) {
    let fd = terminal.as_raw_fd();
    let (mut reader, mut samples, mut line) =
        (BufReader::new(terminal), Samples::default(), vec![]);
    let publish = |new: Option<Rates>| {
        if let (Some(new), Ok(mut rates)) = (new, rates.lock()) {
            *rates = Some((Instant::now(), new));
        }
    };

    loop {
        // Only time out a pending sample. Between samples read_until blocks
        // on the PTY until nettop prints again or the terminal closes.
        if samples.bytes.is_some() && reader.buffer().is_empty() && !readable(fd, QUIET) {
            publish(samples.take());
            continue;
        }

        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                publish(samples.line(String::from_utf8_lossy(&line).trim_end(), Instant::now()))
            }
        }
    }

    if let Ok(mut rates) = rates.lock() {
        *rates = None;
    }
}

/// A pseudo-terminal: the end MacRes reads and the one nettop writes to, both closed on exec, so
/// no other child keeps them open.
fn open_terminal() -> Option<(File, OwnedFd)> {
    let (mut ours, mut theirs) = (0, 0);
    if unsafe { libc::openpty(&mut ours, &mut theirs, null_mut(), null_mut(), null_mut()) } != 0 {
        return None;
    }

    let (ours, theirs) = unsafe { (File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)) };
    for fd in [ours.as_raw_fd(), theirs.as_raw_fd()] {
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }

    Some((ours, theirs))
}

/// Starts nettop on `terminal`, as the leader of a session that the terminal controls.
fn spawn(terminal: OwnedFd) -> Option<Child> {
    let mut cmd = Command::new("/usr/bin/nettop");
    cmd.args(ARGS)
        .stdin(terminal.try_clone().ok()?)
        .stdout(terminal)
        .stderr(Stdio::null());
    // a session of its own, with the terminal as its controlling one: closing it hangs nettop up
    let session = || unsafe {
        // `nohup` ignores hangups, and a child would inherit that
        libc::signal(libc::SIGHUP, libc::SIG_DFL);
        if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY.into(), 0) == -1 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    };
    // dropping `cmd` closes our copies of nettop's end, so the reader sees it end
    unsafe { cmd.pre_exec(session) }.spawn().ok()
}

/// A running nettop and the rates of its latest sample; dropping it stops nettop.
pub struct NetTop {
    child: Child,
    rates: Arc<Mutex<Option<(Instant, Rates)>>>,
}

impl NetTop {
    /// Starts nettop, with a thread reading it; None when it can't start.
    pub fn start() -> Option<Self> {
        let (ours, theirs) = open_terminal()?;
        let child = spawn(theirs)?;
        let rates = Arc::new(Mutex::new(None));
        let shared = rates.clone();
        let net = Self { child, rates };
        thread::Builder::new()
            .name("MacRes nettop".into())
            .spawn(move || read(ours, &shared))
            .ok()?;
        Some(net)
    }

    pub fn exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// Sets the network rates of `procs` from the latest sample, zero for a process without
    /// sockets; none until the first sample and once nettop ended.
    pub fn fill(&self, procs: &mut [ProcessSample]) {
        let Ok(guard) = self.rates.lock() else { return };
        let Some((at, rates)) = guard.as_ref() else {
            return;
        };
        if at.elapsed() > Duration::from_secs(3) {
            return;
        }
        for proc in procs {
            // nettop has only the PID. Wait for two matching process
            // snapshots before attributing a rate to a new or recycled PID.
            if !proc.rates_valid {
                continue;
            }
            proc.network_bps = Some(rates.get(&(proc.pid as i32)).copied().unwrap_or(0));
        }
    }
}

impl Drop for NetTop {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As when `nohup` starts MacRes and it is then killed without dropping `NetTop`.
    #[test]
    fn nettop_ends_with_its_terminal_even_if_macres_ignores_hangups() {
        let (ours, theirs) = open_terminal().unwrap();
        let previous = unsafe { libc::signal(libc::SIGHUP, libc::SIG_IGN) };
        let child = spawn(theirs);
        unsafe { libc::signal(libc::SIGHUP, previous) };
        let mut child = child.unwrap();
        drop(ours);

        let start = Instant::now();
        let mut ended = false;
        while !ended && start.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(20));
            ended = child.try_wait().unwrap().is_some();
        }
        let _ = child.kill();
        let _ = child.wait();
        assert!(ended, "nettop outlived its terminal");
    }

    #[test]
    fn lines_give_the_pid_and_the_bytes() {
        assert_eq!(
            parse_line("mDNSResponder.474,236302212,161039492,"),
            Some((474, 397341704))
        );
        // names with dots, spaces, parentheses and commas, cut by nettop
        assert_eq!(
            parse_line("python3.15.73509,3890,3824,"),
            Some((73509, 7714))
        );
        assert_eq!(
            parse_line("Helium Helper (.67863,337,2339,"),
            Some((67863, 2676))
        );
        assert_eq!(parse_line("a,b.7,1,2,"), Some((7, 3)));

        let bad = [
            ",bytes_in,bytes_out,", // the header
            "",
            "launchd.1,0,0",    // no trailing comma
            "launchd,0,0,",     // no pid
            "launchd.x,0,0,",   // pid
            "launchd.1,-1,0,",  // bytes
            "launchd.1,0,",     // a column missing
            "launchd.1,0,1.5,", // not bytes
        ];
        for line in bad {
            assert_eq!(parse_line(line), None, "{line:?}");
        }
    }

    #[test]
    fn samples_give_rates_from_the_second_one() {
        const HEADER: &str = ",bytes_in,bytes_out,";
        let start = Instant::now();
        let mut samples = Samples::default();
        // the rates the lines give, all read `ms` after the start
        let mut feed = |lines: &[&str], ms| {
            let at = start + Duration::from_millis(ms);
            lines
                .iter()
                .filter_map(|line| samples.line(line, at))
                .last()
        };

        // the first sample has the totals so far: no rates at the next header
        assert_eq!(feed(&[HEADER, "big.1,900000,900000,"], 0), None);
        assert_eq!(
            feed(&[HEADER, "a.10,100,50,", "b.20,0,0,", "garbage"], 1000),
            None
        );
        // the bytes of a sample over the time since the previous one; a pid twice adds up
        let lines = [HEADER, "a.10,1000,0,", "a.10,1000,0,"];
        assert_eq!(
            feed(&lines, 3000),
            Some(HashMap::from([(10, 150), (20, 0)]))
        );
        assert_eq!(
            feed(&[HEADER], 4000),
            Some(HashMap::from([(10, 1000)])),
            "2000 bytes in 2 s"
        );
        // lines read late come close together: a sample counts for at least `MIN_SAMPLE`
        assert_eq!(
            feed(&["a.10,100,0,", HEADER, "a.10,100,0,"], 4010),
            Some(HashMap::from([(10, 100)]))
        );

        // the quiet after its lines ends a sample too, once
        let mut samples = Samples::default();
        for header in [start, start + Duration::from_secs(1)] {
            assert_eq!(samples.take(), None);
            samples.line(HEADER, header);
            samples.line("a.10,100,0,", header);
        }

        assert_eq!(samples.take(), Some(HashMap::from([(10, 100)])));
        assert_eq!(samples.take(), None);
        samples.line(HEADER, start + Duration::from_millis(1010));
        samples.line("a.10,100,0,", start + Duration::from_millis(1010));
        assert_eq!(
            samples.take(),
            Some(HashMap::from([(10, 200)])),
            "100 bytes in 0.5 s"
        );
    }

    #[test]
    fn nettop_reads_every_process_and_stops_with_its_owner() {
        let net = NetTop::start().expect("nettop starts");
        let pid = net.child.id() as i32;
        let mut procs = vec![
            ProcessSample {
                pid: std::process::id(),
                rates_valid: true,
                ..Default::default()
            },
            ProcessSample {
                pid: std::process::id(),
                ..Default::default()
            },
        ];
        let started = Instant::now();
        while procs[0].network_bps.is_none() {
            // the first sample is skipped, the second comes a second later, later under a loaded run
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "no sample from nettop"
            );
            thread::sleep(Duration::from_millis(50));
            net.fill(&mut procs);
        }

        assert!(procs[0].network_bps.is_some());
        assert!(procs[1].network_bps.is_none());

        // dropped: killed and reaped, not left a zombie
        drop(net);
        assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
    }
}
