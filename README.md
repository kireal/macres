# MacRes

[![macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml/badge.svg?branch=main)](https://github.com/kireal/macres/actions/workflows/macos.yml)

A pixel-art resource monitor for **Apple silicon Macs**, written in Rust and rendered with Metal. Watch CPU, GPU, memory, power, network and disk activity, then ask Byte what happened while you were away.

**[Download MacRes for Apple silicon](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)** · [Portable ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip) · [Releases and checksums](https://github.com/kireal/macres/releases/latest)

Open the disk image and drag **MacRes** to **Applications**. Requires an M-series Mac with macOS 13 or later. No Homebrew, extra sensor tools or account needed. Tested on an M4 running macOS 15.8.3. The app is ad hoc signed and has no Apple notarization. [Check your download](docs/Guide.md#check-your-download).

![MacRes dashboard with six live charts, a sortable process list and Byte explaining a four-minute CPU spike](docs/MacRes.png)

*MacRes showing 30 minutes of simulated activity. The readings, process names and icons are examples.*

## Try it

- **Inspect a chart.** Click a panel and hover over its graph. Press `1` for per-core CPU load and clocks, `2` for GPU load and unified memory, or `4` for power and battery details.
- **Find a process.** Press `⌘F`, type `cpu>2 ram>1g` and click a heading to sort. Press `G` to group by name or `W` to compare CPU, GPU and combined power estimates.
- **Ask Byte.** Press `⌘B` and try “What happened in the last 30 minutes?”, “Who was writing to disk?” or “How hot did the GPU get?” Byte uses local rules and up to an hour of in-memory history.
- **Tune the display.** Press `⌘,` for sampling interval, motion and sensor options. Press `Space` to pause.

Temperature, fan and power readings depend on your Mac. **System** means a whole-machine meter was available. **CPU + GPU** covers only those two components. A dash means a reading is unavailable or still warming up.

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
