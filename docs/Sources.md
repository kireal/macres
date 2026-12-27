# Implementation and sources

## From WinRes to MacRes

MacRes adapts the [WinRes dashboard, process explorer, Byte and artwork](https://github.com/kireal/winres/tree/7b2aa2bfa52b2f098bb55a55135a4d7904712dd7) for Apple silicon. [Rust and egui](../src/ui) prepare the display. [wgpu](../src/main.rs) draws it with Metal. The [native bridge](../native/mac.m) provides AppKit menus, application icons, motion preferences and access to macOS counters.

The [art generators](../assets) create the skyline, pixel-art mascot and Byte’s poses at build time. [Byte’s desk](../src/ui/byte/scene.rs) adds motion and reacts to the pointer. The app bundles Jersey 10, Geist and JetBrains Mono. Their Open Font Licenses are included with the [fonts](../assets/fonts) and in the [third-party notices](../THIRD-PARTY.txt).

## Data collection

- The [sampler thread](../src/telemetry/mod.rs) keeps the latest process table and compact history for the UI. It measures the time between readings and starts a fresh interval after a pause or sleep. A second worker loads [process icons](../src/icons.rs) for visible rows.
- The [bundled macmon library](../vendor/macmon/README.md) supplies core tiers, residency, memory, IOReport, SMC, HID, fan and battery readings. Its power fallbacks draw on [mactop](https://github.com/metaspartan/mactop) and its display keys reference [Stats](https://github.com/exelban/stats). Missing optional interfaces leave basic counters available.
- [Graphics sampling](../src/telemetry/gpu.rs) joins GPU queue observations by registry entry and owner. [Process sampling](../src/telemetry/processes.rs) checks PID and creation time before calculating rates. [Application grouping](../src/telemetry/application.rs) uses the same path lookup and the current process tree. [Network attribution](../src/telemetry/nettop.rs) uses the built-in nettop tool.
- [Device sampling](../src/telemetry/io.rs) tracks physical disk counters and interfaces independently. It associates APFS capacity with the physical storage driver and avoids adding shared volumes twice.
- The [container worker](../src/containers.rs) allows one pending snapshot. Each [local engine](../src/containers/docker.rs) has a two-second budget. The [native transport](../native/docker.c) uses the system [libcurl Unix socket option](https://curl.se/libcurl/c/CURLOPT_UNIX_SOCKET_PATH.html), with proxies and redirects disabled. The reader requests v1.44 first and checks the local engine’s advertised API on a version rejection. One-shot stats require v1.41 or later. Each request has an 800 ms limit. The list is capped at 4 MiB and each stats response at 512 KiB. See [Docker’s API version matrix](https://docs.docker.com/reference/api/engine/#api-version-matrix).
- The [Swarm worker](../src/swarm/mod.rs) owns one [OpenSSH child](../src/swarm/ssh.rs) per active host. It uses nonblocking pipes and a bounded line parser. The host is a validated argument. [OpenSSH options](https://man.openbsd.org/ssh_config) require a trusted host key, use batch mode and disable forwarding. The [collector](../src/swarm/collect.zsh) receives an empty acknowledgement after each sample. The shell keeps draining the counters while waiting for the reply. At the next check after a 12-second timeout it stops collecting if the reply is still missing.
- The [Swarm decoder](../src/swarm/protocol.rs) checks sequence and interval before converting rounded byte counts to per-second rates. Each host keeps a separate [history](../src/ui/swarm.rs). A paused or closed pane has no active sessions. [Saved hosts](../src/swarm/config.rs) are limited to 12 destinations and a 16 KiB file written with owner-only permissions.

Read [How readings work](Measurements.md) for the meaning of the numbers, meter selection and limitations.

## How Byte finds events

The [journal](../src/insights.rs) keeps up to one hour of observations, bounded at 7,204 entries including boundary samples. Its reports combine values using elapsed time. Resumption baselines and gaps over 7.5 seconds contribute no activity.

- A sustained event lasts at least 20 seconds. Thresholds are 80% CPU, 85% GPU, 85% memory or 90% graphics memory.
- A transfer burst must reach three times the recent baseline and at least 0.5 MiB/s for network traffic or 8 MiB/s for disk traffic.
- A memory change needs 30 seconds of coverage and a difference of at least 512 MiB and 2.5% of total RAM. Memory growth alone cannot diagnose a leak.
- Byte counts how long each executable led a resource. For a sustained event, Byte considers just that interval. Watt-hours come from a single meter scope, so a system total and its components are never added together.

### App patterns

The [process tracker](../src/patterns.rs) follows up to 2,048 active process instances. It prioritizes existing identities when the list is larger and flags affected reporting windows. It integrates readings into 30-second bins, excludes expired and partly expired bins, and ranks findings about every ten seconds outside the UI lock. The [overview](../src/ui/byte/patterns.rs) favors a mix of apps and findings. Direct questions and individual process details use the complete qualifying set.

| Finding | Minimum evidence |
| --- | --- |
| Increasing RAM | Three minutes. The final third’s average rises by at least 96 MiB and either 10% or 256 MiB over the first third. |
| Increasing CPU | Three minutes. The mean rises by at least 3 percentage points and either 30% or 8 points. The final third averages at least 4%. |
| Sustained CPU | One minute averaging at least 5% of the Mac’s CPU capacity, with more than 3% for three quarters of the time. |
| CPU bursts | At least three rises to 12% after quiet periods of at least four seconds. Requires one minute of coverage and less than three quarters of the time above 3%. |
| Sustained GPU | One minute of readings covering at least 80% of the observed duration, averaging 25% or more, with at least 15% queue activity for three quarters of the measured time. |
| High RAM | At least 30 seconds of recent readings averaging 512 MiB or more and either 6% of physical memory or 2 GiB. |
| Disk writes | At least 15 seconds, 512 MiB written and 1 MiB/s on average. |
| Network | At least 15 seconds, 256 MiB transferred and 256 KiB/s on average, in both directions combined. |

For growth, the middle third must account for 20–80% of the rise and the recent average must retain at least 60%. Only measured intervals count. New process identities start fresh. Pauses break trends, while measured network and disk totals remain available for the selected period.

## Drawing charts

The rolling [history](../src/history.rs) can show an hour at a half-second cadence. It keeps boundary samples for transitions. The [chart renderer](../src/ui/chart.rs) preserves local highs and lows in time order within each display pixel. It joins measured endpoints across missed updates, while hover inspection uses only the measured samples on the visible time axis. Statistics use the original samples. Metal draws the resulting geometry. The process list lays out only visible rows.

## Testing and benchmarks

The regular tests exercise Swarm host editing, SSH failure handling, counter parsing, pause and reconnect state, process grouping, filters, power estimates, device identity, counter resets, sampling gaps, a simulated hour of activity, display scaling, chart geometry and keyboard navigation. CI runs the regular tests and verifies packaging without opening a window. Use a Mac with a working Metal display for the full [smoke test](../scripts/smoke.sh).

The optional tests run the Swarm collector locally without SSH, check available local Docker sockets, read the local counters, verify process group totals, exercise pause and sensor opt-out, check Mach host reference counts and measure CPU-side display work. Run them one at a time because the live benchmark measures CPU time for the entire test process.

```sh
cargo test --release --locked -- --ignored --test-threads=1 --nocapture
```

The [dashboard benchmark](../src/ui/tests.rs) uses synthetic readings for 620 processes and 32 logical cores with Byte open. Each configuration has 12 warm-up frames and 100 measured frames. The benchmark ran five times in release mode with chart transitions enabled on an M4 running macOS 15.8.3. The table shows the median of the five runs’ medians and the median of their 95th percentiles.

| Dashboard | Chart history | Median | 95th percentile |
| --- | --- | --- | --- |
| 1760 × 930 | 1 minute | 0.25 ms | 0.45 ms |
| 1760 × 930 | 15 minutes | 0.80 ms | 1.96 ms |
| 1760 × 930 | 30 minutes | 0.90 ms | 1.85 ms |
| 1760 × 930 | 1 hour | 1.22 ms | 2.62 ms |
| 3840 × 2160 | 1 minute | 0.28 ms | 0.85 ms |
| 3840 × 2160 | 15 minutes | 1.15 ms | 2.50 ms |
| 3840 × 2160 | 30 minutes | 1.64 ms | 3.35 ms |
| 3840 × 2160 | 1 hour | 2.13 ms | 3.94 ms |

These timings cover layout and tessellation. They exclude collection, native window handling, the graphics driver and presentation. They vary with the workload and cannot predict frame rate.

In the [app tracker benchmark](../src/patterns.rs), 512 simulated processes ran for one hour of sample time at two samples per second. Updating the tracker took 15.4 µs per tick on average. Its bins reserved 4.5 MiB. Preparing reports for all three windows together took 0.93 ms on average.

A separate headless check with live M4 counters, motion and Byte took 0.3787 CPU seconds in 20.02 seconds, or 0.189% of total ten-core capacity. It collected 20 samples and prepared 135 frames. The measurement covers the test process only. It excludes the external network helper, the native window and Metal presentation.
