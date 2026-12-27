# Implementation and sources

## From WinRes to MacRes

MacRes adapts the [WinRes dashboard, process explorer, Byte and artwork](https://github.com/kireal/winres/tree/b1cf2c6c324d0dc43b3f20ddfe5fcb2443e47210) for Apple silicon. [Rust and egui](../src/ui) prepare the display. [wgpu](../src/main.rs) draws it with Metal. The [native bridge](../native/mac.m) provides AppKit menus, application icons, motion preferences and access to macOS counters.

The [art generators](../assets) create the skyline, pixel-art mascot and Byte’s poses at build time. The app bundles Jersey 10, Geist and JetBrains Mono. Their Open Font Licenses are included with the [fonts](../assets/fonts) and in the [third-party notices](../THIRD-PARTY.txt).

## Data collection

- The [sampler thread](../src/telemetry/mod.rs) keeps the latest process table and compact history for the UI. It measures the time between readings and starts a fresh interval after a pause or sleep. A second worker loads [process icons](../src/icons.rs) for visible rows.
- The [bundled macmon library](../vendor/macmon/README.md) supplies core tiers, residency, memory, IOReport, SMC, HID, fan and battery readings. Its power fallbacks draw on [mactop](https://github.com/metaspartan/mactop) and its display keys reference [Stats](https://github.com/exelban/stats). Missing optional interfaces leave basic counters available.
- [Graphics sampling](../src/telemetry/gpu.rs) joins GPU queue observations by registry entry and owner. [Process sampling](../src/telemetry/processes.rs) checks PID and creation time before calculating rates. [Network attribution](../src/telemetry/nettop.rs) uses the built-in nettop tool.
- [Device sampling](../src/telemetry/io.rs) tracks physical disk counters and interfaces independently. It associates APFS capacity with the physical storage driver and avoids adding shared volumes twice.

Read [How readings work](Measurements.md) for the meaning of the numbers, meter selection and limitations.

## How Byte finds events

The [journal](../src/insights.rs) keeps up to one hour of observations, bounded at 7,204 entries including boundary samples. Its reports combine values using elapsed time. Resumption baselines and gaps over 7.5 seconds contribute no activity.

- A sustained event lasts at least 20 seconds. Thresholds are 80% CPU, 85% GPU, 85% memory or 90% graphics memory.
- A transfer burst must reach three times the recent baseline and at least 0.5 MiB/s for network traffic or 8 MiB/s for disk traffic.
- A memory change needs 30 seconds of coverage and a difference of at least 512 MiB and 2.5% of total RAM. Memory growth alone cannot diagnose a leak.
- Byte counts how long each executable led a resource. For a sustained event, Byte considers just that interval. Watt-hours come from a single meter scope, so a system total and its components are never added together.

## Testing and benchmarks

The regular tests exercise process grouping, filters, power estimates, device identity, counter resets, sampling gaps, a simulated hour of activity, display scaling, chart geometry and keyboard navigation. CI runs the regular tests and verifies packaging without opening a window. Use a Mac with a working Metal display for the full [smoke test](../scripts/smoke.sh).

The optional tests read the local counters, exercise pause and sensor opt-out, check Mach host reference counts and measure CPU-side display work. Run them one at a time because the live benchmark measures CPU time for the entire test process.

```sh
cargo test --release --locked -- --ignored --test-threads=1 --nocapture
```

The [dashboard benchmark](../src/ui/tests.rs) uses synthetic readings for 620 processes and 32 logical cores with Byte open. Each configuration has 12 warm-up frames and 100 measured frames. One local release run on an M4 with macOS 15.8.3 produced these results with chart transitions enabled.

| Dashboard | Chart history | Median | 95th percentile |
| --- | --- | --- | --- |
| 1760 × 930 | 1 minute | 0.28 ms | 0.38 ms |
| 1760 × 930 | 15 minutes | 0.70 ms | 0.92 ms |
| 3840 × 2160 | 1 minute | 0.29 ms | 0.36 ms |
| 3840 × 2160 | 15 minutes | 1.11 ms | 1.41 ms |

These timings cover layout and tessellation. They exclude collection, native window handling, the graphics driver and presentation. They vary with the workload and cannot predict frame rate.
