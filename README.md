# MacRes

[![macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml/badge.svg?branch=main)](https://github.com/kireal/macres/actions/workflows/macos.yml)

A pixel-art resource monitor for **Apple silicon Macs**, written in Rust and rendered with Metal. Watch CPU, GPU, memory, power, network and disk activity, then ask Byte what happened while you were away.

**[Download MacRes for Apple silicon](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)** · [Portable ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip) · [Releases and checksums](https://github.com/kireal/macres/releases/latest)

## Install

Open the disk image and drag **MacRes** to **Applications**, or use the [Homebrew tap](https://github.com/kireal/homebrew-tap).

```sh
brew install --cask kireal/tap/macres
```

Requires an M-series Mac with macOS 13 or later. Tested on an M4 running macOS 15.8.3. The app is ad hoc signed and has no Apple notarization. [Check your download](docs/Guide.md#check-your-download) or [upgrade with Homebrew](docs/Guide.md#homebrew).

![MacRes dashboard with six live charts, a sortable process list and Byte explaining a rise in one app’s memory use](docs/MacRes.png)

*MacRes showing 30 minutes of simulated activity. The readings, process names and icons are examples.*

## Try it

- **Inspect a chart.** Hover to read a sample in a fixed spot. Click a panel to compare that sample with the current, minimum, average and peak readings. Choose a range from 30 seconds to one hour.
- **Check individual cores.** Hover over a meter above Power for one core’s load. Press `1` to compare CPU load with temperature and see clocks for each core. Press `2` for GPU activity and unified memory.
- **Find a process.** Press `⌘F`, type `cpu>2 ram>1g` and click a heading to sort. Press `G` to group apps with their helpers. Open a group and choose **Show processes** to inspect its members. Press `W` to compare CPU, GPU and combined power estimates.
- **Inspect containers.** Press `C` for a read-only view of [local Docker engines](docs/Guide.md#containers), including OrbStack, Docker Desktop and Colima. Filter by name, image, engine or ID.
- **Compare Macs.** Press `⌘K` for [Swarm](docs/Guide.md#swarm). Choose **Add Mac** and enter an SSH alias, name or IP. Compare CPU, memory, disk activity and network traffic without installing anything on the other Mac.
- **Ask Byte.** Press `⌘B` and try “What happened in the last 30 minutes?” or “Which apps are growing?” Open [App Patterns](docs/Guide.md#app-patterns) with `⌘9` for rising RAM use, repeated bursts and sustained load. Try `CPU for Final Cut Pro` or `PID 1234`. History stays in memory for up to one hour.
- **Say hello.** Move across Byte’s desk, hover over the mug or plant, then click Byte for a wave. Click the speech bubble to return to automatic updates.
- **Tune the display.** Press `⌘,` to set the sampling interval, chart motion and Byte reactions independently. Press `Space` to pause.

Temperature, fan and power readings depend on your Mac. Press `4` to see the power source. **SMC** identifies the system meter. **CPU + GPU** covers only those two components. Process watts are estimates. A dash marks a missing reading or a counter that needs another sample.

[User guide](docs/Guide.md) · [Shortcuts](docs/Guide.md#controls) · [Process filters](docs/Guide.md#find-a-process) · [How readings work](docs/Measurements.md)

## Build or contribute

Use an arm64 shell, the Xcode Command Line Tools and stable Rust with rustfmt and Clippy. From the repository root, run the following.

```sh
./build.sh --check
./scripts/smoke.sh
open dist/MacRes.app
```

Add `--dmg` to the build command to make the disk image with [uv](https://docs.astral.sh/uv/). [macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml) tests the code and uploads a disk image for pushes to main and pull requests.

[Contributing](CONTRIBUTING.md) · [Implementation and benchmarks](docs/Sources.md) · [Report an issue](https://github.com/kireal/macres/issues)

MacRes brings [WinRes](https://github.com/kireal/winres) to macOS and includes a [modified macmon library](vendor/macmon/README.md). Released under the [MIT license](LICENSE). Fonts and dependencies retain their [own licenses](THIRD-PARTY.txt).
