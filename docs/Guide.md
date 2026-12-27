# Using MacRes

## Install

MacRes runs on Apple silicon Macs with macOS 13 or later. It uses Metal to draw the dashboard. The app includes the sensor code, fonts and artwork.

1. Download the **[disk image](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)**, open it and drag **MacRes** to **Applications**.
2. Eject the disk image and open MacRes from Applications.
3. Give the first sample a moment. A rate needs two readings before it can appear.

For a portable copy, expand the **[Apple silicon ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip)** in Finder and open the app in a writable folder. Both packages contain the same app.

### Homebrew

Install from the project’s [public tap](https://github.com/kireal/homebrew-tap). Homebrew checks the disk image against the SHA-256 pinned in the [cask](https://github.com/kireal/homebrew-tap/blob/main/Casks/macres.rb).

```sh
brew install --cask kireal/tap/macres
open -a MacRes
```

If you already installed manually, quit MacRes and move any existing copy in the destination folder aside first. Keep the copy you intend to use. A second installation in your own Applications directory can make it difficult to tell which version opened.

To update a Homebrew installation, quit the app and run both commands.

```sh
brew update
brew upgrade --cask kireal/tap/macres
```

To remove it, run `brew uninstall --cask kireal/tap/macres`. Your preferences and saved Mac addresses stay in your Library.

## Check your download

Releases are ad hoc signed and have no Apple notarization. macOS may show a warning. See [Apple’s instructions for apps from unidentified developers](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac). Open the app only if you trust its source.

Download [SHA256SUMS.txt](https://github.com/kireal/macres/releases/latest/download/SHA256SUMS.txt) from the same [release](https://github.com/kireal/macres/releases) as your file. In Terminal, go to the folder with your download and run the command for your package.

```sh
shasum -a 256 MacRes-apple-silicon.dmg
```

For the portable ZIP, use `shasum -a 256 MacRes-apple-silicon.zip`. Compare the full result with the line for that file. If they differ, discard the file and check the release version. When all three packages and the checksum file are together, `shasum -a 256 -c SHA256SUMS.txt` verifies them all.

## Read a chart

Hover over a graph to see the value at the pointer. The readout stays in one place as you move. Click a panel or press a number from `1` to `6`. In the detail view, move or drag across the chart to add a sample column beside the current, minimum, average and peak readings. The time above that column tells you how far back you’re looking. Press `Esc` to return.

Choose **30s**, **1m**, **5m**, **15m**, **30m** or **1h** below the dashboard, inside a panel or in Settings. Until the range fills up, the footer shows how much history is available. The graph range and Byte’s lookback period are independent.

When sampling pauses, the graph holds its position until a fresh reading arrives. The line then connects the measurements on either side. Hover over an interval with no data to see **No sample**. Paused time stays out of the averages.

- **CPU** shows a strip of core meters just above Power. Hover for the load on one core. In the detail view, hover over a core for its active clock when available. E, P and S indicate efficiency, performance and super cores. When the Mac reports temperature, the panel adds a gold graph in degrees Celsius. The two graphs share the sample column. One missed reading leaves the current temperature blank. A second hides the temperature graph.
- **GPU** shows graphics activity, clocks and memory. GPU memory comes from the same unified RAM as app memory. The panel separates GPU device load from time spent in active frequency states.
- **Memory** shows pressure, wired and compressed memory, and swap.
- **Power** shows available meters, fans and battery readings. The label beside the main number shows its scope. Fanless Macs have no fan reading.
- **Network** separates downloads and uploads by interface. **Disk I/O** separates reads and writes by physical drive. Their graphs put the two directions on opposite sides of the center line.

![MacRes CPU panel with a one-minute load chart, temperature and activity for individual cores](CPU.png)

*The CPU example uses simulated activity on a ten-core chip.*

![MacRes GPU panel showing the renderer, tiler, active state, device load and unified memory](GPU.png)

*The GPU example shows simulated device use and memory allocation.*

If temperatures or watts are missing, open **Settings** and check **Apple silicon sensors**. Some Mac and macOS combinations expose fewer sensors. A dash means a reading is unavailable, and zero means the counter reported no activity at the displayed precision. The [measurement notes](Measurements.md) explain how MacRes chooses a meter and what it can still display with sensors disabled.

## Find a process

Use `⌘F` or `/`. Search by name or PID, or combine conditions with spaces. Every condition must match. Click a heading to sort, then click again to reverse. A row opens its details. The arrow keys and Return work too.

| Search | Matches |
| --- | --- |
| `cpu>2 ram>1g` | Over 2% of total CPU and 1 GiB of memory |
| `time>1h` | Over an hour of cumulative CPU time |
| `net>200k` | Over 200 KiB/s of combined network activity |
| `write>1m threads>=4` | Over 1 MiB/s written and at least four threads |
| `gpu>5 gpuw>0.1` | GPU queue use above 5% and estimated GPU power above 0.1 W |

Press `G` to group each app with its helpers. The **Codex** row includes its renderers, CLI, code host and commands launched by Codex. Other Terminal sessions and the main ChatGPT process stay separate. Click a group and choose **Show processes** to follow the individual processes as they start and stop. Clear the filter with **Esc**. Press `G` again to switch grouping.

Use `app:Codex` to match the exact group. For names with spaces, put the app first and quote it, as in `app:"Visual Studio Code" ram>100m`. You can also search by helper name or PID in the grouped view. Resource conditions apply to the totals in the displayed row.

Press `W` to cycle the estimated power column. CPU percentages use total machine capacity. On a ten-core Mac, one completely busy core accounts for 10%. GPU clients can overlap, and process percentages can differ from the device total. macOS may restrict counters for protected tasks.

## Containers

Press `C` to switch between Processes and Containers or `⌘8` to open Containers directly. MacRes looks for a running local Docker engine using the usual sockets for OrbStack, Docker Desktop and Colima’s default profile. No Docker CLI is required.

MacRes only reads data from existing local sockets. It sends no commands to start, stop or change engines or containers. The engine decides whether a request wakes its virtual machine. See [Docker Desktop Resource Saver](https://docs.docker.com/desktop/use-desktop/resource-saver/) for details. Switch back to Processes to stop polling.

Use `⌘F` or `/` to filter by container name, image, engine or the beginning of an ID. Click a heading to sort within each engine. Hover over a row for its full ID, memory limit and available counters. Use the arrow keys and Return to keep its details open. Press `F` to expand the list. The process filter and sort order are preserved when you switch back.

CPU uses **100% per virtual CPU**. A container using two cores can show 200%. Memory excludes inactive file cache when the engine reports it. Disk columns show block reads and writes per second. **PIDs** counts tasks, which can include threads. CPU and disk rates need two samples. A dash marks an unavailable or warming counter. If only some containers return stats, the engine heading shows how many were measured.

![MacRes showing five example containers in OrbStack and Byte identifying the CPU leader](Containers.png)

*This example uses simulated container names and readings.*

Keep the view open and try `Container CPU`, `OrbStack RAM` or `Docker disk writes` in Byte. Byte uses the latest snapshot, with a separate answer for each engine. Pausing freezes it. Leaving the view clears it. See [container data and limits](Measurements.md#containers).

## Swarm

Press `⌘K` or `M` to compare **This Mac** with up to 12 other Macs. Click **Add Mac** or open **Settings → Swarm**. Only the Mac showing the dashboard needs MacRes.

1. On the other Mac, check [Remote Login](https://support.apple.com/guide/mac-help/allow-a-remote-computer-to-access-your-mac-mchlp1066/mac) under **System Settings → General → Sharing**. Limit access to the intended account. Ordinary read access is enough.
2. From this Mac, check that you can log in from Terminal using a trusted SSH key or agent. For example, use `ssh alex@studio.local`. Verify the host fingerprint independently before trusting a new key, then type `exit` to end that session.
3. Enter the same destination in MacRes, such as `alex@studio.local`, `studio` or `192.0.2.10`. An IPv6 address also works. Use an alias in `~/.ssh/config` for a custom port or identity. A display name is optional.
4. Click **Add & connect**. Approve your SSH agent if prompted. When monitoring a nearby Mac, macOS may ask you to allow [local network access](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy). Check **System Settings → Privacy &amp; Security → Local Network** if you previously declined. The first sample sets a baseline. New readings arrive about every two seconds.

![Swarm comparing This Mac with three other Macs](Swarm.png)

*The machine names and readings in this example are simulated.*

The local row stays visible while you scroll. Filter remote rows by address or display name with `⌘F`. Click a heading to sort and a row to inspect its four charts. Hover over a graph to read an earlier sample. Press `F` for a larger list. The six dashboard panels, processes and Byte continue to describe this Mac.

Choose **Disconnect** in a Mac’s detail view to stop that connection for the session. Use **Connect** to resume. **Edit** opens the list of saved Macs. To forget one, choose **Remove**, then **Remove Mac**. Pausing the app freezes the display and closes SSH connections. Leaving Swarm closes them and clears remote history. The next time you open Swarm, saved Macs can reconnect. Your SSH agent may request approval again. While Swarm is selected, monitoring continues in the background, including when MacRes is hidden.

### If a Mac has no readings

| Status | What to do |
| --- | --- |
| Connecting or Sampling | Allow time for your agent and the first two readings. |
| Delayed or Offline | Check sleep, DNS, network or VPN, and Local Network permission for MacRes. Temporary connection failures retry with increasing delays, up to one minute. |
| Slow link | Several intervals were missed in a row. Check the network or VPN and choose **Retry** when the connection stabilizes. |
| SSH refused or No address | Check Remote Login and the SSH name from Terminal. |
| Verify key or Key changed | Confirm the Mac’s identity with its owner before updating trust in Terminal. |
| Key locked, Login failed or No response | Check the account and SSH agent, then choose **Retry**. MacRes cannot answer password prompts. |
| Unsupported or Unreadable | Check that SSH can run the standard macOS shell and tools. See [Swarm measurements](Measurements.md#swarm). |

MacRes uses the system SSH client and your existing [SSH configuration](https://man.openbsd.org/ssh_config). Use only trusted destinations and configurations. There is no network scan or broadcast. The other Mac runs a temporary read-only sampler. It returns aggregate counters without process names or arguments. MacRes saves addresses and labels in `~/Library/Application Support/MacRes/swarm.json`. Passwords, keys and remote readings are never saved by MacRes. If the file cannot be read, check it and reopen MacRes. The app leaves unreadable files untouched.

## Ask Byte

Press `⌘B` to ask a question. Try “What happened in the last 30 minutes?”, “Who was writing to disk?”, “RAM change”, “Energy 1h” or “GPU temperature”. Click **Recap**, **I/O bursts**, **Top apps**, a highlighted event or a summary reading for more detail. Type `help` for examples.

Byte uses the selected **15 minutes**, **30 minutes** or **1 hour** of local activity. The coverage line shows the observed duration. History begins when you open MacRes. Averages, traffic and energy use elapsed time and exclude pauses and long gaps. **Top apps** counts how long a process led the CPU or GPU readings. That can differ from its total CPU time. A process leading during a spike is a useful place to investigate.

Byte uses local rules without an account or network service. History and questions stay in memory and disappear on exit. A disk leader’s total counts only the intervals it led. An asterisk marks incomplete coverage.

Move the pointer across Byte’s desk, hover over the mug or plant, or click Byte to say hello. A selected answer stays on its topic when Byte waves. Click the bubble to return to automatic observations. Set smooth updates to Off if you prefer a still desk.

### App patterns

Press `⌘9` or open **App Patterns** in Byte. Choose **15 min**, **30 min** or **1 hour**. Click a row to see what changed for that process and its PID. Click the tab again to cycle through findings. **Highlights** returns to the whole Mac. Individual process details also show a pattern when one is available.

| Ask Byte | What Byte looks for |
| --- | --- |
| `Which apps are growing?` | A steady rise in CPU or memory use across at least three minutes |
| `CPU bursts 30m` | Repeated spikes separated by quieter periods |
| `Who is using a lot of RAM?` | High recent memory use |
| `Sustained GPU load` | GPU queue activity over at least a minute |
| `Heavy disk writes` or `Bandwidth hogs` | Measured writes or combined network traffic |
| `CPU for Final Cut Pro` or `PID 1234` | Patterns for a named executable or one process instance |

Use the name from Processes. Names with spaces work. Add a PID to distinguish helpers with the same name. A specific question can find results beyond the short list. Repeat a question to cycle through matches. The selected finding follows its process when rankings change. Rising RAM use can reflect a cache or a larger workload. It does not prove a memory leak.

Byte checks about every ten seconds. Some findings can appear after 15–30 seconds. Sustained activity and bursts need at least a minute. A pause breaks a trend. The overview shows up to twelve findings across different apps and metrics. **Partial list** means the 2,048-process tracking limit was reached during the selected window. [How Byte detects patterns](Sources.md#app-patterns).

## Controls

| Key | Action |
| --- | --- |
| Space or Command-P | Pause or resume sampling |
| 1–6 or Command-1–6 | CPU, GPU, memory, power, network or disk |
| Command-0 / Command-7 | Dashboard / full process list |
| C / Command-8 | Toggle Containers / open Containers |
| M / Command-K | Toggle Swarm / open Swarm |
| Command-9 | Open App Patterns |
| B / Command-B | Toggle Byte / ask a question |
| F / G | Toggle full list / group by application |
| S / R | Cycle sort key / reverse order |
| W | Cycle estimated CPU, GPU and combined watts |
| Up, Down, Return | Select a process, container or Mac and inspect it |
| / or Command-F | Filter the active list |
| P / Control-Command-F | Always on top / full screen |
| Command-comma or F1 | Settings, shortcuts and license notices |
| Escape | Close a panel, clear a search or leave the full list |
| Command-W / Command-Q | Close / quit |

## Settings

Choose a sample interval of 0.5, 1, 2 or 5 seconds. **Smooth updates** animates charts and meters. **Byte reactions** controls the portrait separately. Both follow the Mac’s Reduce Motion preference when set to **System**. Turn smooth updates off and leave reactions on to keep Byte responsive between readings, even at five-second intervals. MacRes keeps sampling in the background while the computer is awake. Pause to stop sampling, the network helper and any Swarm connections. On resume, a fresh pair of samples supplies the first rates.

MacRes saves preferences on normal exit in `~/Library/Application Support/MacRes/preferences.ini`. The file holds only display and sampling choices.

## Launch options

To start an installed copy from Terminal, use its executable directly.

```sh
app=/Applications/MacRes.app/Contents/MacOS/MacRes
"$app" --view processes --size 1440x850
"$app" --still --counters-only
"$app" --snapshot "$HOME/Desktop/MacRes.png" --private --after 30
```

Adjust the path if you installed the app in your own Applications folder. For a local build, set `app=dist/MacRes.app/Contents/MacOS/MacRes`.

- `--view` accepts `dashboard`, `byte`, `patterns`, `processes`, `groups`, `containers`, `swarm`, `swarm-settings`, `cpu`, `gpu`, `memory`, `power`, `network`, `disk`, `settings` and `licenses`.
- `--view groups` opens the dashboard with application grouping on and leaves saved preferences untouched.
- `--size WIDTHxHEIGHT` uses logical points. PNGs use the display’s backing resolution.
- `--still` starts with chart motion and Byte reactions off. `--counters-only` skips optional Apple silicon sensors for that session.
- `--snapshot PATH` saves a PNG and closes the window. Snapshots always skip saved Swarm hosts and SSH connections, even without `--private`. `--after` accepts 1–900 seconds and defaults to 10. Choose an existing folder you can write to. If macOS asks for access to an external drive, you can save the snapshot in your home folder instead.
- `--private` masks app and process names, PIDs, container and engine identifiers, image names, status messages and selected hardware labels in snapshots. It preserves group counts and totals and omits App Patterns. Inspect the image before sharing. Capacities, uptime, CPU layout and activity can still be visible.
