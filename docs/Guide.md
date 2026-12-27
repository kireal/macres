# Using MacRes

## Install

MacRes runs on Apple silicon Macs with macOS 13 or later. It uses Metal to draw the dashboard. The app includes the sensor code, fonts and artwork.

1. Download the **[disk image](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.dmg)**, open it and drag **MacRes** to **Applications**.
2. Eject the disk image and open MacRes from Applications.
3. Give the first sample a moment. A rate needs two readings before it can appear.

For a portable copy, expand the **[Apple silicon ZIP](https://github.com/kireal/macres/releases/latest/download/MacRes-apple-silicon.zip)** in Finder and open the app in a writable folder. Both packages contain the same app.

## Check your download

Releases are ad hoc signed and have no Apple notarization. macOS may show a warning. See [Apple’s instructions for apps from unidentified developers](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac). Open the app only if you trust its source.

Download [SHA256SUMS.txt](https://github.com/kireal/macres/releases/latest/download/SHA256SUMS.txt) from the same [release](https://github.com/kireal/macres/releases) as your file. In Terminal, go to the folder with your download and run the command for your package.

```sh
shasum -a 256 MacRes-apple-silicon.dmg
```

For the portable ZIP, use `shasum -a 256 MacRes-apple-silicon.zip`. Compare the full result with the line for that file. If they differ, discard the file and check the release version. When all three packages and the checksum file are together, `shasum -a 256 -c SHA256SUMS.txt` verifies them all.

## Read a chart

Click a panel or press a number from `1` to `6`. Choose **30s**, **1m**, **5m** or **15m** to change the graph history. Hover over a trace to read the value at that time. Detail panels show current, minimum, average and peak readings. Press `Esc` to return.

- **CPU** shows per-core activity and temperature. Hover over a core to see its active frequency when available. E, P and S label efficiency, performance and super cores when the Mac reports these tiers.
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

Press `G` to group executables with the same name. Press `W` to cycle the estimated power column. CPU percentages use total machine capacity. On a ten-core Mac, one completely busy core accounts for 10%. GPU clients can overlap, and process percentages can differ from the device total. macOS may restrict counters for protected tasks.

## Ask Byte

Press `⌘B` to ask a question. Try “What happened in the last 30 minutes?”, “Who was writing to disk?”, “RAM change”, “Energy 1h” or “GPU temperature”. Click **Recap**, **Spikes**, **Top apps**, a highlighted event or a summary reading for more detail. Type `help` for examples.

Byte uses the selected **15 minutes**, **30 minutes** or **1 hour** of local activity. The coverage line shows the observed duration. History begins when you open MacRes. Averages, traffic and energy use elapsed time and exclude pauses and long gaps. **Top apps** counts how long a process led the CPU or GPU readings. That can differ from its total CPU time. A process leading during a spike is a useful place to investigate.

Byte uses local rules without an account or network service. History and questions stay in memory and disappear on exit.

## Controls

| Key | Action |
| --- | --- |
| Space or Command-P | Pause or resume sampling |
| 1–6 or Command-1–6 | CPU, GPU, memory, power, network or disk |
| Command-0 / Command-7 | Dashboard / full process list |
| B / Command-B | Toggle Byte / ask a question |
| F / G | Toggle full list / group by name |
| S / R | Cycle sort key / reverse order |
| W | Cycle estimated CPU, GPU and combined watts |
| Up, Down, Return | Select and open a process |
| / or Command-F | Filter processes |
| P / Control-Command-F | Always on top / full screen |
| Command-comma or F1 | Settings, shortcuts and license notices |
| Escape | Close a panel, clear a search or leave the full list |
| Command-W / Command-Q | Close / quit |

## Settings

Choose a sample interval of 0.5, 1, 2 or 5 seconds. Smooth updates follow the Mac’s Reduce Motion preference by default. Choose Off for fewer redraws. MacRes keeps sampling in the background while the computer is awake. Pause to stop sampling and the network helper. On resume, a fresh pair of samples supplies the first rates.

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

- `--view` accepts `dashboard`, `byte`, `processes`, `cpu`, `gpu`, `memory`, `power`, `network`, `disk`, `settings` and `licenses`.
- `--size WIDTHxHEIGHT` uses logical points. PNGs use the display’s backing resolution.
- `--still` disables motion. `--counters-only` skips optional Apple silicon sensors for that session.
- `--snapshot PATH` saves a PNG and closes the window. `--after` accepts 1–900 seconds and defaults to 10.
- `--private` masks process names, PIDs and selected hardware identifiers in snapshots. Inspect the image before sharing. Capacities, uptime, CPU layout and activity can still be visible.
