# MacRes

[![macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml/badge.svg?branch=main)](https://github.com/kireal/macres/actions/workflows/macos.yml)

A resource monitor for **Apple silicon Macs**, written in Rust and rendered with Metal. Watch CPU, GPU, memory, power, network and disk activity, then ask your companion what happened while you were away. Start with Byte in a pixel-art city or [choose another theme](docs/Themes.md).

**[Download MacRes for Apple silicon](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)** · [Portable ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip) · [Releases and checksums](https://github.com/kireal/macres/releases/latest)

## Install

Open the disk image and drag **MacRes** to **Applications**, or use the [Homebrew tap](https://github.com/kireal/homebrew-tap).

```sh
brew install --cask kireal/tap/macres
```

Requires an M-series Mac with macOS 13 or later. Tested on an M4 running macOS 15.8.3. The app is ad hoc signed and has no Apple notarization. [Check your download](docs/Guide.md#check-your-download) or [upgrade with Homebrew](docs/Guide.md#homebrew).

This page follows `main`. **Theme selection requires MacRes 0.6.2 or later.** Process trees, Usage, Tasks and Fleets require 0.6.0 or later. Check the [latest release](https://github.com/kireal/macres/releases/latest) for the version in the download. In Finder, select MacRes and press `⌘I` to check your installed version.

**[Software updates](docs/Guide.md#software-updates)** start with the first release after 0.6.2. Install that release once using the disk image, ZIP or Homebrew. MacRes then checks daily and asks before downloading. Choose **Settings → Software updates** for automatic installation or manual checks.

![MacRes dashboard with six live charts, a sortable process list and Byte explaining a rise in one app’s memory use](docs/MacRes.png)

*MacRes showing 30 minutes of simulated activity. The readings, process names and icons are examples.*

## Try it

- **[Choose a theme](docs/Themes.md).** The default theme is macOS. Its guide is Mica when Advisor is on. Press `⌘,` and select a portrait under **Theme** to try Night Pixel with Byte, Expanse with Vega, [Winamp Classic](docs/Themes.md#read-winamp-classic-charts) with Riff or [Studio](docs/Themes.md#studio-and-quill) with Quill. You can also run `macres theme set studio` or use the bundled [theme skill](docs/Themes.md#install-the-local-theme-skill).
- **[Make your own theme](docs/Themes.md#extend-the-collection).** Each [preset](themes/) is a JSON file with PNGs. Run `macres theme new harbor --base studio`, edit the copy and apply it with `macres theme set harbor`. The skill can create one for you. [Try Aurora with Lumi](docs/Themes.md#try-aurora).
- **[Arrange the dashboard](docs/Guide.md#arrange-tiles-on-this-mac).** Press `⌘L` or click **Layout**. Drag, resize, hide or restore tiles and choose **Done**. [Swarm](docs/Guide.md#arrange-tiles-in-swarm) has its own layout. It starts with four charts and the host list. Choose **Add back → Processes** to see the process card.
- **Inspect a chart.** Hover to read a sample in a fixed spot. Click a panel to compare that sample with the current, minimum, average and peak readings. Choose a range from 30 seconds to one hour.
- **Check individual cores.** Hover over a meter above Power for one core’s load. Press `1` to compare CPU load with temperature and see clocks for each core. Press `2` for GPU activity and unified memory.
- **Find a process.** Press `⌘F`, type `cpu>2 ram>1g` and click a heading to sort. Press `G` to group apps with their helpers. Open a group and choose **Show processes** to inspect its members. Press `W` to compare CPU, GPU and combined power estimates.
- **Switch lists.** Processes, Containers and Swarm stay in the same place as you switch tabs. Press `C` for a read-only view of [local Docker engines](docs/Guide.md#containers), including OrbStack, Docker Desktop and Colima. Filter by name, image, engine or ID.
- **Compare hosts.** Press `⌘K` for [Swarm](docs/Guide.md#swarm) and choose **Add Host**. Use an existing SSH connection to monitor a Mac, a Linux machine or the Windows host behind WSL. Select a machine to see its four charts and top processes. Turn on **Containers** per machine to see its running containers while the detail stays open.
- **See the whole Swarm.** Switch from **This Mac** to **Swarm** at the top for combined CPU, memory, network and disk I/O, with the busiest processes across hosts. Ask Byte about capacity, coverage and changes.
- **[Graph a group](docs/Guide.md#graph-a-group).** In **Usage**, click an app or agent for its CPU and RAM history. Click an activity to isolate its work on one machine. Local processes can also show disk I/O and estimated power.
- **See what an agent launched.** On the Swarm dashboard, choose [Tasks](docs/Guide.md#tasks-across-machines). Each row shows where the work runs and how many CPU cores and how much RAM it uses. Click a task for the split by machine. Choose **Run tree** to trace a reported SSH handoff.
- **Find the busiest task.** Ask Byte “Which task uses the most RAM?” Open [Report → Tasks now](docs/SwarmAnalytics.md#report-on-tasks) to compare machines and copy a snapshot of one machine or the personal Swarm.
- **Monitor separate fleets.** Watch workers from a launcher such as an AWS Spot job in **Swarm → Fleets**, which appears after the first report. An agent [reports the latest roster](docs/CLI.md#monitor-a-fleet) without adding SSH hosts or changing personal capacity. Check for `swarm sync` in `macres swarm --help` to confirm your build supports it.
- **Replay Swarm history.** Press `⌘R` for the [Swarm report](docs/SwarmAnalytics.md). Compare host timelines, sampled apps and workload fit over the last hour, day or week. Open **Swarm → Agents** to see who reported each job and why.
- **Inspect a burst.** Hover over the labeled point on a quiet CPU, GPU, network or disk chart. Byte compares the burst with the quiet level and can identify a local process that was busy at the same time.
- **Ask Byte.** Turn on [Settings → Advisor](docs/Guide.md#ask-byte) to start local analysis. It’s off by default. Press `B` to show or hide the guide, or `⌘B` to ask “What happened in the last 30 minutes?” or “Which apps are growing?” Open [App Patterns](docs/Guide.md#app-patterns) with `⌘9` for rising RAM use, repeated bursts and sustained load. Try `CPU for Final Cut Pro` or `PID 1234`. On This Mac, Byte uses up to one hour of readings collected while Advisor is on. In Swarm, try `recap 30m` or `efficiency 7d` against the archive.
- **Say hello.** Click the portrait during automatic updates or ask “Who are you?” with `⌘B`. Click the speech bubble to return to automatic updates.
- **Tune the display.** Press `⌘,` to set the sampling interval, chart motion and companion reactions independently. Press `Space` to pause.

Temperature, fan and power readings depend on your Mac. Press `4` to see the power source. **SMC** identifies the system meter. **CPU + GPU** covers only those two components. Process watts are estimates. A dash marks a missing reading or a counter that needs another sample.

[User guide](docs/Guide.md) · [Theme guide](docs/Themes.md) · [Compare themes offline](docs/themes/index.html) · [Shortcuts](docs/Guide.md#controls) · [Process filters](docs/Guide.md#find-a-process) · [How readings work](docs/Measurements.md)

## Query recent and past load

![Swarm dashboard showing capacity, I/O, the busiest processes and four hosts](docs/SwarmOverview.png)

*Simulated readings for a Mac, a Linux server, another Mac and a Windows PC.*

Launch MacRes to start recording. Homebrew links the `macres` command. For a manual install, see the [CLI guide](docs/CLI.md).

```sh
macres swarm load --since 15m --json
macres swarm place --cores 4 --ram-gib 8 --disk-gib 20 --since 10m
macres swarm resolve --cores 2 --ram-gib 10 --duration 20h --json
macres swarm board --private
macres swarm explain --since 15m
macres swarm top --since 60m
macres swarm report --since 7d --by day
```

Use [the agent board](docs/CLI.md#agent-board) to see who started a job, on which host and why. [Install the MacRes skill](docs/CLI.md#use-the-skill-across-projects) to give Codex, Claude Code or Antigravity CLI the same reporting instructions across projects.

**Settings → History** controls the local SQLite archive. By default MacRes saves resource totals, leaves process recording off and connects to saved machines only in Swarm. Choose **Load + processes** for seven days of sampled leaders. Turn on **While MacRes is open** to keep monitoring in other views. History queries work with the app closed. Use `macres swarm hosts` to see saved destinations. The [CLI guide](docs/CLI.md) and [agent skill](.agents/skills/macres/SKILL.md) cover checking capacity, managing hosts and configuring the live dashboard. Try `macres settings status --json` or preview a change with `macres settings configure --interval-ms 5000 --dry-run`.

## View from another device

Open **Settings → Viewer** or run `macres viewer enable --port 8787 --local-only` on the Mac. Copy the private link in Settings or run `macres viewer copy-link`. Browse hosts, switch tabs, expand graphs and slide across readings in **Explore**. Byte explains the selected moment. **Mirror** shows the exact Mac window. Both modes are read-only. **Disable** or `macres viewer disable` revokes the link.

The viewer starts off each launch and listens only on this Mac. For a phone, tablet or second computer, see the [private connection guide](docs/Viewer.md) for SSH, Tailscale Serve and your own private HTTPS proxy.

## Build or contribute

Use an arm64 shell, the Xcode Command Line Tools and stable Rust with rustfmt and Clippy. From the repository root, run the following.

```sh
./build.sh --check
./scripts/smoke.sh
open dist/MacRes.app
```

Add `--dmg` to the build command to make the disk image with [uv](https://docs.astral.sh/uv/). [macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml) uploads a disk image for pushes to `main`. Pull requests include the [test packages and checksums](CONTRIBUTING.md#releases) in **release-files**.

[Contributing](CONTRIBUTING.md) · [Implementation and benchmarks](docs/Sources.md) · [Report an issue](https://github.com/kireal/macres/issues)

MacRes brings [WinRes](https://github.com/kireal/winres) to macOS and includes a [modified macmon library](vendor/macmon/README.md). Released under the [MIT license](LICENSE). Fonts and dependencies retain their [own licenses](THIRD-PARTY.txt).
