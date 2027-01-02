//! libproc for accessible tasks and a slower ps pass for protected tasks,
//! following macmon's split. No command arguments or environment are read.
use super::{application, host::ProcessSample};
use std::{
    collections::HashMap,
    ffi::{CStr, c_char},
    process::Command,
    time::{Duration, Instant},
};

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Raw {
    start: u64,
    cpu_ns: u64,
    memory: u64,
    read: u64,
    write: u64,
    pid: u32,
    parent: u32,
    threads: u32,
    task: bool,
    disk: bool,
    name: [c_char; 17],
}
const _: () = assert!(size_of::<Raw>() == 72);

unsafe extern "C" {
    fn mr_processes(buf: *mut Raw, capacity: usize) -> usize;
    fn mr_path(pid: i32, start: u64, path: *mut c_char, size: u32) -> bool;
    fn mr_end(pid: i32, start: u64, force: bool) -> i32;
}

/// Asks the process that began at `start` to quit, or kills it with `force`.
pub(crate) fn end_process(pid: u32, start: u64, force: bool) -> std::io::Result<()> {
    // SAFETY: takes plain values. mr_end rejects PIDs that kill treats as groups.
    match unsafe { mr_end(pid as i32, start, force) } {
        0 => Ok(()),
        code => Err(std::io::Error::from_raw_os_error(code)),
    }
}

pub(crate) fn process_path(pid: u32, start: u64) -> Option<String> {
    let mut buf = [0; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: mr_path checks the creation timestamp, writes a NUL-terminated path
    // within the supplied buffer and does not retain it.
    unsafe { mr_path(pid as i32, start, buf.as_mut_ptr(), buf.len() as u32) }.then(|| {
        unsafe { CStr::from_ptr(buf.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    })
}

#[derive(Clone)]
struct Last {
    raw: Raw,
    at: Instant,
    name: String,
    application: application::Label,
    cpu: Option<f32>,
}

#[derive(Default)]
pub struct Processes {
    last: HashMap<u32, Last>,
    ps_next: Option<Instant>,
    primed: bool,
}

fn ps_time(value: &str) -> Option<u64> {
    let (minutes, rest) = value.split_once(':')?;
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = rest.parse::<f64>().ok()?;
    if !(0.0..60.0).contains(&seconds) {
        return None;
    }
    minutes
        .checked_mul(60_000_000_000)?
        .checked_add((seconds * 1e9).round() as u64)
}

fn protected(rows: &[Raw]) -> HashMap<u32, (u64, u64)> {
    let ids: Vec<_> = rows
        .iter()
        .filter(|p| !p.task && p.pid > 0)
        .map(|p| p.pid.to_string())
        .collect();
    let mut readings = HashMap::new();
    for group in ids.chunks(4096) {
        let Ok(data) = Command::new("/bin/ps")
            .env("LC_ALL", "C")
            .args(["-p", &group.join(","), "-o", "pid=,rss=,time="])
            .output()
        else {
            continue;
        };
        for line in String::from_utf8_lossy(&data.stdout).lines() {
            let mut f = line.split_whitespace();
            if let (Some(pid), Some(kib), Some(ns)) = (
                f.next().and_then(|v| v.parse().ok()),
                f.next().and_then(|v| v.parse::<u64>().ok()),
                f.next().and_then(ps_time),
            ) {
                readings.insert(pid, (kib.saturating_mul(1024), ns));
            }
        }
    }
    readings
}

fn rates(
    row: Raw,
    prev: Option<&Last>,
    now: Instant,
    cores: u32,
) -> (Option<f32>, Option<[u64; 2]>) {
    let Some(old) = prev.filter(|old| {
        old.raw.start == row.start
            && old.raw.task == row.task
            && old.raw.pid == row.pid
            && old.raw.name == row.name
    }) else {
        return (None, None);
    };
    let sec = now.saturating_duration_since(old.at).as_secs_f64();
    if sec < 0.01 || cores == 0 {
        return (None, None);
    }
    let cpu = row
        .cpu_ns
        .checked_sub(old.raw.cpu_ns)
        .map(|ns| ((ns as f64 * 1e-7 / sec / cores as f64) as f32).min(100.));
    let disk = (|| {
        if !row.disk || !old.raw.disk {
            return None;
        }
        Some([
            (row.read.checked_sub(old.raw.read)? as f64 / sec) as u64,
            (row.write.checked_sub(old.raw.write)? as f64 / sec) as u64,
        ])
    })();
    (cpu, disk)
}

impl Processes {
    pub fn sample(&mut self, cores: u32) -> (Vec<ProcessSample>, bool) {
        let mut rows = vec![Raw::default(); (self.last.len() + 128).max(1024)];
        loop {
            // SAFETY: both sides use the same C layout; at most len entries are filled.
            let n = unsafe { mr_processes(rows.as_mut_ptr(), rows.len()) };
            if n < rows.len() {
                rows.truncate(n);
                break;
            }
            if rows.len() >= 131072 {
                return (Vec::new(), false);
            }
            rows.resize(rows.len() * 2, Raw::default());
        }
        let now = Instant::now();
        let due = self.ps_next.is_none_or(|at| now >= at);
        let system = if due {
            self.ps_next = Some(now + Duration::from_secs(if self.primed { 3 } else { 1 }));
            protected(&rows)
        } else {
            HashMap::new()
        };
        let mut next = HashMap::with_capacity(rows.len());
        let mut procs = Vec::with_capacity(rows.len());
        let mut tools = HashMap::new();
        for mut raw in rows {
            let pid = raw.pid;
            let prev = self.last.get(&pid).filter(|v| {
                v.raw.start == raw.start && v.raw.name == raw.name && v.raw.task == raw.task
            });
            let mut at = now;
            if !raw.task {
                if due {
                    let Some(&(memory, cpu)) = system.get(&pid) else {
                        continue;
                    };
                    raw.memory = memory;
                    raw.cpu_ns = cpu;
                } else if let Some(old) = prev {
                    raw.memory = old.raw.memory;
                    raw.cpu_ns = old.raw.cpu_ns;
                    at = old.at;
                } else {
                    continue;
                }
            }
            let (name, application) = if let Some(v) = prev {
                (v.name.clone(), v.application.clone())
            } else {
                let path = process_path(pid, raw.start);
                let name = path
                    .as_deref()
                    .and_then(|s| s.rsplit('/').next())
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        // SAFETY: the last byte is zeroed by mr_processes.
                        unsafe { CStr::from_ptr(raw.name.as_ptr()) }
                            .to_string_lossy()
                            .into_owned()
                    });
                let app = application::label(path.as_deref(), &name);
                (name, app)
            };
            let (cpu, disk) = if !raw.task && !due {
                (prev.and_then(|v| v.cpu), None)
            } else {
                rates(raw, prev, now, cores)
            };
            let [read_bps, write_bps] = disk.unwrap_or_default();
            if let Some(bundle) = &application.tool_of {
                tools.insert(pid, bundle.clone());
            }
            procs.push(ProcessSample {
                pid,
                parent_pid: raw.parent,
                name: name.clone(),
                application: application.owner.clone(),
                system_service: application.system_service,
                started: raw.start,
                cpu_pct: cpu.unwrap_or_default(),
                rates_valid: cpu.is_some(),
                cpu_seconds: Some(raw.cpu_ns / 1_000_000_000),
                memory: raw.memory,
                threads: raw.threads,
                read_bps,
                write_bps,
                disk_specific: disk.is_some(),
                network_bps: None,
            });
            next.insert(
                pid,
                Last {
                    raw,
                    at,
                    name,
                    application,
                    cpu,
                },
            );
        }
        application::assign_commands(&mut procs, &tools);
        let ready = self.primed && !procs.is_empty();
        self.primed = !procs.is_empty();
        self.last = next;
        (procs, ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ending_a_process_checks_its_start_time_and_can_force() {
        use std::{os::unix::process::ExitStatusExt, process::Stdio};
        for (script, force, signal) in [
            ("echo; exec sleep 30", false, libc::SIGTERM),
            (
                "trap '' TERM; echo; while :; do sleep 1; done",
                true,
                libc::SIGKILL,
            ),
        ] {
            let mut child = Command::new("/bin/sh")
                .args(["-c", script])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            // the line says that the script has set its trap
            std::io::Read::read_exact(child.stdout.as_mut().unwrap(), &mut [0]).unwrap();
            let (rows, _) = Processes::default().sample(1);
            let start = rows.iter().find(|p| p.pid == child.id()).unwrap().started;

            for (pid, start) in [
                (child.id(), start + 1),
                (child.id(), 0),
                (0, start),
                (1, start),
            ] {
                let err = end_process(pid, start, true).unwrap_err();
                assert_eq!(err.raw_os_error(), Some(libc::ESRCH));
            }
            assert!(child.try_wait().unwrap().is_none());

            if force {
                end_process(child.id(), start, false).unwrap();
                std::thread::sleep(Duration::from_millis(200));
                assert!(child.try_wait().unwrap().is_none());
            }
            end_process(child.id(), start, force).unwrap();
            assert_eq!(child.wait().unwrap().signal(), Some(signal));
        }
    }

    #[test]
    #[ignore = "Spawn and follow a real local shell, Python and sleep without SSH"]
    fn live_process_tree() {
        use crate::{
            process::{
                self,
                tree::{Forest, Task},
            },
            telemetry::Sample,
        };
        use std::{
            io::{BufRead, BufReader},
            process::Stdio,
        };

        let mut shell = Command::new("/bin/sh")
            .args([
                "-c",
                r#"/usr/bin/python3 -c '
import os, subprocess
child = subprocess.Popen(["/bin/sleep", "5"])
print(os.getpid(), child.pid, flush=True)
try:
    input()
finally:
    child.terminate()
    child.wait()
'
exit $?"#,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let line = BufReader::new(shell.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        let ids: Vec<u32> = line
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect();
        let mut sampler = Processes::default();
        let mut data = Sample::default();
        sampler.sample(1);
        std::thread::sleep(Duration::from_millis(300));
        let (rows, ready) = sampler.sample(1);
        data.host.processes = rows;
        let _ = std::io::Write::write_all(shell.stdin.as_mut().unwrap(), b"\n");
        assert!(shell.wait().unwrap().success() && ready);
        let rows = process::take_rows(&mut data);
        let tree = Forest::new(rows.iter().map(Task::from), false);
        let mut node = tree.nodes.iter().find(|n| n.task.pid == ids[1]).unwrap();
        for pid in [ids[0], shell.id(), std::process::id()] {
            node = &tree.nodes[node.parent.unwrap()];
            assert_eq!(node.task.pid, pid);
            assert!(node.task.start_ticks > 0);
        }
        assert!(node.totals.count >= 4);
    }
    #[test]
    fn ps_time_allows_hours_and_rejects_junk() {
        assert_eq!(ps_time("123:04.52"), Some(7_384_520_000_000));
        assert_eq!(ps_time("0:60.0"), None);
        assert_eq!(ps_time("0:NaN"), None);
    }

    #[test]
    fn normalizes_against_all_cores_and_skips_reused_processes() {
        let at = Instant::now();
        let raw = Raw {
            start: 1,
            task: true,
            disk: true,
            ..Default::default()
        };
        let last = Last {
            raw,
            at,
            name: String::new(),
            application: application::Label::default(),
            cpu: None,
        };
        let mut row = Raw {
            cpu_ns: 2_000_000_000,
            read: 500,
            write: 202,
            ..raw
        };
        let get = |r| rates(r, Some(&last), at + Duration::from_secs(2), 10);
        assert_eq!(get(row), (Some(10.), Some([250, 101])));
        row.disk = false;
        assert_eq!(get(row), (Some(10.), None));
        row.start = 2;
        assert_eq!(get(row), (None, None));
    }
}
