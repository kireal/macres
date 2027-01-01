# Contributing to MacRes

Bug reports, Mac compatibility notes and pull requests are welcome.

## Report a problem

Open an [issue](https://github.com/kireal/macres/issues) with your chip, macOS and MacRes versions, what you did, what you expected and what you saw. For a missing reading, include the panel, sample interval, meter label and whether Apple silicon sensors were enabled. For a layout problem, include the window size and display scaling.

Review screenshots before posting. The [private snapshot option](docs/Guide.md#launch-options) replaces process names, PIDs and selected device labels. Hardware details, capacities, uptime and activity may remain visible.

## Build and test

Use an Apple silicon Mac with macOS 13 or later, a native arm64 shell, the Xcode Command Line Tools, Python 3 and stable Rust 1.95 or later with rustfmt and Clippy. In the repository root, run the following.

```sh
cargo run --release --locked
./build.sh --check
./scripts/smoke.sh
```

Quit the app with `⌘Q` before running the next command. The build script checks formatting, runs Clippy and the MacRes and macmon test suites, then creates `dist/MacRes.app`, the portable ZIP and checksums. Add `--dmg` to create a disk image using [uv](https://docs.astral.sh/uv/) and the pinned packages in [package_dmg.py](scripts/package_dmg.py). Without uv, install those packages in a Python 3.11 or newer environment first.

`--check` also runs the [WebKit viewer tests](scripts/viewer-cases.js) offscreen at widths of 320, 390, 1024 and 1440 pixels. They use synthetic readings and exercise host selection, touch, keyboard navigation, missing samples and clearing the dashboard. The [gallery tests](scripts/gallery-cases.js) open the offline gallery at 320, 840 and 1440 pixels. They check every theme, instrument, layout, report and companion. They open no listener and need no account.

The smoke test verifies the archives, deployment target, linked libraries and code signatures. It checks the headless CLI, previews and applies host and container choices in a throwaway profile, races independent agents against an isolated synthetic archive and fleet store, verifies that settings and viewer commands cannot start the app and opens Byte, CPU, Groups, both Swarm views, Fleets, Report, Agents, History and Viewer in short-lived windows using a temporary home directory. Use `./scripts/smoke.sh --package-only` on a build machine without a Metal display. Keep [the collector protocol](docs/SwarmProtocol.md), [CLI contract](docs/CLI.md), [agent skill](.agents/skills/macres/SKILL.md) and [viewer behavior](docs/Viewer.md) in sync with their parsers and tests. The [technical notes](docs/Sources.md#testing-and-benchmarks) cover the opt-in hardware tests and benchmarks.

### Test software updates

Ordinary builds and CI packages for branches and pull requests omit Sparkle and the update feed. After building, run these checks with a temporary signing key.

```sh
./scripts/sparkle.sh
python3 scripts/check-updates.py
```

The first step fetches and verifies the pinned Sparkle distribution. The test builds a disposable bundle, signs a test feed and ZIP, and checks for invalid versions, tampering and the wrong key. Add `--install` to the Python command on a Mac with a logged-in desktop to exercise real updates over loopback. Leave the test windows alone while it checks both quit orders with two instances in an isolated profile. It verifies installation on last quit and hidden relaunch after a quiet restart. It never signs with the release key.

To inspect the release packaging, use `./build.sh --check --dmg --updates` and `./scripts/smoke.sh`. A normal interactive launch of that build contacts the live feed and can replace the app. Use the disposable test above for installation checks.

### Try agent-reported fleets locally

Build a debug binary with `cargo build --locked`, then run `python3 scripts/demo-fleets.py`. The demo uses a temporary home and submits three simulated fleets through the real CLI. Watch Shard 05 get a new instance ID after an interruption, select **Stale**, then switch to **batch-eval** to see a status-only report. Quit the app with `⌘Q` to stop the feed and remove the temporary profile. No cloud or SSH access is needed.

To try the agent workflow yourself, copy the commands printed by the demo into another terminal one at a time. They preview, add, inspect and forget a fourth fleet called **spot-canary**. Keep the temporary `HOME` prefix on each command so changes appear in the demo window.

Use `python3 scripts/demo-fleets.py --snapshot /tmp/fleets.png` for a still image. Add `--private` to mask identities or `--size 740x480` to check a compact layout. Run `python3 scripts/check-fleets.py target/debug/macres` to test the CLI without a window.

Use `python3 scripts/demo-fleets.py --tasks` for the task summary or `--trees` for the global tree. Expand **Load training data** to compare the coordinator with the GPU worker. Choose **Run tree** to see the SSH handoff. All names, assignments and measurements come from the synthetic feed. Use `pwsh -NoProfile -File scripts/check-tree-windows.ps1` to test the Windows process function with synthetic counters. No Windows connection is needed for the fixture.

## Send a change

1. Fork the repository and make a branch for one change.
2. Keep device queries off the UI thread. Treat missing readings as unavailable and reset baselines when device or process identity changes. Add tests for changes to counter math or behavior.
3. For interface work, test compact and large layouts. Check both reduced motion and animated updates. Keep Byte local and base its answers on recorded observations.
4. Update `Cargo.lock` when dependencies change. After building, run `python3 scripts/notices.py` and review any changes to `THIRD-PARTY.txt`. The [macmon notes](vendor/macmon/README.md) describe the local patches.
5. Open a pull request against `main`. Include your test results and a privacy-reviewed screenshot when appropriate. [macOS CI](https://github.com/kireal/macres/actions/workflows/macos.yml) uploads the test packages as **release-files**.

## Releases

Only run builds from branches you trust. Download **release-files** from the pull request’s macOS CI run, unpack it and run `shasum -a 256 -c SHA256SUMS.txt` in that folder. The checksums confirm the files match that build. The DMG, portable ZIP and source ZIP correspond to GitHub’s test merge of the pull request into `main`. Run `unzip -z MacRes-source.zip` to see that merge commit’s ID.

CI checks the source file list, contents and executable bits against Git and runs the packaged CLI through a temporary symlink. Only a release tag publishes these files to GitHub Releases.

Keep the versions in `Cargo.toml`, `Cargo.lock` and `native/Info.plist` in sync. Increase both the stable version and the integer bundle build number over the previous release. [Test software updates](#test-software-updates) on a physical Mac.

Push a stable tag matching the package version (`vMAJOR.MINOR.PATCH`) from a reviewed commit on `main`. The tagged workflow embeds Sparkle, verifies the packages and signs both the portable ZIP and `appcast.xml` in a separate job. It checks both signatures using the public key in [Updates.plist](native/Updates.plist). Only the publication job has write access. It publishes the disk image, portable ZIP, source ZIP, signed feed and SHA-256 checksums together. The feed at the latest release points to the ZIP at its versioned URL.

Limit release tag creation to trusted maintainers. The GitHub Actions environment `macres-updates` admits only `v*.*.*` tags. Its `SPARKLE_PRIVATE_KEY` secret holds the single base64 value exported by Sparkle for the MacRes signing account. Keep a secure backup and never place private key material in the repository, command arguments, logs or artifacts. Keep the same key across releases. Installed copies trust its public half. Update signing is separate from Apple code signing (`SIGN_IDENTITY`) and notarization.

After publication, verify the downloadable files, then follow the [tap’s release checklist](https://github.com/kireal/homebrew-tap#update-a-cask). In that repository, `python3 scripts/update-macres.py` checks the signed app’s disk image against both published digests before updating the cask. Check the diff, test a clean installation and an upgrade, and publish the cask change.


## Browser checks

For a personal theme, [copy a pack](docs/Themes.md#extend-the-collection), edit its JSON and PNGs and run `macres theme validate ID`. No Rust toolchain is needed. The five folders under [themes](themes/) are the shipping examples. To reproduce the original drawings, use `cargo run --locked --example render-theme-art -- /path/to/new-folder` and compare with those PNGs.

After changing pack support, run `python3 scripts/check-themes.py target/debug/macres .agents/skills/macres-theme` against a current debug build. It uses a disposable home directory and checks starter copies, validated imports, edited files, missing packs, saved choices, previews and compatibility with older profiles and running apps.

Run `cargo test --locked guide_navigation -- ui::report::tests` to click through the native guide, settings, instruments, Swarm tabs and report footers with simulated readings. The checks inspect each rendered portrait, including its position, crop and theme. Run `cargo test --locked ui::tiles::tests` for layout editing, keyboard navigation and drag previews.

To run the [offline WebKit test](scripts/check-viewer.m) on its own, use these commands from the repository root.

```sh
mkdir -p target
xcrun clang -fobjc-arc -Wall -Wextra -Werror -framework AppKit -framework WebKit scripts/check-viewer.m -o target/check-viewer
target/check-viewer
```

Run `node --check src/viewer/viewer.js`, `node --check src/viewer/charts.js` and `node --check src/viewer/inspect.js` after browser changes. With the app using synthetic or disposable data, confirm Explore and Mirror at phone, tablet and desktop widths. Exercise touch inspection, arrow keys, Escape, all three tabs and a host detail. Leave the Mac on a different screen and confirm browser navigation never changes it. Opening a private dialog on the Mac must remove the prior dashboard on refresh. Disabling the viewer must revoke access. Never record a live private link in a test, issue or screenshot.
