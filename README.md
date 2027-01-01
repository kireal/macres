# MacRes

[![macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml/badge.svg?branch=main)](https://github.com/kireal/macres/actions/workflows/macos.yml)

MacRes is a resource monitor for **Apple silicon Macs**, written in Rust. Track CPU, GPU, memory, power, network and disk activity. Find the process behind a spike or compare several machines on one dashboard.

**[Download for macOS 13 or later](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)** · [Portable ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip) · [Releases and checksums](https://github.com/kireal/macres/releases/latest)

## Install

Open the disk image and drag **MacRes** to **Applications**, or install from the [Homebrew tap](https://github.com/kireal/homebrew-tap).

```sh
brew install --cask kireal/tap/macres
```

MacRes is ad hoc signed and has no Apple notarization. macOS may ask for approval on first launch. [Check your download](docs/Guide.md#check-your-download) before opening it.

**Upgrading from 0.6.2 or earlier?** Quit MacRes and install 0.6.3 or later using the disk image or ZIP, or [upgrade with Homebrew](docs/Guide.md#homebrew).

By default, MacRes [checks GitHub for updates](docs/Guide.md#software-updates) at first launch and about once a day. It asks before downloading. GitHub sees your IP address and app version. Update checks send no monitoring data.

In **Settings → Software updates**, choose **Automatic** to install on quit or after 30 seconds hidden when idle. Choose **Manual** if you update with Homebrew.

![Six live charts, a process list and Byte identifying the app that led a CPU spike](docs/MacRes.png)

*Night Pixel with Advisor enabled and simulated readings. New installations start with the macOS theme and Advisor off.*

## Try it

- **Find a process.** Press `⌘F` and try `cpu>2 ram>1g`. Press `G` to group apps with their helpers, `T` for a [process tree](docs/Guide.md#follow-a-process-tree) or `C` for [containers](docs/Guide.md#containers).
- **Inspect a spike.** Click a chart and move across it to compare a sample with the average and peak. [Sensor availability](docs/Measurements.md) varies by Mac. Per-process watts are estimates.
- **Arrange the dashboard.** Drag the divider above **Processes** for taller graphs or more rows. Press `⌘L` to [move, resize or hide tiles](docs/Guide.md#arrange-tiles-on-this-mac) or `⌘,` to [choose a theme](docs/Themes.md). You can also [create your own](docs/Themes.md#extend-the-collection).
- **Ask what changed.** Turn on [Settings → Advisor](docs/Guide.md#ask-byte) for local analysis. Press `⌘B` and ask “Which apps are growing?” Press `⌘9` for [App Patterns](docs/Guide.md#app-patterns).

[User guide](docs/Guide.md) · [Keyboard shortcuts](docs/Guide.md#controls) · [Process filters](docs/Guide.md#find-a-process)

## Monitor several machines

Press `⌘K` and choose [Add Host](docs/Guide.md#add-a-host) to connect over SSH to a Mac, Linux machine or Windows host via WSL. Select **Swarm** at the top to see combined CPU, memory, network and disk activity above the host list.

![Swarm dashboard showing four hosts, combined charts and the busiest processes](docs/SwarmOverview.png)

*Four simulated hosts in Night Pixel with Advisor and the optional Processes card. To add the card, press `⌘L` and choose [Add back → Processes](docs/Guide.md#arrange-tiles-in-swarm), then **Done**.*

On the Swarm dashboard, press `G` for [Tasks](docs/Guide.md#tasks-across-machines) or `⌘R` to [replay history](docs/SwarmAnalytics.md). Agents can also [report a fleet](docs/CLI.md#monitor-a-fleet) of temporary workers without adding SSH hosts.

## Query recent and past load

Open MacRes to start recording. Homebrew links the `macres` command. For a manual install, follow the [CLI setup guide](docs/CLI.md#get-started).

```sh
macres swarm now
macres swarm load --since 15m --json
macres swarm report --since 7d --by day
```

By default, MacRes records resource totals in a local, unencrypted SQLite database and connects to saved hosts only in Swarm. In [Settings → History](docs/Guide.md#connections-and-recording), choose **Load + processes** to save sampled process names for seven days. You can query history with the app closed.

[CLI reference](docs/CLI.md) · [Agent board](docs/CLI.md#agent-board) · [Install the MacRes skill](docs/CLI.md#use-the-skill-across-projects)

## View from another device

Open **Settings → Viewer**, select **Enable** and copy the private link. Close Settings to share the dashboard. **Explore** lets you inspect readings independently. **Mirror** shows the Mac window. Both are read-only.

The viewer is off at launch and listens only on this Mac when enabled. Follow the [private connection guide](docs/Viewer.md) for another device. Choose **Disable** to revoke the link.

## Build or contribute

Use an arm64 shell, Xcode Command Line Tools, Python 3 and stable Rust 1.95 or later with rustfmt and Clippy.

```sh
./build.sh --check
./scripts/smoke.sh
open dist/MacRes.app
```

Ordinary source builds and CI packages for branches and pull requests omit the updater. See [Contributing](CONTRIBUTING.md) for packaging and tests.

[Implementation and benchmarks](docs/Sources.md) · [Report an issue](https://github.com/kireal/macres/issues)

MacRes brings [WinRes](https://github.com/kireal/winres) to macOS and includes a [modified macmon library](vendor/macmon/README.md). Released under the [MIT license](LICENSE). Fonts and dependencies retain their [own licenses](THIRD-PARTY.txt).
