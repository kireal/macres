# Implementation and sources

## From WinRes to MacRes

MacRes adapts the [WinRes dashboard, process explorer, Byte and artwork](https://github.com/kireal/winres/tree/7b2aa2bfa52b2f098bb55a55135a4d7904712dd7) for Apple silicon. [Rust and egui](../src/ui) prepare the display. A [CPU rasterizer](../src/render/raster.rs) draws it into IOSurfaces that CoreAnimation presents, because the Metal driver keeps large buffers for every GPU core. The [native bridge](../native/mac.m) provides AppKit menus, application icons, motion preferences and access to macOS counters.

The [Pulse app icon](../assets/AppIcon.png) takes its white trace and status dot from the [macOS theme’s blue header mark](../src/ui/appearance.rs). The build uses this artwork for the [Dock icon](../scripts/iconset.sh), window and viewer. Each theme keeps its own header and companion.

The [bundled packs](../themes/) supply palettes, header scenes and five expressions per guide. MacRes loads the same [pack format](../src/ui/theme/pack.rs) for local themes. The [optional renderer](../examples/render-theme-art.rs) reproduces the original preset PNGs from [their drawing sources](../assets). The [Aurora example](theme-packs/aurora/) uses original AI-generated artwork. [The companion scene](../src/ui/byte/scene.rs) adds motion and reacts to the pointer. [Themes](Themes.md#extend-the-collection) share the same observations and calculations. The app bundles Jersey 10, Geist and JetBrains Mono. Their Open Font Licenses are included with the [fonts](../assets/fonts) and in the [third-party notices](../THIRD-PARTY.txt).

## Software updates

The [update policy](../src/ui/updates.rs) follows [Tidalock’s quiet restart design](https://github.com/amebalabs/tidalock/blob/99caa3a9eba722b4883114c8659c74ffed33ee3e/Sources/Updates.swift). Release builds run [Sparkle](https://github.com/sparkle-project/Sparkle) in a [bundled accessory app](../native/UpdateHelper.m). This keeps the monitor’s hardened runtime and system-only linkage intact with ad hoc code signing. A [pair of pipes](../native/updates.h) carries actions and state between the two processes. Sparkle schedules checks, validates the feed and archive, and stages the replacement. The monitor decides when a restart is safe.

Sparkle watches the helper for termination. On restart, the helper requests a normal quit from its parent and stays alive until the last instance of the same MacRes bundle exits. This also handles an ordinary quit while another instance is working. [SURelaunchHostBundle](https://sparkle-project.org/documentation/customization/) tells Sparkle to reopen MacRes after a restart.

The [release workflow](../.github/workflows/macos.yml) signs the portable ZIP and a [single-item feed](../scripts/appcast.py) for the newest stable release. The app pins the [public key and feed URL](../native/Updates.plist). See [Software updates](Guide.md#software-updates) for controls and privacy.

## Data collection

- The [sampler thread](../src/telemetry/mod.rs) keeps the latest process table and compact history for the UI. It measures the time between readings and starts a fresh interval after a pause or sleep. A second worker loads [process icons](../src/icons.rs) for visible rows.
- The [bundled macmon library](../vendor/macmon/README.md) supplies core tiers, residency, memory, IOReport, SMC, HID, fan and battery readings. Its power fallbacks draw on [mactop](https://github.com/metaspartan/mactop) and its display keys reference [Stats](https://github.com/exelban/stats). Missing optional interfaces leave basic counters available.
- [Graphics sampling](../src/telemetry/gpu.rs) joins GPU queue observations by registry entry and owner. [Process sampling](../src/telemetry/processes.rs) checks PID and creation time before calculating rates. [Application grouping](../src/telemetry/application.rs) uses the same path lookup and the current process tree. [Network attribution](../src/telemetry/nettop.rs) uses the built-in nettop tool.
- [Device sampling](../src/telemetry/io.rs) tracks physical disk counters and interfaces independently. It associates APFS capacity with the physical storage driver and avoids adding shared volumes twice.
- The [container worker](../src/containers.rs) allows one pending snapshot. Each [local engine](../src/containers/docker.rs) has a two-second budget. The [native transport](../native/docker.c) uses the system [libcurl Unix socket option](https://curl.se/libcurl/c/CURLOPT_UNIX_SOCKET_PATH.html), with proxies and redirects disabled. The reader requests v1.44 first and checks the local engine’s advertised API on a version rejection. One-shot stats require v1.41 or later. Each request has an 800 ms limit. The list is capped at 4 MiB and each stats response at 512 KiB. See [Docker’s API version matrix](https://docs.docker.com/reference/api/engine/#api-version-matrix).
- The [Swarm worker](../src/swarm/mod.rs) owns one [OpenSSH child](../src/swarm/ssh.rs) per active host, using nonblocking pipes and a bounded line parser. The destination is one validated argument. [OpenSSH options](https://man.openbsd.org/ssh_config) require trusted host keys and disable forwarding. [Saved hosts](../src/swarm/config.rs) are limited to 12 destinations and a 16 KiB file with owner-only permissions.
- The [collector protocol](SwarmProtocol.md) specifies the request bytes and interval frames used by the temporary [Mac helper](../native/swarm.c), [Linux sampler](../src/swarm/collect-linux.awk) and [Windows bridge](../src/swarm/collect-windows.ps1). The [decoder](../src/swarm/protocol.rs) checks sequence and duration. The [aggregator](../src/swarm/aggregate.rs) aligns streams on the receiving Mac’s monotonic clock and reports coverage for each metric.
- The [history writer](../src/archive/store.rs) receives bounded data from local and SSH workers, accumulates [time-weighted measurements](../src/archive/stats.rs) and batches updates in SQLite transactions. The [headless CLI](../src/archive/cli.rs) opens a read-only snapshot before any GUI or collector starts. MacRes uses [SQLite secure deletion](https://www.sqlite.org/pragma.html#pragma_secure_delete) in FAST mode during normal recording and ON mode for an explicit history clear. Post-commit compaction is best effort. See [the storage and JSON contract](CLI.md).
- [Swarm analytics](../src/archive/analysis.rs) feeds the [native report](../src/ui/report.rs), deterministic Byte answers and the [CLI](CLI.md#query-history). The [agent board](../src/archive/cli/leases.rs) stores short leases separately from measurements. See [the comparison methods and research references](SwarmAnalytics.md#design-choices-and-references).
- The [host CLI](../src/swarm/config/cli.rs) shares validation and atomic saves with the app. [Viewer controls](../src/control.rs) use an owner-only Unix socket and verify the macOS user at both ends. Only the Mac app can apply these changes.
- The [read-only viewer](Viewer.md) serves a fixed set of assets on loopback. Authenticated [HTTP workers](../src/viewer/http.rs) share one [bounded chart snapshot](../src/ui/swarm/browser.rs) for Explore and one [window image](../src/viewer/feed.rs) for Mirror per interval, each on demand. Explore uses the last five minutes of already sampled readings. Browser navigation is local to [the inspector](../src/viewer/inspect.js). [Canvas charts](../src/viewer/charts.js) reuse vector paths or cached Winamp images for cursor movement and animation. Private views invalidate both caches. HTTP workers can share one compressed chart response, while a separate worker [downsamples and encodes](../src/viewer/frame.rs) requested PNGs.

Read [How readings work](Measurements.md) for the meaning of the numbers, meter selection and limitations.

## How Byte finds events

The [sampler](../src/telemetry/mod.rs) creates the process tracker and journal queue only when Advisor is enabled. Turning it off disconnects that queue and releases the tracker even while sampling is paused. A new session gets a fresh queue so a delayed reading cannot restore cleared advice. The chart history, recorder and Swarm reports operate independently.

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

The rolling [history](../src/history.rs) can show an hour at a half-second cadence. It keeps boundary samples for transitions. The [curve renderer](../src/ui/chart.rs) preserves local highs and lows in time order within each display pixel. It joins measured endpoints across missed updates. Hover inspection and statistics use the original samples. The CPU rasterizer draws the resulting geometry. It skips a frame that matches the one on screen and otherwise redraws only the areas that changed. The process list lays out only visible rows.

The [Winamp renderer](../src/ui/analyzer.rs) divides the same time axis into equal columns. CPU, GPU and transfer rates cover the measured interval ending at each timestamp. For memory, temperature and power, adjacent readings meet halfway between their timestamps. A missing poll or a long pause breaks the run. Each column uses the time-weighted mean. Winamp adds a peak tick to the LED segments. Peak inspection uses the same time boundaries as drawing. Network and disk mirror their two directions on a shared scale. Multiple series on the same side of the axis keep their curves.

The [tile editor](../src/ui/tiles.rs) stores order, visibility and relative size by instrument in [display preferences](../src/ui/preferences.rs). It leaves the sample history and recording schedule alone. The [theme command](../src/control/theme.rs) and [theme skill](../.agents/skills/macres-theme/SKILL.md) use the same [pack loader](../src/ui/theme/pack/files.rs) as Settings.

The [spike detector](../src/history/spike.rs) runs when a chart series changes. It requires a quiet baseline for at least 80% of observed time, a minimum contrast and a narrow peak with measured neighbors. A [marker](../src/ui/chart/marker.rs) uses the animated point’s coordinates. [Byte](../src/ui/byte/spike.rs) can attach a simultaneous local leader from the journal without changing its conversation.

## Testing and benchmarks

The regular tests exercise SQLite retention and restart handling, placement, time weighting, spike detection, simulated Linux counters, Swarm host editing, SSH failure handling, counter parsing, pause and reconnect state, process grouping, filters, power estimates, device identity, counter resets, sampling gaps, a simulated hour of activity, display scaling, chart geometry and keyboard navigation. CI runs the regular tests and verifies packaging without opening a window. Use a Mac with a working Metal display for the full [smoke test](../scripts/smoke.sh).

The optional tests profile SQLite writes and a simulated hour of 13 hosts, run the Swarm collector locally without SSH, check available local Docker sockets, read the local counters, verify process group totals, exercise pause and sensor opt-out, check Mach host reference counts and measure CPU-side display work. Run them one at a time because the live benchmark measures CPU time for the entire test process.

```sh
cargo test --release --locked -- --ignored --test-threads=1 --nocapture
```

The [dashboard benchmark](../src/ui/tests.rs) uses synthetic readings for 620 processes and 32 logical cores. The original timings below were measured with Byte open. The benchmark now uses the default dashboard with Advisor off. Each configuration has 12 warm-up frames and 100 measured frames. The benchmark ran five times in release mode with chart transitions enabled on an M4 running macOS 15.8.3. The table shows the median of the five runs’ medians and the median of their 95th percentiles.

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

With Advisor enabled, the [app tracker benchmark](../src/patterns.rs) follows 512 simulated processes for an hour at two samples per second. Four processes are busy. The measured intervals and sparse activity counters together reserve 2.52 MiB on Apple silicon, down from 4.50 MiB. If every process is busy in every interval, the buffers still reserve 4.50 MiB. These figures exclude queue headers and allocator overhead.

To compare CLI peak memory across builds, run `python3 scripts/measure-reports.py target/debug/macres` and optionally append another binary path. The [benchmark](../scripts/measure-reports.py) uses a temporary profile with four hosts and 10,080 minute buckets each. Read the `peak memory footprint` line in bytes for each format. Compare the same build profile and repeat runs to account for allocator variation. The CLI holds the final response until all queries succeed, so longer JSON output still needs more space.

A separate headless check with live M4 counters, motion and Byte took 0.3787 CPU seconds in 20.02 seconds, or 0.189% of total ten-core capacity. It collected 20 samples and prepared 135 frames. The measurement covers the test process only. It excludes the external network helper, the native window, rasterizing and presentation.
