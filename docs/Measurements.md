# Reading MacRes

Click a panel for a larger plot and its minimum, average and peak. Hover a trace to examine a sample. A dash means the counter is unavailable or still waiting for a second sample. A reported zero means the counter was available and recorded no activity at the displayed precision.

MacRes measures elapsed time between readings. The interval selector sets a target, and a slow collection can take longer. The footer reports collection time in milliseconds. While the monitor is running, MacRes uses [Apple’s activity API](https://developer.apple.com/documentation/foundation/processinfo/activityoptions/userinitiatedallowingidlesystemsleep) to continue sampling in the background while allowing idle sleep. A pause releases this activity and stops the sensors and the network helper. Resuming or waking from sleep starts a fresh measurement interval. Gaps are excluded from time-weighted summaries.

## The six panels

**CPU** shows the average fraction of time each core was active. Each core has equal weight. The labels follow the tiers reported by the chip. The clock in the overview is the fastest reported tier average. A fixed readout shows the core label, load and active frequency when available. If hardware residency counters are missing, MacRes computes busy time from the user, system, nice and idle ticks provided by Mach.

**CPU temperature** uses macmon’s average of valid CPU readings from Apple SMC or, when unavailable, HID. MacRes names the provider below the charts. A temporary gap leaves the sample blank. A different provider must supply two consecutive readings before replacing the original one. If a missing SMC channel also has two missing HID readings, the sampler waits 30 seconds before requesting another scan for that channel. The detail chart and its statistics use the most recent provider, so a change of source cannot create a false jump.

**GPU** uses the Apple graphics driver's device utilization percentage. The detail view also shows renderer load, tiler load and the time spent in active frequency states. The GPU can be awake between jobs. On systems missing the device counter, the chart uses active state time. GPU memory is part of the Mac's unified RAM. The GPU can reserve more than it is actively using.

**Memory** combines active, inactive, wired, speculative and compressed pages, then subtracts purgeable and external pages using macmon's formula. The pressure status comes from the kernel's normal, warning or critical flag. The pressure trace uses the percentage reported through the separate memory level counter. Swap usage can stay high after an app closes.

**Power** prefers the raw SMC system reading. MacRes shows the selected key, usually PSTR. Desktops can also expose PDTR or PD0R. The reading can differ from power measured at the outlet. A meter change requires two consecutive observations. If that meter is unavailable, the panel names the available components it covers. CPU, GPU, Neural Engine, DRAM and display counters depend on the model and macOS version. Different meters can sample at slightly different moments. Adding component watts to the system total would count them twice. Fanless Macs have no fan readings. Battery status and cycle count appear when available.

**Network** sums receive and send rates over active Ethernet-type interfaces with recorded traffic, including Wi-Fi. It omits loopback, tunnel interfaces and vmenet devices. The link speed, where shown, is the interface's reported capacity. The process table shows combined traffic from the system's `nettop` tool. Socket traffic and interface totals can differ.

**Disk I/O** uses the byte counters of each physical storage driver and excludes disk images. The detail panel pairs each drive with its largest mounted user filesystem so shared APFS volumes are counted once. Values can differ from the physical drive size. Capacity refreshes every 30 seconds and when the attached drives change. A newly attached drive or a reset counter needs a new baseline.

## Processes

MacRes reads process IDs, start times and short names from the kernel. It uses libproc for CPU time, memory, threads and disk activity where permitted. Some protected tasks expose only resident memory and CPU time through `ps`. These fields normally refresh every three seconds. Changes in process identity reset the rate calculations.

- **CPU** is a percentage of total machine capacity. One saturated core on a 10-core Mac accounts for about 10%. **CPU time** accumulates across threads and can be longer than elapsed wall time.
- **Memory** uses physical footprint when available and otherwise resident size. Shared pages and different accounting rules mean process memory will not add up to system usage.
- **GPU** compares each client's accumulated GPU queue time with elapsed time. Multiple clients can overlap. Process percentages need not sum to the device load. The process table includes CPU time in place of WinRes's dedicated graphics memory column.
- **Power ~** estimates a share of measured CPU and GPU watts from activity. For each meter the scale is measured watts divided by the greater of 100 and the sum of tracked percentages. Some power remains unattributed at idle. Use the column to compare tasks. Press W to inspect one component at a time.
- **Read** and **Write** report per-task disk I/O. Caches and background writes can separate a task's request from activity at the drive.
- **Network** uses a one-second sample from `nettop`. It can update at a different time from the charts. If the helper stops reporting, old values expire after three seconds.

**Application groups** use the outer app bundle when macOS supplies an executable path. MacRes recognizes the Codex components embedded in ChatGPT separately. It follows their current child processes by parent PID and start time. A command that detaches or loses its parent can appear separately. An external launcher such as the npm CLI’s parent Node process stays independent. A tool shipped inside an app stays with that app when it launches the tool. When launched by Codex, the tool belongs to Codex. In a separate terminal it keeps its executable name. If ownership is unknown, MacRes groups by executable name. It does not read command arguments. The group GPU column uses the busiest combined engine and retains any higher measured process peak. Byte continues to track individual process instances.

**Task costs** use each process’s own counters once. The monitor converts each process CPU reading to logical cores using its host capacity before summing. For example, 50% on a four-core Mac and 50% on a 24-core worker add up to 14 cores. A six-core job can therefore appear under an SSH client that itself uses almost no CPU. An unavailable CPU count leaves the measured RAM intact. Shared pages can occur in several processes. A task's summed memory is an estimate and freeing that task may recover a different amount.

**Attribution** comes from current parent relationships on one machine and optional labels supplied by a launcher. The [task view](Guide.md#tasks-across-machines) excludes stale, stopped and nested contributors. Short-lived work between samples can go unseen. An agent running entirely inside a parent process has no separate resource counters.

**Grouping** uses the reported run and task when available. Otherwise MacRes follows each command launched by the agent through its shells. A command and its children normally form one task. For example, thirty loader children under a single Python command add one task. Recognized worker pools with a common parent can also collapse into one row. A sibling test beside a reported build stays separate. An inferred SSH connection in the tree cannot move usage from one task to another.

**Similar commands** with the same agent and activity can share one row when the launcher supplies no session. The count is the number of inferred commands. They may be independent. MacRes adds their costs after assigning each process once. The underlying trees and declared sessions stay distinct.

**[Group history](Guide.md#graph-a-group)** follows the measured members at each observation, including workers that have since exited. A rolling memory buffer keeps up to five minutes for leading groups and recent selections. Missing observations leave gaps. CPU and RAM use the same accounting as the rows. Disk rates and estimated power come from the local members with available counters. A partial reading carries a `~`. These graphs add no process data to saved history or to SSH and fleet messages.

**Activity** describes work after grouping. Recognized hints and executable names on the main command take priority. When inspecting children, MacRes looks for one kind of work that accounts for at least 60% of measured CPU, including unidentified usage in the total. A bare Python or Node command can still have an unknown purpose. A hint can identify its operation without exposing the command line.

See the [process filters and examples](Guide.md#find-a-process) to combine name, PID, memory, CPU time and throughput conditions.

## Containers

The [reader](../src/containers/docker.rs) tries local Unix sockets only while the Containers view is active. It checks `~/.orbstack/run/docker.sock`, `~/.docker/run/docker.sock`, `~/.colima/default/docker.sock` and `/var/run/docker.sock`. It identifies duplicate sockets by device and inode and duplicate rows by full container ID. It ignores remote contexts and environment overrides such as `DOCKER_HOST`.

MacRes uses the Docker Engine’s container list and [one-shot statistics](https://github.com/moby/moby/blob/v27.5.1/api/swagger.yaml#L7523-L7535). The first refresh follows a baseline by about a second when cumulative counters are available. Later checks run about five seconds after each completed snapshot, independently of the host sampler. The first 256 containers per engine can appear. Slow responses or missing engine permissions can leave some counters blank.

- **CPU** uses the change in cumulative CPU time over the elapsed interval for each container. 100% means one virtual CPU. Compare this with **Processes**, where 100% means the full Mac.
- **Memory** follows [Docker’s cache adjustment](https://docs.docker.com/reference/cli/docker/container/stats/). The limit comes from the engine and can reflect the virtual machine’s capacity.
- **Read** and **Write** are changes in cumulative block I/O counters. Storage inside a Linux VM can be cached or combined before the Mac sees physical disk activity. If the engine omits a direction, the column shows a dash.
- **PIDs** counts tasks, including threads. These IDs belong to the engine’s environment.

If the initial API version is rejected, MacRes asks that engine for its supported version. The local Engine API can include command lines, labels and mount details in its list response. MacRes extracts only the ID, names, image and status for display, plus resource counters from the stats endpoint. The rest of each response is discarded. It never requests logs, executes container commands or sends management actions. Only the open view keeps the current snapshot and the baseline for rates. The host journal has no container history.

## Swarm

[Swarm](Guide.md#swarm) measures This Mac with the dashboard’s existing sampler. Each monitored destination uses one SSH session for resource readings. An [opted-in Docker detail](Guide.md#inspect-one-machine) uses an extra session while open. That snapshot is independent of the resource graphs. The interval selector applies to every machine. An idle remote sampler waits for a one-byte request and exits when the connection closes or it waits 15 seconds without a request. Only one request per machine can be outstanding.

### Sources by machine

| Source | CPU and memory | I/O and free space |
| --- | --- | --- |
| [Remote Mac](../native/swarm.c) | Non-idle Mach ticks across logical processors. Physical RAM adds active, inactive, wired, speculative and compressed pages, then removes purgeable and external pages. | Per-device storage and interface counters. Available space on the startup data volume, falling back to the root volume. |
| [Linux](../src/swarm/collect-linux.awk) | [Kernel CPU ticks](https://docs.kernel.org/filesystems/proc.html) for user, nice, system and interrupts. Idle, steal and I/O wait time do not add busy work. Used memory is MemTotal minus MemAvailable. | [Backing disks](https://docs.kernel.org/block/stat.html) count sectors in 512-byte units. [Interface bytes](https://docs.kernel.org/networking/statistics.html) exclude loopback and, on a full host, virtual overlays. The free space check reads `df -Pk /` about every ten seconds. |
| Linux with [cgroup v2](https://docs.kernel.org/admin-guide/cgroup-v2.html) limits | Where the exposed cgroup root has CPU or memory limits, MacRes reads its CPU usage, effective CPU set and quota. Capacity can be fractional. Used memory starts with current usage and discounts inactive file cache when available. | Per-cgroup I/O for visible backing devices and network namespace traffic. Space is for the guest root filesystem and can be shared. |
| [Windows via WSL](../src/swarm/collect-windows.ps1) | A Windows PowerShell process reads Windows processor time, visible physical memory and available bytes. The logical processor count is the one visible to that Windows process. | Windows physical disk counters, physical network adapters and the Windows system drive. Reconnect after changing adapters. English counter names and WSL interoperability are required. For incremental CPU counters, [Microsoft recommends a one-second interval](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.performancecounter.nextvalue?view=netframework-4.8.1#remarks). |

An unavailable counter displays a dash. Device changes and resets can produce a missing interval. The decoder divides byte differences by elapsed time on the remote machine. A baseline, skipped sequence, late response or implausible duration starts a new interval. No catch-up burst is requested. A network transfer between two machines can appear in both machines’ totals.

### Combining different machines

The dashboard keeps a short, timestamped stream per host on the receiving Mac. When hosts sample at slightly different times, it chooses a common boundary and weights CPU and I/O by the overlap of each measured interval with the displayed interval. It interpolates RAM only between measured values. A bounded wait absorbs ordinary jitter. A slow host can drop out without holding up healthy machines. The count in each panel shows how many hosts contributed. A change of membership or a long gap breaks continuity.

- CPU is total busy logical CPUs divided by total reporting capacity. A 4-CPU host at 100% plus a 12-CPU host at 0% gives 25% overall. CPU capacity does not adjust for clock speed, chip generation or performance versus efficiency cores.
- Memory uses total used bytes divided by total physical or limited bytes. Available memory is an estimate. Memory pressure and reclaimable cache vary by OS.
- Disk and network panels sum bytes per second by direction. Remote GPUs, temperature and power are outside these totals.
- The per-host ranking uses CPU deltas for the same process instance between scans. A full machine is 100%. A combined row scales that percentage by the host’s share of total capacity. Small changes keep near-tied rows stable. Each displayed value is measured. The local memory column uses the app’s footprint measure. Remote memory uses resident size or Windows working set.
- Live remote process scans are spaced about two seconds apart or longer. The first scan establishes a baseline. When process recording is enabled, background scans run about every five to six seconds. Aggregate counters continue at the selected interval.

Historical reports use observed core-time and byte-time directly. The [CLI](CLI.md) exposes per-resource coverage, retained sessions and the latest samples. A live chart, a stored average and the last saved snapshot can represent different observation times.

## Byte and privacy

Enable [Advisor](Guide.md#ask-byte) in Settings for local summaries and App Patterns. Byte summarizes up to one hour of measurements since opt-in. It can identify spikes, sustained activity, leading processes, memory changes and energy use. The energy figure integrates watts over the observed time in watt-hours. A reading includes its coverage and power scope. Measurements from incompatible power scopes stay separate. A process leading at a peak is a clue to investigate, and other processes can contribute too.

[App Patterns](Guide.md#app-patterns) tracks live processes by PID and start time. It checks for increasing CPU and RAM use, sustained CPU or GPU activity, repeated CPU bursts, heavy writes and network transfers. Quitting a process removes it from the tracker on the next complete samples. The host journal can still name a past leader.

Byte’s local journal and questions stay in memory for this session. When a CPU, GPU, network or disk graph has a prominent burst against a quiet background, hover over the label for its value and context. Byte checks for a leader at the exact local observation. A network leader covers both directions together. For remote and combined charts, Byte uses the selected measurements without attaching a local process.

MacRes has no central reporting service. It reads local executable paths for names and icons. Saved SSH destinations, preferences and the [SQLite archive](CLI.md#storage-and-privacy) live in separate files. Load recording defaults to on. Top process names require opt-in to persist. The archive excludes command lines, paths and SSH credentials. Disconnecting stops new remote observations and leaves earlier records available.

Snapshot mode skips SSH and the saved list. The optional snapshot command writes a PNG at the path you supply. Use `--private` to replace process names, process IDs, container identifiers and selected device labels. This mode omits App Patterns. Review the remaining hardware and activity details before sharing.

## Sources

The bundled [macmon library](../vendor/macmon/README.md) reads IOReport, SMC, HID, battery and Mach counters. Its energy fallbacks draw on [mactop](https://github.com/metaspartan/mactop), and its display power keys reference [Stats](https://github.com/exelban/stats). MacRes adds a [native macOS bridge](../native/mac.m), [per-device sampling](../src/telemetry/io.rs), [GPU client tracking](../src/telemetry/gpu.rs) and the [process sampler](../src/telemetry/processes.rs).

Some Apple hardware interfaces vary across macOS and chip generations. If IOReport or HID functions are missing, MacRes still opens and uses the counters that are available. Turn off Apple silicon sensors in Settings to keep using basic CPU, GPU, memory, process and I/O counters when hardware sampling causes problems. You can also launch the executable with `--counters-only` for a single session.
