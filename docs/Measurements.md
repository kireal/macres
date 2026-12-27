# Reading MacRes

Click a panel for a larger plot and its minimum, average and peak. Hover a trace to examine a sample. A dash means the counter is unavailable or still waiting for a second sample. A reported zero means the counter was available and recorded no activity at the displayed precision.

MacRes measures elapsed time between readings. The interval selector sets a target, and a slow collection can take longer. The footer reports collection time in milliseconds. While the monitor is running, MacRes uses [Apple’s activity API](https://developer.apple.com/documentation/foundation/processinfo/activityoptions/userinitiatedallowingidlesystemsleep) to continue sampling in the background while allowing idle sleep. A pause releases this activity and stops the sensors and the network helper. Resuming or waking from sleep starts a fresh measurement interval. Gaps are excluded from time-weighted summaries.

## The six panels

**CPU** shows the average fraction of time each core was active. Each core has equal weight. The labels follow the tiers reported by the chip. The clock in the overview is the fastest reported tier average. Core tooltips give active frequencies when available. If hardware residency counters are missing, MacRes computes busy time from the user, system, nice and idle ticks provided by Mach.

**GPU** uses the Apple graphics driver's device utilization percentage. The detail view also shows renderer load, tiler load and the time spent in active frequency states. The GPU can be awake between jobs. On systems missing the device counter, the chart uses active state time. GPU memory is part of the Mac's unified RAM. The GPU can reserve more than it is actively using.

**Memory** combines active, inactive, wired, speculative and compressed pages, then subtracts purgeable and external pages using macmon's formula. The pressure status comes from the kernel's normal, warning or critical flag. The pressure trace uses the percentage reported through the separate memory level counter. Swap usage can stay high after an app closes.

**Power** prefers the SMC system reading. If that meter is unavailable, the panel names the available components it covers. CPU, GPU, Neural Engine, DRAM and display counters depend on the model and macOS version. Different meters can sample at slightly different moments. Adding component watts to the system total would count them twice. Fanless Macs have no fan readings. Battery status and cycle count appear when available.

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

See the [process filters and examples](Guide.md#find-a-process) to combine name, PID, memory, CPU time and throughput conditions.

## Byte and privacy

Byte summarizes up to one hour of local measurements. It can identify spikes, sustained activity, leading processes, memory changes and energy use. The energy figure integrates watts over the observed time in watt-hours. A reading includes its coverage and power scope. Measurements from incompatible power scopes stay separate. A process leading at a peak is a clue to investigate, and other processes can contribute too.

The app keeps the sample history and Byte questions in memory. It requests no account credentials and sends no measurements to a server. It uses executable paths for names and app icons, without collecting command-line arguments or environments. The preferences file only holds display and sampling choices. The optional snapshot command writes a PNG at the path you supply. Use `--private` to replace process names, process IDs and selected device labels. Review the remaining hardware and activity details before sharing.

## Sources

The bundled [macmon library](../vendor/macmon/README.md) reads IOReport, SMC, HID, battery and Mach counters. Its energy fallbacks draw on [mactop](https://github.com/metaspartan/mactop), and its display power keys reference [Stats](https://github.com/exelban/stats). MacRes adds a [native macOS bridge](../native/mac.m), [per-device sampling](../src/telemetry/io.rs), [GPU client tracking](../src/telemetry/gpu.rs) and the [process sampler](../src/telemetry/processes.rs).

Some Apple hardware interfaces vary across macOS and chip generations. If IOReport or HID functions are missing, MacRes still opens and uses the counters that are available. Turn off Apple silicon sensors in Settings to keep using basic CPU, GPU, memory, process and I/O counters when hardware sampling causes problems. You can also launch the executable with `--counters-only` for a single session.
