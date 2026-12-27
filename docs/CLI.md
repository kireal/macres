# MacRes CLI

MacRes lets people, scripts and [local agents](../.agents/skills/macres/SKILL.md) query history, [manage saved hosts](#manage-saved-hosts), [configure the running app](#configure-the-running-app) and [control the browser viewer](#control-the-viewer). History queries read a consistent snapshot of the SQLite database on **this Mac**. Queries start no SSH sessions, GUI, background collector or jobs. Run the app to record data. A query can still read earlier sessions after the app quits.

## Get started

The CLI requires MacRes 0.4.0 or later. The [Homebrew cask](Guide.md#homebrew) for 0.4 links `macres` with the app. For a manual install, use the executable inside the app or link it to a directory already on your `PATH`. Adjust `/Applications` to `"$HOME/Applications"` if you installed there. Skip this step for Homebrew.

```sh
mkdir -p "$HOME/.local/bin"
ln -s /Applications/MacRes.app/Contents/MacOS/MacRes "$HOME/.local/bin/macres"
```

Run `macres --version` or `macres swarm --help` to check the command. Open the app and give each connected machine at least two samples. **Settings → History** controls both recording and whether saved hosts stay connected in other views.

```sh
macres swarm now
macres swarm load --since 15m --json
macres swarm place --since 10m --cores 4 --ram-gib 8 --disk-gib 20 --min-coverage 80 --json
macres swarm top --host "This Mac" --since 60m --json
macres swarm report --since 7d --by day
macres swarm runs --since 7d
macres swarm sessions --since 7d --host '#2'
```

## Manage saved hosts

These commands use the same [saved list](Guide.md#add-a-host) as the app, with up to 12 remote hosts. They work with the app open or closed. Start with an SSH destination you already trust. A dry run previews the resulting list without changing it.

```sh
macres swarm hosts --json
macres swarm add build-mac --label "Build Mac" --dry-run --json
macres swarm add build-mac --label "Build Mac"
macres swarm add devbox --source windows-wsl --label "Windows"
macres swarm containers build-mac --state on --dry-run --json
macres swarm containers build-mac --state on
macres swarm containers build-mac --state off
macres swarm remove devbox --source windows-wsl --dry-run
macres swarm remove devbox --source windows-wsl
```

- Use an SSH alias, hostname, IP address or `user@host`. The default `--source auto` reads macOS or Linux, including the WSL guest. Use `--source windows-wsl` to read Windows through that login.
- Use the **exact saved address** for `remove`. If both sources share an address, specify the one to remove. Removal ends monitoring of that entry and preserves its history.
- The CLI edits local configuration. The running app picks up changes on its next checks and may connect or request SSH key approval immediately if monitoring is active. Verify live data separately with `macres swarm now`.
- `--json` reports `would_change` and `changed`. Adding an identical host or removing an absent one succeeds without a write. To change a label, edit the host in MacRes. If another writer changed the saved list, reread it before retrying. Use `--private` for redacted output.

The `containers` flag on each saved host is false by default. Use `swarm containers TARGET --state on|off` with the exact saved SSH destination. Supply `--source` if both sources share an address. Enabling it permits a second SSH session for limited Docker readings **only while inspecting that host**. It can trigger SSH approval. See [machine details](Guide.md#inspect-one-machine).

## Configure the running app

Use the account running MacRes. `settings status` reads the current app. `configure --dry-run` shows the proposed state, `would_change` and `changed` without writing or connecting. Omit `--dry-run` to apply the chosen fields in one edit. Check `status` after a timeout. Keep the app open for these commands.

```sh
macres settings status --json --private
macres settings configure --interval-ms 5000 --view swarm --dry-run --json
macres settings configure --interval-ms 5000 --view swarm --json
macres settings configure --view this-mac --json
```

| Option | Effect |
| --- | --- |
| `--interval-ms 500\|1000\|2000\|5000` | Set a single sampling interval for the local and remote resource graphs. |
| `--view this-mac\|swarm` | Switch the live dashboard for this session. Pause stays in effect. Close any open dialog first. |
| `--monitor swarm\|always` | Monitor saved SSH hosts in Swarm only or continuously while the app runs. Opening Swarm or selecting `always` may trigger SSH approval. |
| `--recording off\|load\|processes` | Stop new writes, record load only or also retain sampled leaders for seven days. Existing history remains. |
| `--byte on\|off` | Show or hide Byte. Close dialogs first. |
| `--local-containers on\|off` | Control this Mac’s machine detail. The local Containers tab works independently. |

All choices except `--view` are saved. `--private` is accepted for consistency. Settings responses contain no host names, process names or credentials. The settings and viewer commands use the same local socket and exit codes. Exit 1 indicates invalid arguments, 2 a rejected operation, and 3 a result the app could not confirm.

## Control the viewer

Use `macres viewer` or its alias `macres http` on the account running the app. Commands go over a private local socket. The browser has no command interface.

```sh
macres viewer status --json --private
macres viewer configure --port 8787 --local-only
macres viewer enable
macres viewer copy-link
macres viewer disable
```

`configure` saves defaults without starting a listener. `enable` also accepts the settings flags. Disable before changing a running listener. `copy-link` replaces this Mac’s clipboard contents and never prints the session key. Only copy it on the owner's request. See [Viewer](Viewer.md) for private HTTPS hostnames, SSH, Tailscale, link handling and exit codes.

## Choose where to run work

Use `place` to shortlist hosts. Each row must have a **fresh** connection and enough spare CPU in both the current reading and the selected period’s average. A four-core requirement means four logical CPUs’ worth of unused capacity. It cannot guarantee four dedicated physical cores or equivalent performance across different chips.

- `--ram-gib` and `--disk-gib` check the smaller of current and minimum observed headroom. A positive requirement excludes machines missing the counter. Disk space covers the system volume. Check a separate working volume independently.
- `--min-coverage 80` requires at least 80% of the requested duration for CPU and **each requested resource**. Over 15 minutes that means 12 observed minutes. The default is zero so new sessions can return candidates after the first measured interval.
- Results are sorted by the smaller of current and recent average spare cores. The command does not reserve capacity. Check the operating system, toolchain and access you need before launching a job.
- Known nested guests are excluded from placement unless explicitly selected with `--host`. The [Swarm guide](Guide.md#add-a-host) explains guest detection.

For a quick look at the whole fleet, `load --since 1m` through `load --since 60m` returns both current readings and recent statistics. Use `now` for the smallest current snapshot.

## Query history

| Command | Default period | What it returns |
| --- | --- | --- |
| `now` | Most recent | Last sample for each known host, its age and state, plus totals for fresh hosts. |
| `load` or no command | 15 minutes | Per-host averages, peaks, headroom, bytes transferred and coverage. Includes current readings and combined totals. |
| `place` | 15 minutes | Fresh hosts that meet the requested capacity and coverage. |
| `top` | 60 minutes | Up to ten sampled executable names per host, ordered by accumulated CPU in retained observations. Requires process recording during the selected interval. |
| `report` | 7 days | Per-host and combined results by UTC hour. Choose `--by minute`, `--by hour` or `--by day`. |
| `runs` | 7 days | Recording runs, version, heartbeat, end time, state and dropped observation count. |
| `sessions` | 7 days | Per-host monitoring sessions, parent run, last observation, end time and reason. A restart or reconnect can create several sessions within one minute. |

Use `--since` with a whole number and `m`, `h` or `d`. A bare number means minutes. The minimum is one minute and the maximum is 3,650 days. Process queries cover at most seven days. Report intervals are limited to 10,080 bucket widths per host. Minute reports must fit within the recent 30 days. UTC boundaries may create partial first and last buckets.

To reproduce a particular week, supply the **exclusive** end date. For example, this reads Monday 7 September through Sunday 13 September 2026, if recorded.

```sh
macres swarm report --since 7d --until 2026-09-14 --by day --json
```

`--host` accepts a case-insensitive display name or a quoted `'#ID'` on every command except `runs`. Use an ID when labels repeat. `--private` masks names and omits processor models in the output. Times, capacities, host IDs and activity can still identify a machine.

## JSON contract

`--json` writes one JSON object to standard output. Check `schema_version` (currently `1`) and the exit status. Consumers should tolerate additional fields. A missing reading is `null`. A zero means a measured zero. Timestamps ending in `_ms` are Unix milliseconds in UTC. Durations use the indicated unit. Rates ending in `_bps` are **bytes per second** and `1 GiB = 1,073,741,824 bytes`.

- `as_of_ms` is query time. `window.start_ms` and `window.end_ms` describe the period. `writer_active` indicates a recording instance. Inspect `hosts[].latest.fresh` before using a reading for placement. A writer must hold the lock, the host must belong to the current run, its state must be live and its age must be at most six seconds plus two sample intervals.
- `hosts[]` includes `id`, `name`, `platform`, `nested` and, when available, `processor`. A `latest` object carries CPU, available RAM, system volume space, disk I/O and network rates. `swarm_latest` totals the fresh, non-nested contributors and reports a separate count for each resource. The GUI aligns its charts to a common sample boundary, so a live chart can differ slightly.
- `hosts[].load` and `hosts[].buckets[]` contain time-weighted statistics. Check `coverage_pct` and each `*_observed_s`. Minute totals cover observations only. At a partial boundary MacRes prorates additive quantities and keeps conservative peaks and minima. `includes_partial_bucket` and `coarsest_bucket_s` indicate this precision.
- `swarm` and `swarm_buckets[]` combine busy and observed core-hours, available capacity, RAM and transferred bytes for non-nested observations. CPU utilization is busy core-hours divided by observed core-hours. A laptop that slept all week contributed no observed capacity. Network transfers within the group can count at both endpoints.
- `hosts[].processes[]` includes `name`, `appearances`, `last_ms`, `mean_pct_when_seen`, `peak_cpu_pct` and `peak_memory_bytes`. CPU is a percentage of that host. Same-name leaders can be combined at a sample. These are sampled leaders, so brief jobs can be missed and partial minutes can include earlier contributions. They cannot establish an exact start time, total CPU time or complete execution history.

| Exit | Meaning |
| --- | --- |
| 0 | Results, help or version |
| 1 | Invalid command, invalid option or rejected host edit, including an ambiguous address or a full list |
| 2 | Query succeeded with no matching data or placement candidates |
| 3 | For queries, the archive is unavailable or unreadable. Check recording and retry after a sample. For `hosts`, `add` and `remove`, settings may be unreadable, locked or changed. Reread `macres swarm hosts` before retrying. |
| 4 | Unrecognized archive format. Check the installed version before continuing. |

A JSON error includes `error` and `exit_code`. Empty results use the regular structure and an empty list.

## Storage and privacy

MacRes stores `~/Library/Application Support/MacRes/History/swarm.sqlite3` in an owner-only directory. The [schema](../src/archive/schema.sql) separates hosts, app runs, connection sessions, the latest observation, load buckets and sampled processes. A single writer batches updates about every five seconds and flushes session changes. If the disk stalls during shutdown MacRes waits up to 1.2 seconds for the writer. An interrupted exit can lose the last batch. A bounded queue keeps disk delays away from the collectors. Check `runs[].dropped` and coverage for gaps.

- **Load only** is the default. One-minute statistics cover the recent 30 days. Older complete UTC days roll up into hourly statistics per session and remain until cleared. Host labels, platform, processor model and a stable digest of the target are recorded. Without a label the displayed name can contain an address.
- **Load + processes** samples up to five CPU leaders about every five to six seconds and retains up to five names per minute and session. The running recorder prunes old names hourly after seven days. Recording must be active for cleanup to run. No command lines, executable paths, process IDs or SSH keys are written to this archive.
- **Off** stops recording. **Clear history → Delete all** deletes the archive records for every host. If recording stays on, a new run begins with the next complete sampling interval. Saved SSH destinations, open chart history, exported files and backups remain intact.

The database is local and unencrypted. Other software running as your account can read it. Give agents the CLI output they need. Use the CLI as the stable interface and avoid editing SQLite files, especially while the writer is active. Earlier runs of versions without recording cannot be recovered.
