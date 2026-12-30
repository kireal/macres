# MacRes CLI

MacRes lets people, scripts and [local agents](../.agents/skills/macres/SKILL.md) query history, [coordinate jobs](#agent-board), [monitor fleets](#monitor-a-fleet), [manage saved hosts](#manage-saved-hosts), [configure the running app](#configure-the-running-app) and [control the browser viewer](#control-the-viewer). History queries read a consistent snapshot of the SQLite database on **this Mac**. Queries start no SSH sessions, GUI, background collector or jobs. Run the app to record data. A query can still read earlier sessions after the app quits.

## Get started

The CLI requires MacRes 0.4.0 or later. Agent jobs, workload profiles, `resolve`, `apps`, `explain`, `anomalies` and `efficiency` require 0.5.0. Fleet commands, `--command-hint` and `--ssh-link` require 0.6.0.

The [Homebrew cask](Guide.md#homebrew) links `macres` with the app. For a manual install, use the executable inside the app or link it to a directory already on your `PATH`. Adjust `/Applications` to `"$HOME/Applications"` if you installed there. Skip this step for Homebrew.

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

- Use an SSH alias, hostname, IP address or `user@host`. The default `--source auto` reads macOS or Linux, including the WSL guest. Use `--source windows-wsl` to read Windows through that login. `--source ssh` means the same as `auto`, so you can pass back the `selected.source` that `resolve` or `reserve` returns.
- Use the **exact saved address** for `remove`. If both sources share an address, specify the one to remove. Removal ends monitoring of that entry and preserves its history.
- The CLI edits local configuration. The running app picks up changes on its next checks and may connect or request SSH key approval immediately if monitoring is active. Verify live data separately with `macres swarm now`.
- `--json` reports `would_change` and `changed`. Adding an identical host or removing an absent one succeeds without a write. To change a label, edit the host in MacRes. If another writer changed the saved list, reread it before retrying. Use `--private` for redacted output. It lists **Saved host 1**, **Saved host 2** and so on in saved order. These numbers are not the archive IDs that `--host '#ID'` accepts.

The `containers` flag on each saved host is false by default. Use `swarm containers TARGET --state on|off` with the exact saved SSH destination. Supply `--source` if both sources share an address. Enabling it permits a second SSH session for limited Docker readings **only while inspecting that host**. It can trigger SSH approval. See [machine details](Guide.md#inspect-one-machine).

## Monitor a fleet

An agent can publish one named group of workers, such as an AWS Spot run, from its launcher's existing status feed. Check that `macres swarm --help` includes `swarm sync`. Publish on the monitoring Mac under the same user as the app. Open [Swarm → Fleets](Guide.md#monitor-a-fleet) to watch. The button appears after the first report. All four commands work with the app closed.

```sh
macres swarm list --json
macres swarm sync spot-training --dry-run --json < snapshot.json
macres swarm sync spot-training --json < snapshot.json
macres swarm show spot-training --json
```

Use one publisher and a distinct name per run. A name has 1–32 lowercase ASCII letters, digits or hyphens, cannot begin with a hyphen and cannot be `personal`. MacRes saves the latest report for up to eight fleets with up to 32 workers each.

### Send a full snapshot

Send one JSON object on stdin, at most 64 KiB. The times below are examples. Use the actual times the launcher observed the run and workers, in Unix milliseconds.

```json
{
  "schema_version": 1,
  "label": "Spot training",
  "observed_ms": 1700000000000,
  "ttl_seconds": 300,
  "workers": [
    {"id": "i-example-01", "state": "running", "label": "Shard 1", "progress_pct": 42, "cpus": 4, "cpu_pct": 75},
    {"id": "i-example-02", "state": "pending"},
    {"id": "i-example-03", "state": "running", "observed_ms": 1699999600000}
  ]
}
```

- Include `schema_version: 1`, `observed_ms` and the complete `workers` array. Each worker requires a unique `id` and `state`. Omit unavailable measurements. Unknown fields, invalid values or duplicate IDs reject the entire submission.
- Use a stable instance ID of 1–64 ASCII letters, digits, dots, underscores or hyphens. A replacement gets a new ID even if it takes the same shard. Optional fleet and worker labels allow up to 48 printable characters without surrounding whitespace.
- Use `pending`, `running`, `done`, `failed`, `interrupted`, `terminated` or `unknown`. Use `done` for completed work and `terminated` for a known instance shutdown. Neither implies the other.
- Optional `progress_pct` and `cpu_pct` range from 0 to 100. CPU covers the whole worker. Include a positive integer `cpus` to weight it in the fleet total. Memory uses `used_ram_bytes` and `total_ram_bytes`. A capacity alone gives no utilization.
- Set worker `observed_ms` for an older observation. It defaults to the fleet time and cannot exceed it. If status is new but telemetry is old, omit the old metrics. The default `ttl_seconds` is 300, adjustable from 10 to 86400. Choose a value longer than the normal reporting interval.

A launcher that already has a complete list of Spot instances can send status alone. This Python example assumes the launcher has mapped its states to the values above.

```python
import json
import subprocess

def publish(observed_ms, instances, *, preview=True):
    snapshot = {
        "schema_version": 1,
        "observed_ms": observed_ms,
        "workers": [{"id": row["instance_id"], "state": row["state"],
                     "observed_ms": row.get("observed_ms", observed_ms)}
                    for row in instances],
    }
    command = ["macres", "swarm", "sync", "spot-training", "--json"]
    if preview:
        command.append("--dry-run")
    result = subprocess.run(command, input=json.dumps(snapshot), text=True,
                            capture_output=True, check=True)
    return json.loads(result.stdout)
```

Check `added`, `removed` and `would_change` in the preview. Apply the same observation with `preview=False`, then publish a new snapshot on each successful poll. A preview never writes. A successful apply returns `changed`. Replaying identical content in any worker order leaves the observation time intact. A different report needs a strictly newer timestamp. MacRes rejects observations over 30 seconds ahead of this Mac.

### Report worker processes

A worker may include a `processes` array for [Tasks and process trees](Guide.md#tasks-across-machines). Report only the jobs you supervise. Keep the whole snapshot within 64 KiB, with at most 256 processes per worker. The receiver sorts them by PID. Omit the field for a status-only worker.

The following two worker objects belong in the same `workers` array. The first dispatches the second, which is loading data. Their costs add up to 12.04 CPU cores and 2 GiB of RAM.

```json
[
  {
    "id": "driver", "state": "running", "cpus": 4,
    "processes": [
      {"pid": 42, "ppid": 0, "start_ticks": 110, "name": "ssh",
       "cpu_pct": 1, "memory_bytes": 16777216,
       "launcher": {"agent": "Claude", "session": "build-47"},
       "task": "Load training data", "ssh_link": "gpu-1"}
    ]
  },
  {
    "id": "gpu-1", "state": "running", "cpus": 24,
    "processes": [
      {"pid": 42, "ppid": 0, "start_ticks": 34, "name": "python3",
       "cpu_pct": 50, "memory_bytes": 2130706432,
       "launcher": {"agent": "Claude", "session": "build-47"},
       "task": "Load training data", "ssh_link": "gpu-1", "command_hint": "load_data.py"}
    ]
  }
]
```

- Give every process a positive unique `pid`, `ppid` (0 for a root or unknown parent), positive `start_ticks` and an executable basename `name` up to 63 bytes. Keep the start value stable for a process's lifetime. Use a single comparable clock within a worker. A new process reusing a PID needs a new start value.
- Optional `cpu_pct` is a percentage of the entire worker. Include worker `cpus` to convert it to cores. Report `memory_bytes` for the process itself. Do not include its children in either measurement.
- Put `launcher` on the root of the work you report. Use 1–48 printable characters per field without leading or trailing whitespace, slashes, backslashes or vertical bars. The same agent and session identify a run inside this fleet only. Add a printable `task` label up to 120 characters to distinguish assignments. Use the same label on every contributing branch.
- `ssh_link` requires a launcher on the same process. Use one distinct label per SSH dispatch as described [below](#link-an-ssh-job). A known `command_hint` can identify an operation. The [accepted executable and token pairs](../src/process/activity.rs) are deliberately limited. Never send raw commands, environment variables, paths or credentials.
- `swarm show NAME --json` includes the submitted rows and a process count. `--private` keeps only the count. The next complete snapshot replaces the rows. Process reports do not change worker-level utilization or placement.

### Read and retire reports

- `list` returns `fleets[]` summaries. `show NAME` adds `fleet.workers[]`. Check `fresh` on both the fleet and its rows. `states` includes the last reported states of stale workers. Only `fresh_running` workers can contribute to load. `contributors.cpu` and `contributors.ram` count the workers measured for each total. Missing readings are null.
- Omitted workers disappear on the next sync. Their absence says nothing about termination. If a poll fails or returns only part of the roster, skip that sync. Send `"workers": []` only for a confirmed empty fleet.
- When the publisher has stopped, preview `macres swarm forget spot-training --dry-run` and remove the local report with `macres swarm forget spot-training`. This also clears its timestamp. A later sync can recreate it. No fleet command starts or terminates an instance.
- A missing `show` exits 2. For exit 3 check the JSON `reason`. Retry a `busy` lock, reread the fleet after a timestamp `conflict`, or check file permissions and contents for `storage`. Exit 1 distinguishes invalid input (`invalid_input`) from a full eight-fleet store (`limit`). Empty lists and forgetting an absent fleet succeed.

The owner-only file `~/Library/Application Support/MacRes/Fleets/reports.json` is unencrypted. Software running under your account can read or change it. Keep credentials, paths, prompts and command lines out of reports. `--private` omits names, IDs and labels from output. Fleets stay outside SSH configuration, recorded history, the browser viewer, job placement and reservations. MacRes never needs provider credentials or worker access for this workflow.

## Choose a theme

MacRes 0.6.2 and later can [change the theme and companion](Themes.md) whether or not the dashboard is open. To check an older install, run `macres --version` first. You can also [install the theme skill](Themes.md#install-the-local-theme-skill) from the app bundle.

```sh
macres theme list --json
macres theme status
macres theme set studio --dry-run
macres theme set studio
macres theme status --json
```

Use a key (`night`, `expanse`, `winamp`, `macos`, `studio` or an installed local ID), a quoted display name (`"Winamp Classic"`) or a guide name (`Quill`). Matching ignores case. Built-in names have priority. Use the local ID when names overlap.

`set` applies the theme in the running window and saves it for future launches. If MacRes is closed, it saves the choice without opening a window. Tile arrangement, guide visibility, recording and sharing stay unchanged. `--dry-run` reports the proposed switch without applying it. For a temporary window, launch `macres --theme studio`.

### Create and install local packs

```sh
macres theme new harbor --base studio
macres theme validate harbor
macres theme set harbor --dry-run
macres theme set harbor
macres theme status --json
```

- `new ID` copies a built-in [theme pack](../themes/) into `~/Library/Application Support/MacRes/Themes/ID`. The default base is `night`. Add `--out "/path/to/new folder"` to create a portable draft outside the library. Edit `theme.json` and any referenced PNGs, validate, then repeat `set ID` to reload the changes.
- `validate ID` checks an installed theme. Use `validate ./folder` or `validate /path/to/file.json` to check a draft. A bare directory name can be interpreted as an installed ID. Use the `./` prefix to make the path explicit.
- `install ./folder --dry-run` checks a proposed import. Repeat without `--dry-run` to copy the manifest and only the PNGs it references. A standalone JSON file is also accepted. `new` and `install` leave your selection alone and refuse to overwrite a directory.

All theme commands accept `--private` and `--json`. `list` returns the presets and valid local packs in `themes`, any broken packs in `issues` and the supported `theme_schema`. `validate` returns `warnings` for low contrast. A local theme’s `revision` changes with the JSON or a referenced image.

Status returns the live `theme`, its `guide`, the next launch’s `saved_theme` and whether MacRes is `running`. A launch override or a missing pack can make the two theme fields differ. With MacRes closed, `fallback: true` indicates an unavailable saved pack. With MacRes running, compare `status` and `validate` revisions to check for unapplied edits. A dry run returns the proposed `theme`, `would_change` and `changed: false`. Reapplying the same saved revision leaves the settings file untouched.

Exit 1 indicates invalid input or a malformed pack. Exit 2 indicates a refused operation, such as an occupied destination or incompatible running version. Exit 3 means MacRes could not confirm the result. Check `macres theme status` before retrying. An unconfirmed live change never falls back to editing preferences.

## Configure the running app

Use the account running MacRes. `settings status` reads the current app. `configure --dry-run` shows the proposed state, `would_change` and `changed` without writing or connecting. Omit `--dry-run` to apply the chosen fields in one edit. Check `status` after a timeout. Keep the app open for these commands.

```sh
macres settings status --json --private
macres settings configure --theme expanse --dry-run --json
macres settings configure --interval-ms 5000 --view swarm --dry-run --json
macres settings configure --interval-ms 5000 --view swarm --json
macres settings configure --view this-mac --json
macres settings configure --advisor on --byte off --dry-run --json
```

| Option | Effect |
| --- | --- |
| `--interval-ms 500\|1000\|2000\|5000` | Set a single sampling interval for the local and remote resource graphs. |
| `--view this-mac\|swarm` | Switch the live dashboard for this session. Pause stays in effect. Close any open dialog first. |
| `--theme ID` | Apply and save a [theme and companion](Themes.md). Keeps the current view and visibility of the guide. |
| `--monitor swarm\|always` | Monitor saved SSH hosts in Swarm only or continuously while the app runs. Opening Swarm or selecting `always` may trigger SSH approval. |
| `--recording off\|load\|processes` | Stop new writes, record load only or also retain sampled leaders for seven days. Existing history remains. |
| `--advisor on\|off` | Enable local advice and App Patterns. Defaults to off. Turning it off clears the in-memory journal and questions. Charts, recording and reports continue. Close dialogs first. |
| `--byte on\|off` | Show or hide the guide panel. Showing it requires Advisor. Hiding it keeps analysis running. Close dialogs first. |
| `--local-containers on\|off` | Control this Mac’s machine detail. The local Containers tab works independently. |

Use `--advisor on --byte off` to start analysis with the panel hidden. Enabling Advisor alone opens the panel on wide dashboards. Repeating the command respects a panel hidden with `B`. The JSON field `advisor` reports the master setting. Older apps omit it.

Theme selection requires MacRes 0.6.2 or later. The JSON response includes the `theme` key, the companion’s name in `guide` and the existing `byte` visibility flag. If the running app predates theme support, `theme` and `guide` are `null`. For a one-launch preview, pass [`--theme` to the app executable](Guide.md#launch-options).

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
- `--min-coverage 80` requires at least 80% of the requested duration for CPU and **each requested resource**. Over 15 minutes that means 12 observed minutes. The default for plain `place` without a profile is zero so new sessions can return candidates after the first measured interval.
- Results are sorted by the smaller of current and recent average spare cores, adjusted for [active holds](#agent-board). The command does not reserve capacity. Check the operating system, toolchain and access you need before launching a job.
- Known nested guests are excluded from placement unless explicitly selected with `--host`. The [Swarm guide](Guide.md#add-a-host) explains guest detection.

For a quick look at the whole fleet, `load --since 1m` through `load --since 60m` returns both current readings and recent statistics. Use `now` for the smallest current snapshot.

### Resolve a destination

`place` is a shortlist. `resolve` chooses a single destination using **current load, recent load and past intervals of the requested length**. Both are read-only. To check a 20-hour job with two logical CPUs and 10 GiB of available RAM, run the first command below.

```sh
macres swarm resolve --cores 2 --ram-gib 10 --duration 20h --json
macres swarm resolve --profile rust-build --duration 45m --json
macres swarm place --profile python-heavy --cores 6
macres swarm efficiency --profile local-llm --since 7d
```

| Preset | Logical CPUs | Available RAM | Free system volume |
| --- | ---: | ---: | ---: |
| `rust-build` | 4 | 8 GiB | 20 GiB |
| `python-heavy` | 4 | 16 GiB | 10 GiB |
| `local-llm` | 8 | 32 GiB | 40 GiB |

Explicit `--cores`, `--ram-gib` and `--disk-gib` replace the corresponding preset values, including zero. Use `--disk-gib 0` to skip the system volume check. Each profile is a starting estimate. Verify architecture, GPU, software, workspace space and permission to run the job separately.

- **Current check.** Profiles, `resolve` and `reserve` default to 80% recent coverage over 15 minutes. Change that check with `--since` and `--min-coverage`. Resolution requires a positive resource request, a fresh reading and a current saved destination or this Mac. Known guests, removed hosts and stale readings are ineligible. Pin to a specific machine with `--host '#2'`.
- **Available resources.** `spare_cores`, `available_ram_gib` and `free_disk_gib` reflect live and recent readings after existing holds, before the proposed job. A missing optional resource is null. `place` also includes the raw measurements under `latest`.
- **Duration check.** Use `--duration` from 1m to 7d. MacRes walks back from the last closed UTC minute across up to 30 days of stored minutes. Non-overlapping intervals stop at the oldest measurement. Only full intervals count. Every minute needs at least 48 observed seconds of CPU and each requested counter. It must meet average spare CPU and minimum available RAM and free disk. An observed failure fails its interval. A gap leaves an otherwise successful interval unknown. Short spikes can still be hidden by a minute average.
- **Evidence.** A candidate needs at least three assessed intervals and matches in at least 80% of all full intervals, including unknowns in the denominator. `history` reports `matched`, `failed`, `unknown`, `full_windows`, `matched_pct`, `longest_fit_minutes` and `measured_minutes`. With no full interval, `matched_pct` is null. The observed share describes past conditions. It cannot predict or guarantee future capacity. A conservative [ranking score](SwarmAnalytics.md#design-choices-and-references) favors stronger evidence, with current headroom breaking ties.
- **Result.** A successful `place` lists matches in `hosts[]`. For `resolve`, check exit status and `selected`. A match returns `selected.target` and `selected.source`. The source is `local` for this Mac, `ssh` for the configured login or `windows-wsl` for Windows via WSL. A saved login can be an alias or `user@host`. Never interpret the display name as a command. `--private` omits targets. Without a match, exit 2 gives `selected: null`, a reason and any candidate evidence. Possible verdicts include `insufficient_history`, `insufficient_coverage` and `low_fit`. A 20-hour job needs at least 60 hours of evidence before three complete intervals are possible.

### Use the skill across projects

Check `command -v macres`, `macres --version` and `macres swarm --help` in your agent’s shell. Look for `swarm board` and `swarm start` for jobs or `swarm sync` for fleets. The CLI ships with the app. The [MacRes skill](../.agents/skills/macres) is an optional set of instructions.

Copy the `macres` skill folder from the matching source release to the location your client reads. If several clients share this Mac, you can keep one copy and link the other paths to it.

| Client | User skill directory |
| --- | --- |
| Codex | `~/.agents/skills/macres` |
| Claude Code | `~/.claude/skills/macres` |
| Antigravity CLI (agy) | `~/.gemini/config/skills/macres` |

Start a new session in another project and ask “Use MacRes to read the agent board.” Skills give agents instructions. They do not start monitoring or report every process automatically. Agents must use the same monitoring Mac and user profile to coordinate. Board writes require access to `~/Library/Application Support/MacRes/History`. If a workspace sandbox denies a write, request permission for that command. Do not grant access to the entire home directory.

### Agent board

Use **Swarm → Agents** or `macres swarm board`. The board belongs to one macOS user profile on the Mac doing the monitoring. Agents on other machines must report through that same profile to coordinate. Every entry is a declaration. MacRes does not verify a PID on a remote host, run commands, suspend jobs or enforce allocations.

**Just record a job.** After launching it, specify its host by archive ID or unique display name. Use the executable name and the PID on that host, if known. The example below is a declaration with no resource hold.

```sh
macres swarm start --host '#2' --process cargo --pid 4178 \
  --agent Ada --session build-47 --task "Compile workspace" \
  --why "Check the macOS build before review" --json
macres swarm board --json
```

**Claim first if needed.** Only reserve if the agent can check in while supervising the job. A single blocking call can outlast the lease. Use `reserve` with the same resource options as `place`. Add `--duration` to require historical evidence. An earlier resolution is never a hold. MacRes reads past measurements before locking the board, then rechecks the latest reading, connection session, saved destination and other claims under the lock. If a host changed during the check, retry to use a new snapshot.

```sh
macres swarm reserve --cores 2 --ram-gib 10 --duration 20h \
  --agent Rae --session model-8 --task "Score sample set" \
  --why "Compare two model versions" --json
```

On success use the returned `selected` destination, save `job_id` as `JOB` and use it for this job only. If launching fails, finish the reservation. When the process starts, attach it once. Use the actual name and PID for the job.

```sh
macres swarm start "$JOB" --process python --pid 2714 --json
macres swarm renew "$JOB" --json
macres swarm finish "$JOB" --json
```

| State | Meaning |
| --- | --- |
| `reserved` | A claim exists but the agent has yet to report a process. |
| `started` | The agent reported a process. A direct start has zero requested resources. |
| `unconfirmed` | No check-in for 120 seconds, or two hours for an entry that holds nothing. Any hold is gone. The process may still be running. |
| `finished` | The agent explicitly closed the entry. All holds are released. |

- **Contract.** Supply `--agent` for who, `--session` for a non-secret session label, `--task` for the work and `--why` for its purpose. Each field and the process name accept up to 120 printable characters. Keep credentials, prompts, private paths and command lines out of these labels. The process and optional positive PID cannot be replaced after starting. A reservation with a duration includes `job.duration_minutes` as its planned length. `board --json` includes the nested `job` fields, `host_id_at_claim`, display name when available and lifecycle timestamps. The host ID can be reused after a history clear. MacRes matches holds by a separate stable host key.
- **Liveness.** Renew a reservation every **45 seconds** only while supervising the job. `--duration` is a fit check. It never extends the 120-second lease. A direct start blocks no capacity, so it stays `started` for two hours after its last check-in. Renew it only if the job runs longer. MacRes 0.6.0 and earlier still show it as unconfirmed after 120 seconds. Finishing works even for a recently expired entry. An expired job cannot be restarted or renewed. The lease uses elapsed time, including sleep. A different boot identifier invalidates a claim. If a sandbox withholds the identifier, MacRes also checks that elapsed and calendar time agree within five seconds. A large clock adjustment can mark such a job unconfirmed early. The elapsed time limit still applies. If the process is still running, verify it before reporting a new entry. Never launch a duplicate solely because a check-in was missed.
- **Headroom.** `place`, `resolve`, `reserve` and Byte's placement advice subtract pending claims, including a 30-second startup allowance. After that, MacRes takes the smaller of measured spare capacity minus pending claims and the resource budget minus all active claims. The CPU budget is the logical core count. For RAM and disk, the first active claim on each resource uses the lower of the live amount and recent minimum as its budget. Overlapping claims keep that ceiling until all claims on that resource end. This leaves room for a job that allocates memory gradually and avoids permanently counting the same use twice. An early low reading can limit placement even after other work finishes. External workloads can still compete with a claimed job. Reported history remains unchanged.
- **Storage.** The owner-only `History/leases.json` is separate from SQLite and survives **Clear history**. Up to 128 entries are retained. Inactive entries disappear after 24 hours or earlier if space is needed. On a full board, a direct start with no check-in for 120 seconds can also make room. A later write removes old records from disk. Use `macres swarm board --clear-inactive` to remove all finished and unconfirmed records now while keeping active entries. The board is unencrypted. Other programs under your account can read or modify it.
- **Sharing.** `board --private` omits personal fields, IDs of jobs, process names, PIDs and host labels. A successful write returns its `job_id` even in private output so the agent can finish it. The browser viewer never receives the agent board.

If the board cannot be read, MacRes refuses to place new work. Check the CLI version and the owner and permissions of the History folder before retrying. Keep `leases.json` intact. Replacing it would lose all active holds, and recorded processes could still be running.

### Link an SSH job

Check that `macres swarm --help` includes `--ssh-link`. Use the same monitoring Mac and user profile for both declarations. After launching a job, record the actual SSH client and the actual supervised worker on its own host. The example assumes `CLIENT_PID` and `WORKER_PID` are known and `#2` is the intended destination in `macres swarm now --json`.

```sh
macres swarm start --host 'This Mac' --process ssh --pid "$CLIENT_PID" \
  --agent Claude --session build-47 --task 'Load training data' \
  --ssh-link gpu-1 --why 'Dispatch the training input job' --json
macres swarm start --host '#2' --process python3 --pid "$WORKER_PID" \
  --agent Claude --session build-47 --task 'Load training data' \
  --ssh-link gpu-1 --command-hint load_data.py --why 'Prepare input batches' --json
```

Keep both returned job IDs private. Finish each when its process ends. Renew a direct start before two hours pass, or a reserved job every 45 seconds. Use `swarm start "$JOB"` with the process and optional hints instead of a duplicate declaration for a reserved job.

The desktop matches an active declaration by stable host, PID and exact executable name. It pins the first matching process start while the view is open. The agent and session identify the run. Use the same `--task` to sum one assignment across machines. Use different task names for different assignments within a run. Give every independent run a unique session. Labels are advisory and do not authenticate a caller.

`--ssh-link` is optional and needs `--pid`. Match a 1–48 character label of ASCII letters, digits, dots, dashes or underscores on exactly one outgoing `ssh` client and one supervised remote process. Different parallel dispatches need different labels. If the exact pairing is unknown, leave it out. The grouping uses an explicit shared ID, following the [context propagation principle](https://opentelemetry.io/docs/concepts/context-propagation/). [OpenSSH connection sharing](https://man.openbsd.org/ssh_config.5#ControlMaster) allows several sessions to use one transport.

`--command-hint` also needs `--pid`. Use one recognized token such as `test` for `cargo` or `train.py` for `python3`. Omit it when uncertain. The board includes accepted hints, activity labels and link IDs in ordinary JSON. Private output omits them. Use a matching app and CLI build for these optional fields because older readers can reject unknown fields in the local files.

## Query history

| Command | Default period | What it returns |
| --- | --- | --- |
| `now` | Most recent | Last sample for each known host, its age and state, plus totals for fresh hosts. |
| `load` or no command | 15 minutes | Per-host averages, peaks, headroom, bytes transferred and coverage. Includes current readings and combined totals. |
| `place` | 15 minutes | Fresh hosts that meet the requested capacity and coverage. |
| `top` | 60 minutes | Up to ten sampled executable names per host, ordered by accumulated CPU in retained observations. Requires process recording during the selected interval. |
| `apps` | 1 hour | Eight most frequent saved CPU leaders, with per-host samples, CPU and RAM comparisons. |
| `explain` | 15 minutes | Short recap, sampled apps and the strongest CPU jump and disk peak per host. |
| `anomalies` | 24 hours | Each host’s sharpest qualifying one-minute CPU rise above the preceding five minutes. |
| `efficiency` | 7 days | Observed utilization, spare and busy core-hours and minutes meeting the requested profile, defaulting to `rust-build`. |
| `report` | 7 days | Per-host and combined results by UTC hour. Choose `--by minute`, `--by hour` or `--by day`. |
| `runs` | 7 days | Recording runs, version, heartbeat, end time, state and dropped observation count. |
| `sessions` | 7 days | Per-host monitoring sessions, parent run, last observation, end time and reason. A restart or reconnect can create several sessions within one minute. |

`apps`, `explain`, `anomalies` and `efficiency` use the last closed minute and accept intervals of up to seven days. They exclude nested observations. Each returns `summary`, `swarm` and `hosts[].summary`. See [how to interpret saved names, events and gaps](SwarmAnalytics.md#read-the-report).

```sh
macres swarm apps --since 1h
macres swarm explain --since 15m --json
macres swarm anomalies --since 24h --host '#2'
macres swarm efficiency --since 7d --profile python-heavy --json
```

Use `--since` with a whole number and `m`, `h` or `d`. A bare number means minutes. The minimum is one minute and the maximum is 3,650 days. Process queries cover at most seven days. Report intervals are limited to 10,080 bucket widths per host. Minute reports must fit within the recent 30 days. UTC boundaries may create partial first and last buckets.

To reproduce a particular week, supply the **exclusive** end date. For example, this reads Monday 7 September through Sunday 13 September 2026, if recorded.

```sh
macres swarm report --since 7d --until 2026-09-14 --by day --json
```

`--host` accepts a case-insensitive display name or a quoted `'#ID'` on the history queries above except `runs`. Use an ID when labels repeat. `--private` masks names and omits processor models in the output. **Host N** uses the archive ID. **Process N** is the same executable name on every host within one response, and can change in the next. Times, capacities, host IDs and activity can still identify a machine.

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
| 2 | No matching data or placement candidates, or an invalid job transition |
| 3 | For queries, the archive or board is unavailable, invalid or busy. Check recording and retry after a sample. For `hosts`, `add` and `remove`, settings may be unreadable, locked or changed. Reread `macres swarm hosts` before retrying. |
| 4 | Unrecognized archive format. Check the installed version before continuing. |

A JSON error includes `error` and `exit_code`. An empty history result uses the regular structure. A successful empty `board` returns exit 0 and `jobs: []`.

## Storage and privacy

MacRes stores `~/Library/Application Support/MacRes/History/swarm.sqlite3` in an owner-only directory. The [schema](../src/archive/schema.sql) separates hosts, app runs, connection sessions, the latest observation, load buckets and sampled processes. A single writer saves the latest reading about every five seconds. It saves the growing minute about every ten seconds, when the minute closes and when a session changes. A one-minute window can therefore miss its most recent seconds. If the disk stalls during shutdown MacRes waits up to 1.2 seconds for the writer. An interrupted exit can lose the last batch. A bounded queue keeps disk delays away from the collectors. Check `runs[].dropped` and coverage for gaps.

- **Load only** is the default. One-minute statistics cover the recent 30 days. Older complete UTC days roll up into hourly statistics per session and remain until cleared. Host labels, platform, processor model and a stable digest of the target are recorded. Without a label the displayed name can contain an address.
- **Load + processes** samples up to five CPU leaders about every five to six seconds and retains up to five names per minute and session. The running recorder prunes old names hourly after seven days. Recording must be active for cleanup to run. No command lines, executable paths, process IDs or SSH keys are written to this archive.
- **Off** stops recording. **Clear history → Delete all** deletes the archive records for every host. If recording stays on, a new run begins with the next complete sampling interval. The separate [agent board](#agent-board), [fleet reports](#monitor-a-fleet), saved SSH destinations, open chart history, exported files and backups remain intact.

The database is local and unencrypted. Other software running as your account can read it. Give agents the CLI output they need. Use the CLI as the stable interface and avoid editing SQLite files, especially while the writer is active. Earlier runs of versions without recording cannot be recovered.
