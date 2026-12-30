# Swarm reports and agent coordination

Open **Swarm → Report** or press **⌘R**. Choose [**Tasks now**](#report-on-tasks) to see what is using your machines right now. **History** shows when the load changed, how much capacity the machines used and which applications were sampled at the time.

![Pixel-art Swarm Report with four aligned tracks, measured gaps, a shared cursor, CPU jump and disk peak](SwarmReport.png)

*These examples use simulated machines, readings and agent declarations.*

[Compare report themes](themes/index.html#macos/report/studio) to see how the same readings look with different guides. The portrait follows your selected [theme](Themes.md) in **History**, **Tasks now** and the **Agent Board**, including when a report is frozen.

## Read the report

1. Choose **1h**, **24h** or **7d**. Each bar covers one, five or sixty minutes respectively. The right edge is the last closed minute. The dates above the chart use the Mac’s local clock. **Refresh** takes a new snapshot.
2. Move over a row to select both host and time. Click or drag, step with **←** and **→**, change host with **↑** and **↓**, or press **Replay** to advance automatically. All rows share one clock and scale. Scrolling leaves the headings in place.
3. Switch metrics without moving the cursor. **CPU** shows utilization weighted by measured logical CPU time. **Free RAM** shows the lowest available memory. **Disk I/O** combines reads and writes. **Network** combines downloads and uploads. These rates are bytes per second.
4. Try **Job fit** to compare a Rust build, a Python workload or a local model on the same interval. Each fraction counts matching minutes over minutes with sufficient measurements. See [profile values and sustained fit](CLI.md#resolve-a-destination) before choosing a live host.
5. Choose **Apps** and select an executable. **CPU %** averages the name’s share of host CPU across its saved appearances. **RAM** shows its highest sampled memory. The percentage beside a host is the share of minutes in which the name appeared. A dash means there was no reading. Switch to **Seen** for the count of minutes with that name over minutes with any saved leaders. For example, `3/5` means the name appeared in three of five sampled minutes. A zero here means it was absent from those samples. It could still have been running.
6. Select **CPU jump** or **Peak I/O** to jump to the strongest event and read the guide’s explanation. Even on a weekly chart, the note describes the specific minute inside the selected bar. A CPU leader at the same time is a clue. The archive cannot attribute disk traffic to that process.

Coverage beside each host follows the selected metric. Dim bars have partial coverage. A hatched gap carries no reading. Missing time contributes neither busy nor spare capacity. A fully observed eight-core machine at 25% CPU for one hour contributes two busy and six spare core-hours. Reported CPU coverage is the fraction of host-minutes measured across machines with observations in the range. Hosts that never reported in this period have no row. Known nested guests are excluded.

The first time you open an empty report, check **Settings → History**. **Load only** is enough for capacity and event charts. **Load + processes** also retains sampled CPU leaders. New settings only affect future collection. Closing Report drops its copy of the data.

## Report on tasks

Choose **Swarm → Report → Tasks now** or click **Task report** in the guide. Select **Personal Swarm** for the combined cost or a machine for its contribution alone. From **This Mac**, press **⌘R** and choose **Tasks now** for a local report.

![A task report showing how two machines share one Claude task](TaskReport.png)

In this example, Claude’s **Load training data** uses **16.93 CPU cores** and **24.72 GiB** across two machines. Click the task to see its [resource history](Guide.md#graph-a-group) and the split. Click **GPU worker** to isolate its 16.78 cores. Select **This Mac** on the left to see the local 0.15 cores and the other tasks running here. Choose **Personal Swarm** to restore the combined view.

The **Python job** row combines ten similar commands under Claude on the Build Mac. Their combined cost is 6.12 cores. These inferred groups can include independent commands. Reported sessions stay separate.

- Click **CPU cores** or **RAM** to rank tasks. Sorting keeps the selected task and its graph open. Long lists show the top five and combine the rest under **Other**. Click **Show all** to see them.
- Choose **Freeze** to hold the same readings while switching between machines. **Resume** returns to live readings.
- **Copy text** includes the local timestamp and every task in the selected scope, including collapsed rows. The combined report includes each machine’s share. Exports include task, agent and session labels and omit process IDs and command lines.

**Usage** includes ordinary apps and whole runs. The **Tasks** table also shows shared overhead and unassigned agent activity. Byte and the task report count only work assigned to tasks. The report lists excluded overhead separately. Only machines with current readings contribute. A `~` marks partial readings, and shared memory can count more than once.

Task grouping uses the live process trees and agent declarations. The graphs keep up to five minutes of recent readings in memory. **History** saves measurements and optional sampled app names without task identities. Freeze or copy a task report while the work is running.

## Ask Byte

Enable **Settings → Advisor**, then open **Usage**, **Tasks** or **More → Process trees** on the Swarm dashboard and press **⌘B**. Try **Task CPU**, **Task RAM** or **By host**. Click a host to ask which task uses the most of that resource there. On **This Mac**, **By agent** groups the work by launcher. Task questions also work in the narrow Byte window.

![Byte identifying the largest task and showing task totals by machine](TaskByte.png)

Try `Which task uses the most RAM?`, `Claude tasks` or `Task CPU on This Mac`. With the example task visible, ask `Where is Load training data running?` to see which machines share the work. Byte uses the same measurements as the task report. Task analysis runs locally over the existing samplers and pauses browser mirroring.

Switch the top control to **Swarm**, open Byte with **⌘B** and try one of these prompts. Byte uses local rules. Reading the archive or checking capacity does not contact a remote machine.

| Prompt | How to read the answer |
| --- | --- |
| `What happened while I was away?` or `recap 30m` | Average CPU, coverage and highest observed host sample. The default is one hour. |
| `Which machine is unexpectedly busy?` | Strongest qualifying CPU rise over a short baseline. |
| `What was running when disk activity peaked?` | Peak minute and any saved CPU leader. |
| `CPU for Python now` or `How much CPU is Python consuming across my entire Swarm?` | Share of reporting Swarm CPU from matching entries in each machine’s five live leaders. Byte weights by logical core count and reports how many hosts supplied leaders. Other processes can be missed. |
| `apps 1h` or `CPU for Python 1h` | Frequencies or the highest host-specific mean when listed. Historical samples on different machines can cover different times. |
| `Agent board` or `Who started Python?` | Count declarations by state or look up a declared process. Byte checks open and unconfirmed entries first, then finished entries. If several match, open **Agents** to compare sessions and PIDs. |
| `Which apps grew in memory?` | Compare average sampled minute peaks for the same executable and host in each half of the window. A name can represent different PIDs. |
| `Studio yesterday` | Compare the last two complete UTC days if both have 80% CPU coverage. Faster execution would require job timings. |
| `efficiency 7d` | Observed utilization and busy and spare core-hours. |
| `Where should I run four agents?` | A fresh placement check with 1 logical CPU and 2 GiB per agent. The shortcuts `rust-build`, `python-heavy` and `local-llm` use the CLI profiles. |

Keep the Swarm dashboard visible beside Byte for questions about the five live process leaders. In a narrow window the guide covers the dashboard and that ranking pauses. Widen the window to dock Byte or ask about a saved interval.

The [CLI](CLI.md#query-history) and the report use the same closed-minute calculations. The eight most frequent saved names are ranked by appearances. Brief or quiet work can be absent. A memory comparison requires positive readings in three distinct minutes in each half on the same host. Multiple sessions in one minute contribute one maximum. A CPU jump needs a rise of at least 20 percentage points above the previous five consecutive minutes in the same session. Each minute needs at least 80% CPU coverage. A disk peak needs positive read or write traffic and 80% disk coverage in the selected minute.

## See who started what

![Agent board with one reservation, two running declarations and a finished job](AgentBoard.png)

Open **Swarm → Agents** to see recent declarations from agents using the same MacRes profile. The board shows the host, agent, session, task, reason, reported process and optional PID. Hover over a row to read clipped labels. Active entries stay first and the view refreshes every five seconds while open.

The simplest workflow is [one start record](CLI.md#agent-board) after a process launches. **Log only** has no capacity hold. An agent can instead reserve a host before launch and attach the process to that job. An agent that stops checking in loses its hold after two minutes. **Unconfirmed** means the process may still be running. MacRes does not infer ownership from a name or PID, enforce quotas, launch work or kill processes.

## Design choices and references

The two layout prototypes were a grid of host cards with a common scrubber and stacked host tracks with a single cursor. The stacked tracks keep timestamps aligned and show all four machines together at the smallest supported window size. For larger fleets, vertical scrolling preserves the time axis. The browser’s [five-minute Replay](Viewer.md) works on already shared samples. It never reads the archive or the board.

- Grafana’s state timelines show per-entity history and gaps. Netdata’s infrastructure summary pairs a time window with a short account of notable changes. The MacRes report combines shared tracks with two direct jumps to measured events. [Grafana](https://grafana.com/docs/grafana/latest/visualizations/panels-visualizations/visualizations/state-timeline/) and [Netdata](https://learn.netdata.cloud/docs/netdata-ai/insights/infrastructure-summary).
- Slurm reports cluster utilization over time. MacRes derives busy and spare core-hours from the actual measurement intervals. [Slurm accounting reports](https://slurm.schedmd.com/sreport.html).
- AWS Compute Optimizer exposes utilization and headroom preferences. MacRes uses explicit resource thresholds and reports the proportion of past windows that met them. [AWS rightsizing preferences](https://docs.aws.amazon.com/compute-optimizer/latest/ug/rightsizing-preferences.html).
- Historical windows can be correlated. MacRes uses a Wilson lower score only to order candidates with different sample counts. It makes no forecast of job success. [NIST’s description of the Wilson method](https://itl.nist.gov/div898/handbook/prc/section2/prc241.htm).
- A renewable lease gives agents a bounded way to signal liveness. For reservations, the local board uses 45-second check-ins and a 120-second expiry. Entries that hold nothing last two hours. These are MacRes defaults. [Kubernetes leases](https://kubernetes.io/docs/concepts/architecture/leases/).
