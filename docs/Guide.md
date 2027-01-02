# Using MacRes

## Install

MacRes runs on Apple silicon Macs with macOS 13 or later. It draws the dashboard on the CPU, which keeps its memory use low and steady. The app includes the sensor code, fonts and artwork.

1. Download the **[disk image](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)**, open it and drag **MacRes** to **Applications**.
2. Eject the disk image and open MacRes from Applications.
3. Give the first sample a moment. A rate needs two readings before it can appear.

For a portable copy, expand the **[Apple silicon ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip)** in Finder and open the app in a writable folder. Both packages contain the same app.

For an existing installation, see [Software updates](#software-updates). Check the app version with Finder’s **Get Info**. For a manual installation, follow the [CLI setup instructions](CLI.md#get-started). If you have more than one copy, use `command -v macres` and `macres --version` to check which command runs.

### Homebrew

Install from the project’s [public tap](https://github.com/kireal/homebrew-tap). Homebrew checks the disk image against the SHA-256 pinned in the [cask](https://github.com/kireal/homebrew-tap/blob/main/Casks/macres.rb).

```sh
brew install --cask kireal/tap/macres
open -a MacRes
```

The Homebrew cask also installs the `macres` command. Use `macres --version` to confirm the CLI version after installation or upgrade.

If you already installed manually, quit MacRes and move any existing copy in the destination folder aside first. Keep the copy you intend to use. A second installation in your own Applications directory can make it difficult to tell which version opened.

To update a Homebrew installation, quit the app and run both commands.

```sh
brew update
brew upgrade --cask kireal/tap/macres
```

To remove it, run `brew uninstall --cask kireal/tap/macres`. The cask unlinks the `macres` CLI. Your preferences, saved hosts and recorded history stay in your Library. To remove sessions from the MacRes archive, use **Settings → History → Clear history** before uninstalling. This does not erase exports or backups or guarantee physical erasure from disk.

## Software updates

**MacRes → Check for Updates…** is available in releases starting with 0.6.3. If you have 0.6.2 or earlier, quit the old copy and install the newer one in its place or [upgrade with Homebrew](#homebrew). Your preferences and recorded history stay in place. Keep the app in a writable folder, outside the disk image.

In the first MacRes window, open **Settings → Software updates** and choose how to update.

| Mode | What happens |
| --- | --- |
| **Manual** | Check only when you choose **Check for Updates…** or **Check Now…**. Choose this if you use [Homebrew](#homebrew) to upgrade. |
| **Notify** (default) | Check on first launch and about once a day while running. Review the offer before downloading. |
| **Automatic** | Download a verified update in the background. Install it when the last copy quits or after MacRes stays hidden for 30 seconds with no work that needs to stay open. |

An arrow on the Dock icon means an update is available or ready. Choose **Show Update…** to see the offer or **Restart to Update** to install a staged update now. Finish any edits and quit other instances of the same app first. **⌘W** hides MacRes and **⌘Q** quits it.

Automatic restarts wait while another copy is running, sampling is paused, the browser viewer is enabled, Swarm is monitoring saved hosts, history is being cleared, or you have an open dialog, layout edit, unsent Advisor question or unsaved settings. MacRes reopens hidden after a quiet restart. Recorded history stays on disk. As with any quit, the live charts and Advisor conversation start over.

Checks contact GitHub Releases. GitHub receives network request details such as your IP address and app version. System profiling is off. MacRes sends no readings, process names, questions or saved hosts with update checks. Sparkle verifies the signed feed and ZIP against the update key in the app. If a check fails, retry from the MacRes menu or [check a manual download](#check-your-download). The CLI, snapshot exports and ordinary source builds never run the updater.

## Check your download

Releases are ad hoc signed and have no Apple notarization. macOS may show a warning. See [Apple’s instructions for apps from unidentified developers](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac). Open the app only if you trust its source.

Download [SHA256SUMS.txt](https://github.com/kireal/macres/releases/latest/download/SHA256SUMS.txt) from the same [release](https://github.com/kireal/macres/releases) as your file. In Terminal, go to the folder with your download and run the command for your package.

```sh
shasum -a 256 MacRes-apple-silicon.dmg
```

For the portable ZIP, use `shasum -a 256 MacRes-apple-silicon.zip`. Compare the full result with the line for that file. If they differ, discard the file and check the release version. To verify everything with `shasum -a 256 -c SHA256SUMS.txt`, download all listed files into one folder, including `appcast.xml` when present.

## Zoom the dashboard

Use **−** at the bottom right to fit more rows in the same window. Use **+** to make text and charts larger. Click the percentage to return to automatic sizing.

MacRes remembers your zoom level. If you shrink the window, MacRes limits the zoom to keep the controls visible. Enlarge the window to get your chosen zoom back.

## Arrange tiles on This Mac

Drag a chart onto another chart to move it there. The other charts shift as you drag. Release to keep the new order, or press `Esc` or drop outside the charts to cancel. A click still opens details.

Click the **grid button** beside the refresh rate to restore the original chart sizes. CPU and Power get more space. Your order, hidden charts and Processes divider stay in place.

Move the pointer near a chart’s right edge to reveal the resize handle. Drag to resize the chart and its neighbor. Each chart stays at least 230 points wide. Click the handle and use `←` or `→` for 16-point steps. Press `Esc` to cancel a drag. Double-click the handle or press `Return` to restore that row’s S/M/L sizes.

Move the pointer to the top edge of **Processes** to reveal the divider. Drag up to see more rows or down for taller graphs. MacRes leaves room for at least three process rows and keeps each graph row at least 130 points tall. Press `Esc` to cancel a drag or double-click the divider to reset it.

Click the divider or press `Tab` to focus it. Use `↑` or `↓` to adjust it by one row and `Return` to reset. Press `F` to toggle the full list without changing the split. MacRes saves chart proportions and list height when you close the window or quit.

Click **Layout** beside uptime, press `⌘L` or choose **View → Edit Layout**. You can also right-click a tile to resize or hide it.

- **Move** a chart by dragging it or use the arrow buttons to move one place at a time.
- **Resize** with **S**, **M** or **L**, or drag the handle on the tile’s edge. When a single tile fills the row, drag its bottom handle to change its height.
- **Hide** a tile with **×**. Click its name under **Add back** to restore its position and size preset. Changing a preset or rearranging charts resets custom widths only in the affected rows.
- **Presets** offers Essentials, Compute, Transfers and Processes only. Choose **Reset** for the original six tiles.

**Undo** (`⌘Z`) and **Redo** (`⇧⌘Z`) work across moves, size changes and presets. **Done** (`⌘Return`) applies the layout. **Cancel** or `Esc` discards the draft. MacRes saves the applied layout when you close the window or quit.

With the keyboard, use `←` and `→` to select a tile, hold `Shift` to move it, press `+` or `−` to resize and press `Delete` to hide it. In a custom row, `+` and `−` adjust the chart’s current width by up to 16 points. Press `A` to focus **Add back**, then `Tab` to choose a tile and `Return` to restore it.

The `1`–`6` shortcuts still open CPU, GPU, Memory, Power, Network and Disk I/O in that order, even for hidden tiles. Exported snapshots use the default layout. The browser’s Explore view adapts to its screen. Mirror shows your window.

| [Edit Layout](themes/index.html#studio/edit) | [Rearranged dashboard](themes/index.html#studio/layout) |
| --- | --- |
| [![Drag handles, size selectors and remove buttons in Studio](themes/studio-edit.webp)](themes/studio-edit.webp) | [![Network moved first and enlarged, with Power hidden](themes/studio-layout.webp)](themes/studio-layout.webp) |

## Arrange tiles in Swarm

Select **Swarm** at the top of the window or in the Studio sidebar. Drag a chart onto another to reorder them. Drag a border between charts to resize the pair, or drag the top of the host list to make the graphs taller or shorter. Double-click a divider to reset it. The grid button restores equal chart sizes and keeps your order.

Click **Layout** beside the host count or press `⌘L`. The editor uses the [same controls as This Mac](#arrange-tiles-on-this-mac). Each dashboard keeps its own layout and unfinished edits.

- Swarm starts with four charts above the host list. To show **Processes**, choose it under **Add back** and click **Done**. To hide it again, click **×** in Layout or right-click the card and choose **Hide Processes**.
- Drag the **Processes** title to switch sides. The card spans both rows. Drag its inside edge to resize it, or choose **S**, **M** or **L** in Layout.
- Under **Presets**, choose **Reset** for the four charts, **All tiles** for the charts and Processes, or **Hosts only** for the machine list.

When the card is hidden, `T` opens process trees and `G` opens Tasks in a separate panel. Closing the panel keeps the card hidden.

## Read a chart

Hover over a graph to see the nearest recorded reading. With Glide, the dot follows the curve up and down under the pointer. The readout stays in one place as you move. Click a panel or press a number from `1` to `6`. In the detail view, move or drag across the chart to add a sample column beside the current, minimum, average and peak readings. The time above that column tells you how far back you’re looking. Press `Esc` to return.

Choose **30s**, **1m**, **5m**, **15m**, **30m** or **1h** below the dashboard or inside a panel. Until the range fills up, the footer shows how much history is available. The graph range and Byte’s lookback period are independent.

When sampling pauses, the graph holds its position until a fresh reading arrives. Curves connect the measurements on either side. [Winamp Classic](Themes.md#read-winamp-classic-charts) leaves unmeasured columns dark. Hover over an interval with no data to see **No sample**. Paused time stays out of the averages.

In Winamp Classic, the lit segments in each dashboard column show the time-weighted average. A bright tick marks the highest reading. Point at the tick to inspect a short burst. Detail panels keep curves when several readings overlap.

The number at the top right of the CPU, GPU and Memory tiles is the latest reading. Details such as the clock and temperature sit beside the title. Small tiles leave some out. Point at the title to see them all.

- **CPU** shows a strip of core meters when there’s room. Hover for the load on one core. In the detail view, hover over a core for its active clock when available. E, P and S indicate efficiency, performance and super cores. When the Mac reports temperature, the panel adds a gold graph in degrees Celsius. The two graphs share the sample column. One missed reading leaves the current temperature blank. A second hides the temperature graph.
- **GPU** shows graphics activity, clocks and memory. GPU memory comes from the same unified RAM as app memory. The panel separates GPU device load from time spent in active frequency states.
- **Memory** shows pressure, wired and compressed memory, and swap.
- **Power** shows available meters, fans and battery readings. The label beside the main number shows its scope. Fanless Macs have no fan reading.
- **Network** separates downloads and uploads by interface. **Disk I/O** separates reads and writes by physical drive. Their graphs put the two directions on opposite sides of the center line.

![MacRes CPU panel with a one-minute load chart, temperature and activity for individual cores](CPU.png)

*The CPU example uses simulated activity on a ten-core chip.*

![MacRes GPU panel showing the renderer, tiler, active state, device load and unified memory](GPU.png)

*The GPU example shows simulated device use and memory allocation.*

MacRes reads available Apple silicon sensors automatically. Some Mac and macOS combinations expose fewer sensors. A dash means a reading is unavailable, and zero means the counter reported no activity at the displayed precision. The [measurement notes](Measurements.md) explain how MacRes chooses a meter and what it can display when sensors are unavailable.

Click a chart and choose **Top processes** to close it and rank this Mac’s processes by that resource. Disk uses reads or writes, whichever is higher at that moment.

### Inspect a burst

On a mostly quiet CPU, GPU, network or disk graph, MacRes marks one exceptional reading. Hover over the square or its label. With [Advisor](#ask-byte) on, Byte shows how far it rose above the quiet level. A local observation can include a busy process sampled at that moment. A transfer can show the estimated bytes in the interval. On a remote or combined chart, Byte sticks to that chart’s measurements. Move away to return to your conversation.

![Four labeled peaks with Byte explaining the CPU reading](Bursts.png)

*In this simulated example, CPU reached 83% while Prism was busy. Other processes also contribute to the total.*

## Find a process

The **Processes**, **Containers** and **Swarm** tabs stay in the same order. Select one to change lists. The top **This Mac / Swarm** switch changes which machines the charts cover.

On **This Mac**, the **Processes** toolbar always offers four views. **Process** lists individual processes or app groups. **Tree** shows what launched them. **Usage** compares apps and agents. **Tasks** shows the work those agents are doing. Select any view directly. Use **More** for grouping, filtering by agent tools, freezing a view and opening or closing branches.

![The four views in the Processes toolbar with Tasks selected](ProcessViews.png)

Use `⌘F` or `/`. Search by name or PID, or combine conditions with spaces. Every condition must match. Click a heading to sort, then click again to reverse. A row opens its details. The arrow keys and Return work too.

| Search | Matches |
| --- | --- |
| `cpu>2 ram>1g` | Over 2% of total CPU and 1 GiB of memory |
| `time>1h` | Over an hour of cumulative CPU time |
| `net>200k` | Over 200 KiB/s of combined network activity |
| `write>1m threads>=4` | Over 1 MiB/s written and at least four threads |
| `gpu>5 gpuw>0.1` | GPU queue use above 5% and estimated GPU power above 0.1 W |

Choose **More → Group apps** or press `G` in **Process** to group each app with its helpers. The **Codex** row includes its renderers, CLI, code host and commands launched by Codex. Other Terminal sessions and the main ChatGPT process stay separate. Click a group and choose **Show processes** to follow the individual processes as they start and stop. Clear the filter with **Esc**. Press `G` again to switch grouping.

Use `app:Codex` to match the exact group. For names with spaces, put the app first and quote it, as in `app:"Visual Studio Code" ram>100m`. You can also search by helper name or PID in the grouped view. Resource conditions apply to the totals in the displayed row.

Press `W` to cycle the estimated power column. CPU percentages use total machine capacity. On a ten-core Mac, one completely busy core accounts for 10%. GPU clients can overlap, and process percentages can differ from the device total. macOS may restrict counters for protected tasks.

### End a process

Click a process to open **Process Details** and choose **End process**. MacRes asks you to confirm before it does anything.

- **End** asks an app to quit so it can offer to save your work. If macOS can’t send the request, MacRes shows an error and leaves the app running. Other processes receive a request to stop, which they can ignore.
- **Force end** stops the process at once. Unsaved work is lost.

MacRes uses your current permissions. If a process requires administrator approval, use Activity Monitor. To end one process in a group, press `G` to list them separately first. **End process** is available only on this Mac.

### See what uses CPU and memory

On **This Mac**, choose **Usage** in **Processes**. In **Swarm**, first [add the Processes card](#arrange-tiles-in-swarm), then choose **Usage**. Switch between the dashboards to compare the same view at both scales.

The Swarm card keeps **Usage** and **Tasks** side by side. Choose **Usage** to see which apps and agents are busy, or **Tasks** to see what they are doing. **More** opens the choices for **Process trees** and **Top processes**. The expand icon stays at the far right.

![A synthetic Swarm with one Claude run using 17.06 CPU cores across two hosts](SwarmUsage.png)

The summary normally shows the five largest groups and combines smaller groups under **Other**. **Top usage** ranks each group by its larger share of measured CPU or RAM. The order changes gradually while the numbers and bars show current readings. Click **CPU cores** or **RAM** to sort by that reading alone. Open a row to see the work on each machine. Click **Other** for the full list.

Workers reporting the same agent and session appear together across machines. Elsewhere, Usage groups related processes by app or tool name and collects local system services under **macOS services**. Two programs with the same name can share a row even if they belong to independent jobs. Choose **Tasks** for a breakdown by assignment and **Tree** for individual launchers.

Only live, contributing hosts count toward the totals. The bars show shares of the measured processes in view. Summed process memory can count shared pages more than once.

### Graph a group

In **Usage**, click an app or agent. The graphs below the list follow that group across its machines. A small panel opens a larger window for the breakdown. In this simulated example, Claude and its workers use **17.06 cores** and **24.86 GiB** in total.

![Resource history for a Claude group running on This Mac and a GPU worker](GroupHistory.png)

Click **Load training data** on **GPU worker** to [graph just that activity on that machine](GroupActivity.png). The highlighted row accounts for **16.78 cores** and **24.56 GiB**. Click it again, **Group total** or **Back** to restore the group.

Hover over any graph to compare all readings at the same moment. Choose **More → Freeze** in the Mac toolbar or **Freeze** in the detail window to hold the view. MacRes keeps up to five minutes of samples in memory while monitoring the view. A newly tracked group starts with its first reading. A gap means no measurement.

**Mac I/O** adds reads and writes. **Mac power** estimates power from CPU and GPU activity. Both cover only the selected processes on **This Mac** and appear when counters are available. Select a remote activity to see its CPU and RAM alone.

For a local app and its helpers, open **Processes**, press `G` and click the app to see the same graphs in **Group Details**.

### Follow a process tree

Choose **Tree** in Processes or press `T`. The charts stay in place. **Process** restores your list, filter and grouping. Press `F` to make the table larger. **Show tree** in a process inspector opens that branch. Use **More → Agent tools** to find known launchers such as Claude or Codex with their parents and children. Open **Tasks** to summarize their work.

Click the small plus or minus to open or close a branch. Click a process name to focus its ancestry and children. **Back** or `Esc` restores the previous view. Search by name, PID or activity such as `Build`. Paths to matches stay open. Choose **More → Expand all** or **More → Collapse all** to change every branch.

A branch includes its own usage and the usage of all visible and folded descendants. A PID identifies a process on one host at a particular start time. A detached child can lose its parent, and several logical agents inside one process share one set of measurements.

## Containers

Press `C` to switch between Processes and Containers or `⌘8` to open Containers directly. MacRes looks for a running local Docker engine using the usual sockets for OrbStack, Docker Desktop and Colima’s default profile. No Docker CLI is required.

MacRes only reads data from existing local sockets. It sends no commands to start, stop or change engines or containers. The engine decides whether a request wakes its virtual machine. See [Docker Desktop Resource Saver](https://docs.docker.com/desktop/use-desktop/resource-saver/) for details. Switch back to Processes to stop polling.

Use `⌘F` or `/` to filter by container name, image, engine or the beginning of an ID. Click a heading to sort within each engine. Hover over a row for its full ID, memory limit and available counters. Use the arrow keys and Return to keep its details open. Press `F` to expand the list. The process filter and sort order are preserved when you switch back.

CPU uses **100% per virtual CPU**. A container using two cores can show 200%. Memory excludes inactive file cache when the engine reports it. Disk columns show block reads and writes per second. **PIDs** counts tasks, which can include threads. CPU and disk rates need two samples. A dash marks an unavailable or warming counter. If only some containers return stats, the engine heading shows how many were measured.

![MacRes showing five example containers in OrbStack and Byte identifying the CPU leader](Containers.png)

*This example uses simulated container names and readings.*

Keep the view open and try `Container CPU`, `OrbStack RAM` or `Docker disk writes` in Byte. Byte uses the latest snapshot, with a separate answer for each engine. Pausing freezes it. Leaving the view clears it. See [container data and limits](Measurements.md#containers).

## Swarm

Select **Swarm** at the top of the window to see combined CPU, memory, disk I/O and network activity above the host list. Select **This Mac** to return to the local dashboard.

To see the five busiest processes, [add the Processes card](#arrange-tiles-in-swarm). Each row shows the host, PID, share of Swarm CPU and memory. Select a process to inspect its host.

With **Advisor** on, your guide switches to the combined readings with the dashboard. Choose **Hosts** to check coverage or **Changes** to compare recent activity. Select a reading below the guide to see spare CPU capacity, available memory, transfer rates or the top sampled process. Amber counts flag incomplete coverage. The guide waits for comparable readings before describing changes. Switching back restores the conversation for This Mac.

![Combined readings and five top processes above the host list](SwarmOverview.png)

*This example shows the optional Processes card. The Swarm screenshots use simulated machines and readings.*

To compare machines while keeping the local charts, press `⌘K` or `M` from Processes. The **Swarm** button beside **Containers** opens the same list. The first row always shows This Mac. Use `⌘F` to filter remote rows, click a heading to sort or press `F` for a larger list. The list shows the processor under each name once the sampler identifies it. Hover for status and freshness.

![List of hosts with per-machine CPU, memory, disk and network activity](Swarm.png)

### Tasks across machines

Press `G` on the Swarm dashboard to open **Tasks**. If you’ve [added the Processes card](#arrange-tiles-in-swarm), you can also choose **Tasks** next to **Usage**. The busiest tasks appear first. Each row names the work, the agent and the machines involved. The totals at the bottom cover the listed tasks. Click **CPU cores** or **RAM** to change the order.

![A synthetic Swarm dashboard showing three tasks with their CPU and RAM totals](SwarmTasks.png)

Click **Load training data** in this example. The GPU worker uses 16.78 cores and This Mac uses 0.15. Click a machine under the task to graph its contribution. Click it again for the whole task. The green bars beside the machine names show each machine’s share of this task’s measured CPU. In the full table, bars beneath the numbers compare a task with the displayed total. Filter by task, activity, agent, session or host.

![The two simulated machines contributing to one task](TaskBreakdown.png)

**Reported** means the launcher supplied the task name through the [agent board](CLI.md#link-an-ssh-job) or a [fleet report](CLI.md#report-worker-processes). **Inferred** means MacRes recognized a tool or command hint. A bare interpreter can appear as **Python job** with **Unknown purpose**. Grouping runs locally in Rust and needs no model login. MacRes does not send process data to an AI service.

**Shared overhead** covers a launcher or shell that supports several assignments. **Other agent use** combines assistants and helpers with no clear assignment. Both contribute to the totals and stay out of the task count. Open **Process trees** for individual helpers and idle SSH connections.

The totals cover active, measured work. A core is one logical CPU at full load. `~` marks incomplete readings and `—` means no measurement. [Measurement details](Measurements.md#processes) explain memory limitations.

Open **Task report** to [compare the personal Swarm with one machine](SwarmAnalytics.md#report-on-tasks). The report separates overhead from task totals. **Freeze** holds the readings while you compare machines. **Copy text** exports all tasks in the selected scope.

### Trace a run between machines

Choose **Run tree** on an expanded task to see the underlying run. Its total can be higher because it includes the launcher and its other tasks. Choose **Back** or press `Esc` to restore the breakdown. On the Swarm dashboard, choose **More → Process trees**. **Top 5** shows paths to the five CPU leaders. **Groups** shows the global tree. Use **Trees** above the host list for the full browser, or **Process tree** in one machine’s details.

![A compact Swarm tree tracing Claude through SSH to Python workers on a second machine](SwarmGroups.png)

Choose **More → By launcher** in the full tree to see each process alongside its host. In this simulated fleet, follow the coordinator’s `ssh` to `sshd-session` on the GPU worker. Folding `ssh` hides that branch and keeps the total. The dashboard tree shows a share of Swarm CPU. The full grouped tree shows branch cores and RAM, and the CPU column for a process is relative to its own host.

![A simulated agent dispatch from a coordinator through SSH to a remote Python job](ProcessTrees.png)

A shared agent and session put reported branches together. **Linked** means the agent supplied a matching SSH label. **Inferred** marks one possible hop when a reported run contains one unambiguous client and server branch. With several candidates the branches stay side by side. An unreported SSH session stays separate. Identical process names and PIDs on other machines never establish a link. Use a unique session per run.

These desktop views pause the whole [browser viewer](Viewer.md), including Explore. Opening them requests the current tree over the existing sampler connection. The tree itself is held in memory. The [recording setting](#connections-and-recording) still controls sampled leader history.

### Monitor a fleet

Choose **Swarm → Fleets** to see separate groups reported by agents. The **Fleets** button appears within a few seconds of the first report and stays hidden while there are none. **Personal** opens the combined dashboard for This Mac and saved SSH hosts. Select a fleet on the left to inspect its latest report. The most recently updated fleet opens first. Switch between fleets without changing your saved hosts.

![Three simulated fleets and a 20-worker Spot run with progress, status and measurement coverage](Fleets.png)

*In this simulation, 15 workers last reported running. One report expired, so 14 workers contribute CPU and memory.*

Click **Stale** to find overdue workers, or choose a state and sort by **Age**, **Progress**, **CPU** or **Memory**. The sheet checks for updates every two seconds. A dash means a reading is unavailable. A stale row keeps its last state and measurements for reference. Only fresh running workers contribute to totals. A stale worker may still be running.

Choose **Tasks** on a fleet that [reports worker processes](CLI.md#report-worker-processes). The same summary and tree controls work inside the selected fleet. Only fresh running workers contribute to task costs. **Workers** restores the worker list. State filters stay in place when their counts change. Choose **All** to clear a filter.

Ask the agent supervising your launcher to [publish a snapshot](CLI.md#monitor-a-fleet) on each successful status check. MacRes keeps the latest report until the agent replaces or forgets it. These workers stay out of personal charts, history, Byte, job placement and the browser viewer. Opening Fleets pauses viewer sharing.

### Replay saved activity

Click **Report** in Swarm or press `⌘R`. Compare a shared point in time across hosts, replay the last hour, day or week, jump to a CPU change or disk peak, and see which machines had room for a job. **Agents** opens the local board of reported jobs, with the agent, session, task, reason and optional PID. See [the illustrated report and agent guide](SwarmAnalytics.md).

### Add a host

The [CLI](CLI.md#manage-saved-hosts) also lets local agents list, add or remove saved SSH hosts. It supports a dry run before changing the list. The running app picks up edits automatically.

MacRes can follow up to 12 saved destinations over SSH. Use a machine you control or have permission to monitor. Choose **Add Host** in the list or **Settings → Swarm**.

1. Check access in Terminal using a trusted key or SSH agent. For example, run `ssh alex@studio.local`. Confirm the host fingerprint independently before trusting a new key, then type `exit`. A password-only account will not work.
2. Choose **Mac or Linux** or **Windows via WSL**. Enter the same SSH destination, such as `alex@studio.local`, `studio`, an IPv4 or an IPv6 address. Use a trusted [SSH configuration](https://man.openbsd.org/ssh_config) alias for a custom port or identity. A display name makes reports easier to read.
3. Click **Add & connect**. Approve the key request if your SSH agent asks. For a nearby machine, macOS may also ask for [local network access](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy). Check **System Settings → Privacy & Security → Local Network** if necessary.
4. Wait for a baseline and a second measurement. Set **0.5, 1, 2 or 5 seconds** at the top of the window to change the interval for this Mac and every connected host. The top process list refreshes less often to reduce work.

The host list updates together with **This Mac**. A reading that arrives between refreshes appears on the next tick. MacRes keeps the original sample times and shows connection errors immediately.

| Source | What runs on the other machine |
| --- | --- |
| Mac or Linux · macOS | Enable [Remote Login](https://support.apple.com/guide/mac-help/allow-a-remote-computer-to-access-your-mac-mchlp1066/mac) only for the intended account. On macOS 13 or later, SSH transfers a signed sampler to a private temporary folder, checks its digest and signature, runs it as that user and removes it on normal exit. No background service is installed. |
| Mac or Linux · Linux | The SSH session runs `awk` against Linux counters. It needs `/proc`, `awk`, `dd` and `timeout`. Storage and network readings depend on the visible filesystems and devices. For a local OrbStack machine use its existing `machine@orb` SSH destination. |
| Windows via WSL | Use an SSH login to a WSL distribution with [Windows executable support](https://learn.microsoft.com/en-us/windows/wsl/filesystems#run-windows-tools-from-linux), the standard `/mnt/c/Windows/System32` mount, Windows PowerShell and English performance counter names. The session reads the Windows host. Windows SSH and WinRes can stay off. Choosing **Mac or Linux** for the same destination reads the Linux guest. |

A guest already included in a monitored host could inflate CPU and memory totals. MacRes keeps recognized OrbStack guests and a Linux guest paired with the same Windows destination in the list, outside the combined totals. It cannot identify every alias, virtual machine or shared disk. Avoid registering the same host twice.

### Inspect one machine

Click a row for its CPU, memory, disk and network charts, free space on its system volume and up to five CPU leaders. Here the CPU percentages refer to that **machine**. In the combined view they refer to **all contributing hosts**. The first process scan can take two intervals. Missing permissions, short-lived processes and sleeping machines can leave gaps. See [how readings work](Measurements.md#swarm).

![A single host with four charts, five top processes and the optional Containers panel](SwarmMachine.png)

The **Containers** switch in the machine header is off by default and saved independently for each machine. Turn it on to show running containers beside the top processes. Names, CPU and memory stay in the open panel. A container using one CPU core reads 100%. Closing the panel or pausing sampling stops the extra requests. The switch is separate from the local Containers tab. The [CLI](CLI.md#configure-the-running-app) can manage both local and remote detail preferences.

A remote panel uses a separate SSH session and may prompt for approval. It requires the Docker CLI and permission to read a local Docker engine on that host. It asks for [one Docker stats snapshot](https://docs.docker.com/reference/cli/docker/container/stats/) at a time, at most every five seconds. No Docker port needs to be opened. **Windows via WSL** shows the engine available in the WSL distribution, such as an integrated Docker Desktop engine. The host graphs and top processes still describe Windows. The switch grants no container controls, and the history database stores no container list.

Choose **Disconnect** to stop monitoring a host for the session or **Connect** to resume. **Edit** opens the saved list. To forget a host, choose **Remove**, then **Remove Host**. Removing an address leaves its recorded sessions available for reports. Press `Space` to pause all sampling and close SSH connections. Resuming or reopening Swarm may prompt your SSH agent again.

### Connections and recording

Open **Settings → History** in any theme, or choose **History** in the Studio sidebar. Closing History returns you to Settings or the dashboard, whichever you came from. Both routes offer the same two controls.

- **Monitor saved hosts** defaults to **Only in Swarm**. Closing the Swarm view ends its connections. Choose **While MacRes is open** to start SSH automatically and continue in other views, including when the app is hidden. The Mac must stay awake.
- **Record on this Mac** defaults to **Load only**. Choose **Load + processes** to save sampled top process names for seven days. **Off** stops new recording. Existing records remain until their retention period expires or you choose **Clear history → Delete all**. The [CLI guide](CLI.md) explains what is stored and how to query it.

Destinations and labels are in `~/Library/Application Support/MacRes/swarm.json`. The app does not save passwords or SSH keys. Give hosts neutral labels if you plan to share output. The archive can include hostnames or IP addresses when labels are blank. Snapshots skip saved hosts, SSH and recording.

### If a host has no readings

| Status | What to do |
| --- | --- |
| Connecting or Sampling | Allow time for your agent and the first two readings. |
| Delayed or Offline | Check sleep, DNS, network or VPN, and Local Network permission. Temporary connection failures retry with increasing delays, up to one minute. |
| Slow link | Several intervals were missed in a row. Check the connection and choose **Retry**. |
| SSH refused or No address | Check the SSH service and destination in Terminal. |
| Verify key or Key changed | Confirm the host’s identity with its owner before updating trust in Terminal. |
| Key locked, Login failed or No response | Check the account and SSH agent, then choose **Retry**. |
| Unsupported or Unreadable | Check the source choice and requirements above. A restricted shell or a policy blocking temporary executables may prevent collection. |

## Ask Byte

**Advisor is off by default**, including on upgrades from versions that only saved panel visibility. Open **Settings** with `⌘,` and turn on **Advisor** to start local analysis and App Patterns. On a wide dashboard the guide opens alongside the charts. In a compact window, press `B` to open it.

Press `B` or click the guide’s name to show or hide the panel. Analysis continues while the panel is hidden. Turning **Advisor** off in Settings stops its analysis and clears its journal, app patterns and questions. Charts, recording, saved History and Swarm reports keep working. Switching themes preserves both settings.

Mica is the guide for macOS, the default theme. The [other themes](Themes.md) pair Night Pixel with Byte, Expanse with Vega, Winamp Classic with Riff and Studio with Quill. The examples below work with every guide. The overview button reads **Recap**, **Briefing**, **Replay**, **Summary** or **Overview** depending on the guide.

Press `⌘B` to ask a question. Try “What happened in the last 30 minutes?”, “Who was writing to disk?”, “RAM change”, “Energy 1h” or “GPU temperature”. Click **Summary** (**Recap** in Night Pixel), **I/O bursts**, **Top apps**, a highlighted event or a summary reading for more detail. Type `help` for examples.

Click the arrow beside a highlight or pattern to open that process. If several processes share the name, or it has closed, Processes opens filtered to it. Byte can’t look up a clock time or day such as “at 3pm” or “this morning”. Ask about a recent interval or press `⌘R` for older activity.

In **Usage**, **Tasks** or **Tree**, try **Task CPU** or **Task RAM**. Click a machine in **By host** for its largest task. On **This Mac**, choose **By agent**. [See example task questions](SwarmAnalytics.md#ask-byte).

In the combined **Swarm** dashboard, try **Last hour**, **CPU jumps**, **Fit 4 agents** or type `CPU for Python now`, `Who started Python?`, `Who started Python on Studio?`, `disk peak` or `efficiency 7d`. Byte uses live CPU leaders for current process questions, the local agent board for declarations and the SQLite archive for history. [See how Byte interprets the evidence](SwarmAnalytics.md#ask-byte).

On **This Mac**, Byte uses the selected **15 minutes**, **30 minutes** or **1 hour** of local activity. The coverage line shows the observed duration. Local coverage begins when you enable Advisor or open MacRes with it enabled. Averages, traffic and energy use elapsed time and exclude pauses and long gaps. **Top apps** counts how long a process led the CPU or GPU readings. That can differ from its total CPU time. A process leading during a spike is a useful place to investigate.

Byte uses local rules without an account or network service. Byte’s journal and questions stay in memory and disappear on exit. The [SQLite archive](CLI.md) persists separately from that journal. A disk leader’s total counts only the intervals it led. An asterisk marks incomplete coverage.

Click the portrait during automatic observations or ask “Who are you?” for an introduction. A click during a selected answer keeps that topic open. Click the bubble to return to automatic observations. Turn the guide’s **reactions** off in Settings if you prefer a still portrait.

### App patterns

With **Advisor** on, press `⌘9` or open **App Patterns** in Byte. Choose **15 min**, **30 min** or **1 hour**. Click a row to see what changed for that process and its PID. Click the tab again to cycle through findings. **Highlights** returns to the whole Mac. Individual process details also show a pattern when one is available.

| Ask Byte | What Byte looks for |
| --- | --- |
| `Which apps are growing?` | A steady rise in CPU or memory use across at least three minutes |
| `CPU bursts 30m` | Repeated spikes separated by quieter periods |
| `Who is using a lot of RAM?` | High recent memory use |
| `Sustained GPU load` | GPU queue activity over at least a minute |
| `Heavy disk writes` or `Bandwidth hogs` | Measured writes or combined network traffic |
| `CPU for Final Cut Pro` or `PID 1234` | Patterns for a named executable or one process instance |

Use the name from Processes. Names with spaces work. Add a PID to distinguish helpers with the same name. A specific question can find results beyond the short list. Repeat a question to cycle through matches. The selected finding follows its process when rankings change. Rising RAM use can reflect a cache or a larger workload. It does not prove a memory leak.

Byte checks about every ten seconds. Some findings can appear after 15–30 seconds. Sustained activity and bursts need at least a minute. A pause breaks a trend. The overview shows up to twelve findings across different apps and metrics. **Partial list** means the 2,048-process tracking limit was reached during the selected window. [How Byte detects patterns](Sources.md#app-patterns).

## Controls

| Key | Action |
| --- | --- |
| Space or Command-P | Pause or resume sampling |
| 1–6 or Command-1–6 | CPU, GPU, memory, power, network or disk |
| Command-0 / Command-7 | Dashboard / full process list |
| Command-L | Edit the current dashboard on [This Mac](#arrange-tiles-on-this-mac) or [Swarm](#arrange-tiles-in-swarm) |
| C / Command-8 | Toggle Containers / open Containers |
| M / Command-K | Toggle Swarm / open Swarm |
| Command-R | Open the Swarm report |
| Command-9 | Open App Patterns when Advisor is on |
| B / Command-B | Show or hide the guide / ask a question when Advisor is on |
| Control-B | Hide or show the sidebar in Studio and themes based on it |
| F / G | Toggle full list / group by application in Processes |
| T | Open Tree from the Mac process views, return to Process from Tree, or toggle trees on the Swarm dashboard |
| G in Swarm | Open Tasks in the Processes card or a separate panel, or toggle launcher grouping in a tree |
| S / R | Cycle sort key / reverse order in the process, container or host list |
| W | Cycle estimated CPU, GPU and combined watts in Process |
| Up, Down, Return | Select a process, container or host and inspect it |
| / or Command-F | Filter the active list |
| P / Control-Command-F | Always on top / full screen |
| Command-comma or F1 | Settings, shortcuts and license notices |
| Escape | Close a panel, clear a search or leave the full list |
| Command-W / Command-Q | Hide the window and keep monitoring / quit |

## Settings

In **MacRes 0.6.2** or later, press `⌘,` or `F1` and choose a portrait under **Theme** to change the dashboard and its companion. macOS is the default. You can [compare all five designs](Themes.md), [create your own pack](Themes.md#extend-the-collection) or [use the local theme skill](Themes.md#install-the-local-theme-skill). When local packs are available, choose **Local** above the portraits. Select a theme again to reload edits. Switching themes preserves your tile layout, graph range, filter, pause state and conversation.

Use the interval menu in the toolbar to sample all hosts every 0.5, 1, 2 or 5 seconds. Use the pin button or press `P` to keep MacRes on top. For the keyboard reference, open **Settings → Shortcuts**.

Under **Settings → Chart motion**, choose **Off** for regular updates at the selected interval, **Smooth** for a brief slide with each reading or **Glide** for continuous scrolling. With Glide, the dashboard keeps scrolling behind open panels, even when a report is frozen. Smooth and Glide animate the bars while numbers show the latest reading immediately. Both respect Reduce Motion in macOS. Glide is the default. Earlier **On** and **System** choices carry over as **Smooth**.

When **Advisor** is on, the **reactions** setting takes the guide’s name. It controls the portrait independently of the charts and follows Reduce Motion when set to **System**.

MacRes keeps sampling in the background while the computer is awake. Pause to stop sampling, the network helper and any Swarm connections. On resume, a fresh pair of samples supplies the first rates.

From 0.6.1, closing the window hides MacRes. Sampling, recording and viewer sharing continue. Click its Dock icon to return, or press `⌘Q` to quit. In earlier versions, closing the window quits.

MacRes saves preferences when you close the window or quit, in `~/Library/Application Support/MacRes/preferences.ini`. Recording, background SSH choices and the viewer’s port and hostname save immediately when applied. The [History controls](#connections-and-recording) apply independently of the visible graph window.

## View on a phone or computer

Open **Settings → Viewer** and choose **Enable**, then **Copy link**. Close Settings to share the dashboard. The browser opens in **Explore**. Choose This Mac or Swarm, inspect a host, expand a chart and slide along it to inspect a reading. With Advisor on, the guide adds context. Browser navigation stays on that device. **Mirror** shows the rendered Mac window, including visible names, searches and Byte messages. App settings and machine controls stay on the Mac.

The viewer binds to this Mac only, starts off every launch and issues a fresh private link each time it starts. To read it on another device, use a private connection. See [Viewer](Viewer.md) for SSH, Tailscale Serve, a private HTTPS proxy and local CLI controls.

## Launch options

To start an installed copy from Terminal, use its executable directly.

```sh
app=/Applications/MacRes.app/Contents/MacOS/MacRes
"$app" --view processes --size 1440x850
"$app" --theme expanse --view byte
"$app" --still --counters-only
"$app" --snapshot "$HOME/Desktop/MacRes.png" --private --after 30
```

Adjust the path if you installed the app in your own Applications folder. For a local build, set `app=dist/MacRes.app/Contents/MacOS/MacRes`.

- `--view` accepts `dashboard`, `byte`, `patterns`, `processes`, `groups`, `tree`, `tasks`, `usage`, `containers`, `swarm`, `swarm-overview`, `swarm-tree`, `swarm-groups`, `swarm-tasks`, `swarm-usage`, `swarm-byte`, `swarm-settings`, `history`, `report`, `agents`, `fleets`, `fleet-tree`, `fleet-launchers`, `fleet-tasks`, `cpu`, `gpu`, `memory`, `power`, `network`, `disk`, `settings` and `licenses`.
- `--theme` accepts `night`, `expanse`, `winamp`, `macos`, `studio` and installed local IDs from `macres theme list`. It previews the theme for this launch. To save one, use Settings in a normal session or [`macres theme set`](CLI.md#choose-a-theme). Snapshots ignore saved preferences and default to macOS.
- `--view byte`, `--view patterns` and `--view swarm-byte` explicitly enable Advisor for that launch only. Your saved Advisor setting stays unchanged.
- `--view groups` opens the dashboard with application grouping on for this launch.
- `--size WIDTHxHEIGHT` uses logical points. PNGs use the display’s backing resolution.
- `--still` starts with chart motion and guide reactions off. `--counters-only` skips optional Apple silicon sensors for that session.
- `--snapshot PATH` saves a PNG and closes the window. Snapshots always skip history recording, saved Swarm hosts and SSH connections, even without `--private`. Explicit `--view report`, `--view agents` and fleet snapshots (including `fleet-tasks`, `fleet-tree` and `fleet-launchers`) read the selected local data and omit the dashboard. Process and task snapshots skip the personal agent board. Use `--private` to hide identifying labels, processes and job details. `--after` accepts 1–900 seconds and defaults to 10. Choose an existing folder you can write to. If macOS asks for access to an external drive, you can save the snapshot in your home folder instead.
- `--private` masks app and process names, PIDs, fleet names and worker identities, container and engine identifiers, image names, status messages and selected hardware labels in snapshots. It preserves group counts and totals and omits App Patterns. Inspect the image before sharing. Capacities, uptime, CPU layout and activity can still be visible.
