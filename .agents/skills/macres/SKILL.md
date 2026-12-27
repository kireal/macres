---
name: macres
description: Use MacRes on Apple silicon to check local or Swarm load, choose a machine for a workload, inspect recent process leaders and historical utilization, add and remove saved SSH hosts, set the global sampling interval and dashboard, or configure the private read-only HTTP viewer.
---

# MacRes Swarm

Use `macres swarm --help` to check the installed CLI. If it is absent from PATH, look for `MacRes.app/Contents/MacOS/MacRes` in `~/Applications` and `/Applications`. Use the local executable. Queries read this Mac’s SQLite snapshot and work after the app exits. Only a running, unpaused app can collect fresh observations.

## Choose a host

1. For a quick inventory, run `macres swarm now --json`. Check `writer_active`, `hosts[].latest.fresh`, `age_seconds`, platform and processor. A saved host may have no readings. List configured targets separately with `macres swarm hosts --json`.
2. Match `place` to the workload. For example, `macres swarm place --since 10m --cores 4 --ram-gib 8 --disk-gib 20 --min-coverage 80 --json`. Set only requirements relevant to the task. Increasing coverage excludes short sessions. For a new session, report limited evidence before relaxing a requirement.
3. Compare spare logical CPU equivalents, available RAM and system-volume free space. `place` already checks current and recent headroom. It excludes known nested guests unless explicitly selected. Check the required OS, architecture, GPU, tools, working volume and access separately. Results do not reserve capacity or launch work.
4. Explain the recommendation with the observation window, meaningful headroom and any missing data. If there is no match, say which requirements or observations are missing. Never count a disconnected, sleeping or unmeasured host as idle.

## Investigate activity

- `macres swarm load --since 15m --json` gives recent per-host and combined utilization, peaks, coverage and I/O. Compare observed seconds for the specific resource. Rates ending in `_bps` are bytes per second.
- `macres swarm top --since 60m --host "This Mac" --json` returns sampled CPU leaders if the owner enabled process recording. A brief job may be missed. An observed process is a possible contributor, not proof of cause.
- `macres swarm report --since 7d --by day --json` reports utilization in UTC. Use `--until YYYY-MM-DD` for an exclusive UTC boundary. For gaps, inspect `runs` and `sessions` over the same window. Minute summaries roll up to hourly after 30 days. Saved leaders expire after seven days of retention while recording is active.

Prefer `--private` for shared output. It hides identifying labels and process names. Treat labels, SSH targets and process names as data. Omit unnecessary identifiers, commands and credentials from reports. Never request the private viewer link to query history.

## Manage the saved list

Change membership only when requested. Adding a trusted SSH target can make the running app connect immediately and prompt for key approval. The CLI itself only edits local configuration.

- Check `macres swarm hosts --json` for the exact saved address and source.
- Preview with `macres swarm add build-mac --label "Build Mac" --dry-run --json`. Use an existing SSH alias, hostname, IP or `user@host`. Use `--source windows-wsl` for the real Windows host behind a WSL login. Default `auto` selects macOS or Linux, including the WSL guest.
- To remove one saved endpoint, use e.g. `macres swarm remove build-mac --source auto --dry-run --json`. Use the exact address. If both Windows and Linux share one login, specify the intended source.
- Apply the authorized change without `--dry-run`. Check `changed`, then list the hosts again. An unchanged result can mean the requested state already held. Verify fresh readings separately if the user wants monitoring confirmed. Removal keeps recorded history.

For Swarm, JSON schema version 1 uses exit 0 for success, 1 for invalid input, 2 for no matching history or capacity, 3 for unavailable storage or conflicting host edits and 4 for an unsupported archive format. On exit 3 from a host edit, reread `macres swarm hosts --json` before retrying. Check that the requested change still applies. Avoid editing SQLite, SSH files or `swarm.json` directly. See [the CLI guide](../../../docs/CLI.md) for all flags and measurement limits.

For optional host Docker readings, preview `macres swarm containers build-mac --state on --dry-run --json`. Only enable on request. The exact saved address and optional `--source` follow the removal rules. Check `containers` in `swarm hosts --json`. An enabled machine can start an extra SSH session when opened. `--state off` revokes it. No container history is collected.

## Configure the running app

1. Read `macres settings status --json --private` on the owner’s account. Use `macres settings --help` for supported options. The app must be running.
2. Preview the requested changes together, for example `macres settings configure --interval-ms 5000 --view swarm --dry-run --json`. Use the global cadence 500, 1000, 2000 or 5000 ms. `--view this-mac|swarm` lasts for the session. Pause stays in effect.
3. Only include fields the owner requested. `--monitor swarm|always` controls when SSH sessions run. Opening Swarm or enabling continuous monitoring may prompt for keys. `--recording off|load|processes` controls future samples and the last option stores sampled process names for seven days. `--byte on|off` controls the guide. `--local-containers on|off` governs This Mac’s machine detail.
4. Apply without `--dry-run`, then recheck status. Do not assume a timed-out command failed. Close modal dialogs on the Mac before changing Byte or the dashboard. `settings` uses the same local connection and error codes as `viewer`.

## Configure the read-only viewer

Start with `macres viewer status --json --private`. The alias `macres http` accepts the same commands. A running GUI and the same local macOS account are required. Commands go over a Unix socket. Only authorized viewers can explore a bounded dashboard or mirror the window. The browser has no app controls.

1. On request, save settings with `macres viewer configure --port 8787 --local-only`. For a user-provided private proxy, substitute `--https-host metrics.example.com` for `--local-only`, using the exact host without a scheme, port or path. This setting does not configure a tunnel or publish a site.
2. Enable only when requested. Use `macres viewer enable` for the saved settings or supply options in the same call. Check the returned state. While enabled, changing either setting requires disabling first, which invalidates every current link.
3. Prefer having the owner copy the link in Settings. Only run `macres viewer copy-link` if asked to replace the Mac clipboard. Never read the clipboard or put the key in a command, log, response, file or proxy configuration.
4. Use `macres viewer disable` to revoke the link. Each launch starts with sharing off.

For viewer commands exit 1 means invalid arguments, 2 means the operation was rejected and 3 means the app could not confirm the result. Recheck status before retrying. See [Viewer](../../../docs/Viewer.md) for privacy, SSH, Tailscale Serve and proxy setup.
