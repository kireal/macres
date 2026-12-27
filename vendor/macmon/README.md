# macmon library for MacRes

This directory contains the library modules from [macmon 0.13.0](https://github.com/vladkens/macmon/tree/73d58f51f609cc7c4285440a76e931dfd20f3e11), licensed under [MIT](LICENSE). The command-line interface, server, diagnostics and example programs are omitted. The library keeps the original CPU tier discovery, residency calculations, power fallbacks, SMC, IOReport, HID, fan, battery and virtual memory logic. The power fallback module credits [mactop](https://github.com/metaspartan/mactop).

MacRes carries these local changes.

- `sources.rs` releases Mach host send rights, registry handles and copied Core Foundation values. It checks for missing IOReport sample dictionaries and channels in the immediate sampler, uses copied CF strings, handles missing or long labels and uses an absolute path for the system profiler fallback. Optional IOReport and HID functions are resolved at runtime from the macOS system libraries. The VM memory calculation clamps inconsistent page counts.
- `metrics.rs` exposes optional component watts and the original system reading before applying the upstream chip power floor. `get_hardware_now` lets MacRes avoid repeating disk, network, uptime and GPU memory reads on each tick. The separate `memory_now` call keeps pressure, wired and compressed memory available in counters-only mode.
- `metrics.rs` records the CPU temperature source and falls back to HID when SMC has no valid reading for a component. Missing HID channels back off for 30 seconds after two misses. `fallback.rs` returns the system meter key along with the reading. The extra provenance fields are omitted from serialized metrics.
- The package manifest only includes library dependencies. The CLI-only diagnostics export and channel discovery entry point are omitted.
- MacRes adapts the nettop reader separately in `src/telemetry/nettop.rs`. The GPU measurement and process sampling paths use macmon's client ID and protected-task approaches with native SDK structures.

When updating, compare these modules against the pinned commit and reapply the local changes. Run `cargo test --release --locked -p macmon --lib` from the MacRes root, then run the live tests described in the main README.
