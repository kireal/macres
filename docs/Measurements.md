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

[Swarm](Guide.md#swarm) keeps **This Mac** on the same local counters as the main dashboard. Other rows use a [short shell program](../src/swarm/collect.zsh) running in an SSH session on each selected Mac. It reads `top` in delta mode with zero process rows and `vm_stat` at roughly two-second intervals. The local interval selector has no effect on these sessions.

| Remote value | How to read it |
| --- | --- |
| CPU | 100% minus the idle percentage across the whole Mac. |
| Memory | Used and total physical RAM. The calculation adds active, inactive, wired, speculative and compressed physical pages, subtracts purgeable and file-backed pages, then multiplies by the Mac’s page size. |
| Disk I/O | Bytes read and written per second across the drives reported by `top`. |
| Network | Bytes received and sent per second across the interfaces reported by `top`. Interface coverage can differ from the local panel. |

Remote I/O rates are approximate. The system tool rounds byte counts before MacRes divides by elapsed time on the sending Mac. The first reading, a skipped interval or a remote interval outside 1–3.5 seconds sets a new baseline. If an acknowledgement is late, the collector skips measurements until the receiver is ready. An arrival at least four seconds after the previous one also sets a baseline. The last valid values stay in place with their original age during a brief delay. The clocks on the two computers need no synchronization. Graphs use a clock on the viewing Mac that includes time spent asleep. Readings older than seven seconds are marked **Delayed** and omitted from live comparisons.

Remote history stays in memory for up to one hour. Leaving Swarm or disconnecting a Mac clears the corresponding history. The remote sampler stops when the session closes and also has a timeout if the receiver stops acknowledging readings. No helper is installed.

## Byte and privacy

Byte summarizes up to one hour of local measurements. It can identify spikes, sustained activity, leading processes, memory changes and energy use. The energy figure integrates watts over the observed time in watt-hours. A reading includes its coverage and power scope. Measurements from incompatible power scopes stay separate. A process leading at a peak is a clue to investigate, and other processes can contribute too.

[App Patterns](Guide.md#app-patterns) tracks live processes by PID and start time. It checks for increasing CPU and RAM use, sustained CPU or GPU activity, repeated CPU bursts, heavy writes and network transfers. Quitting a process removes it from the tracker on the next complete samples. The host journal can still name a past leader.

The app keeps the sample history and Byte questions in memory. Byte uses only this Mac’s local readings. MacRes has no central reporting service. Opening Swarm lets you receive aggregate measurements from the Macs you have added. It uses executable paths for names and app icons, without requesting process command lines or environments. The preferences file only holds display and sampling choices. Saved Swarm destinations and display names are kept separately. Snapshot mode skips SSH and the saved list. The optional snapshot command writes a PNG at the path you supply. Use `--private` to replace process names, process IDs, container identifiers and selected device labels. This mode omits App Patterns. Review the remaining hardware and activity details before sharing.

## Sources

The bundled [macmon library](../vendor/macmon/README.md) reads IOReport, SMC, HID, battery and Mach counters. Its energy fallbacks draw on [mactop](https://github.com/metaspartan/mactop), and its display power keys reference [Stats](https://github.com/exelban/stats). MacRes adds a [native macOS bridge](../native/mac.m), [per-device sampling](../src/telemetry/io.rs), [GPU client tracking](../src/telemetry/gpu.rs) and the [process sampler](../src/telemetry/processes.rs).

Some Apple hardware interfaces vary across macOS and chip generations. If IOReport or HID functions are missing, MacRes still opens and uses the counters that are available. Turn off Apple silicon sensors in Settings to keep using basic CPU, GPU, memory, process and I/O counters when hardware sampling causes problems. You can also launch the executable with `--counters-only` for a single session.
