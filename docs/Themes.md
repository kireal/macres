# Themes and companions

In **MacRes 0.6.2** or later, press `⌘,` or `F1` to open [Settings](themes/terminal-settings.webp). Choose a portrait under **Theme**. MacRes saves the choice and changes the dashboard, detail panels, charts and companion immediately, even while paused. **Night Pixel** is the default.

You can also [choose a theme from the CLI](CLI.md#choose-a-theme) or [install the local theme skill](#install-the-local-theme-skill). The skill works with the app open or closed.

## Compare the designs

Open [the gallery](themes/index.html) from a local copy of the repository. On macOS, run `open docs/themes/index.html` from the repository root. The entire gallery travels with the `docs/themes` folder.

Start with [Terminal and Winamp Classic](themes/index.html#terminal/dashboard/winamp). Drag the divider or focus it and use the arrow keys. Both sides show the same simulated workload. The **Full size** links open the original captures.

- Press `1`–`5` to change the first theme and `C` to toggle **Compare**. Use the menu for the second theme or the arrows between the names to swap sides.
- Under **Dashboard**, switch between **Default**, [Edit Layout](themes/index.html#terminal/edit) and [Rearranged](themes/index.html#terminal/layout). These are previews. To move your own tiles, [edit the layout in MacRes](Guide.md#arrange-tiles-on-this-mac).
- Try **Compact** at 740 × 480, or choose **Details** and switch between all six instruments. The address keeps your theme, view and comparison partner so you can bookmark a pairing.
- Open **Companions** and select **Busy CPU** to see how two guides explain the same four minutes of activity.

| [Night Pixel · Byte](themes/night.webp) | [Expanse · Vega](themes/expanse.webp) |
| --- | --- |
| [![Byte at a desk under a pixel skyline, beside six dark charts](themes/night.webp)](themes/night.webp) | [![Vega on an orbital bridge, cyan instruments and orange GPU trace](themes/expanse.webp)](themes/expanse.webp) |
| The original skyline, pixel lettering and mint meters keep the familiar default. Byte points out the busy app and how long it led. | A ship crosses the horizon above angular panels. Vega gives short flight briefings with the measured threshold and duration. |
| **[Winamp Classic · Riff](themes/winamp.webp)** | **[macOS · Mica](themes/macos.webp)** |
| [![Riff at the turntables beside six segmented LED history charts](themes/winamp.webp)](themes/winamp.webp) | [![Mica by a sunny window, with rounded white panels and blue controls](themes/macos.webp)](themes/macos.webp) |
| Inset displays, silver controls and six equalizer-style charts recall a classic player. Riff calls out who topped the chart. | A light workspace with continuous meters and a coastal sunrise. Mica, a cat at a sunny desk, describes busy stretches in everyday language. |

## Terminal and Dash

[![Terminal dashboard with a shell prompt, numbered panels, block histories and Dash the fox](themes/terminal.webp)](themes/terminal.webp)

Terminal takes its cues from macmon in Ghostty. A small prompt, JetBrains Mono text and numbered borders frame the readings. The numbers match the `1`–`6` instrument shortcuts, even after you move the tiles. Dash, the fox at the keyboard, gives short status reports. Try “status 15m” or “top apps”.

Read each solid block as the time-weighted average for that slice of history. A thin mark preserves a brief peak above the block. Empty space means no sample, while a hairline at the baseline records zero. CPU and GPU load use mint for the lower third, amber for the middle and coral for the upper third of 0–100%. The colors follow actual utilization even when the chart zooms in on a quiet period.

Network and disk mirror the two directions about zero. When readings overlap on the same side, MacRes keeps curves so you can follow each one. Switching themes preserves your tile positions, sizes, hidden tiles, time window and sort order.

## Read Winamp Classic charts

On the [Winamp dashboard](themes/index.html#winamp/dashboard), read the columns from left to right. **Now** is at the right edge. The green-to-red display in the header shows CPU history over the selected range. The six charts below use a separate color for each measurement.

- **Lit segments** show the time-weighted average for that column. A bright tick marks its highest reading. A short burst can leave a high tick above a low bar. Point at the tick to inspect the reading and its time.
- **A tick at zero** means MacRes measured zero. A dark column with no tick means there was no reading. Missing time stays out of the average.
- **CPU, GPU, memory and power** use green, cyan, blue and gold. Open [CPU](themes/index.html#winamp/cpu) to compare load with temperature in separate meters when a sensor is available.
- **Network and Disk I/O** share a center line between directions. Downloads and reads rise above it. Uploads and writes extend below it. Both directions use the same scale.

| [Network · two directions](themes/index.html#winamp/network/night) | [Power · three readings](themes/index.html#winamp/power) |
| --- | --- |
| [![Lime download bars above zero and pink upload bars below](themes/winamp-network.webp)](themes/winamp-network.webp) | [![Gold system, green CPU and cyan GPU power curves on a common watt scale](themes/winamp-power.webp)](themes/winamp-power.webp) |
| A peak on either side marks activity in that direction. [Disk I/O](themes/index.html#winamp/disk) uses the same layout for reads and writes. | When several readings overlap, MacRes keeps curves so you can follow each one. This also applies to [GPU](themes/index.html#winamp/gpu) and [Memory](themes/index.html#winamp/memory) when they show multiple series. |

In the app, press `1`–`6` to open a panel and `Esc` to return. The table reports the original readings. Switch themes while paused to examine the same moment as bars or curves.

## Meet the guides

Press `B` to show or hide the current guide. Press `⌘B` and ask “Who are you?” or address a question to the guide, such as “Vega, CPU peak”. **Recap**, **Briefing**, **Replay**, **Summary** and **Status** all ask for the same overview.

- Click the portrait during automatic updates for an introduction. Click the speech bubble to resume updates. If you selected a reading or asked a question, the portrait can react while your answer stays visible.
- Switch themes with a draft or an answer open. MacRes keeps the text you typed, the topic and the time window. The new companion uses the same local observations and calculations.
- Control portrait motion separately from chart motion in Settings. **System** follows Reduce Motion. Pause freezes readings and lets the guide rest.
- If you enable the [browser viewer](Viewer.md), Explore follows the Mac’s theme and companion. Mirror shows the rendered window. The gallery works offline and never connects to your Mac.

## Install the local theme skill

MacRes includes [macres-theme](../.agents/skills/macres-theme/SKILL.md) in the app bundle. For Codex, copy the skill once to your user skills folder. Adjust the path if you keep MacRes in `~/Applications`.

```sh
mkdir -p "$HOME/.agents/skills"
cp -R "/Applications/MacRes.app/Contents/Resources/skills/macres-theme" "$HOME/.agents/skills/"
```

From a source checkout, the same folder is at `.agents/skills/macres-theme`. Other clients that support local skills can use a copy of this folder in their skills directory. Start a session with the skill available and try one of these requests.

- “Use $macres-theme to list my choices and tell me which one is active.”
- “Switch MacRes to Terminal with Dash.”
- “Bring back Byte.”

The helper asks MacRes for its catalog and checks the saved setting after a switch. It works without a source checkout or a running viewer. To target a specific installation, set `MACRES_BIN` to the full path of its executable. If an older app is running, quit it and open 0.6.2 or later before switching.

## Preview or save

Run `macres theme set terminal --dry-run` to check what would change. Run `macres theme set terminal` to save it. With MacRes open, you see the change immediately. With MacRes closed, it takes effect at the next launch. Use `macres theme status` to check the current and saved selections.

For a temporary preview from a debug build, run one of these from the repository root.

```sh
target/debug/macres --theme expanse
target/debug/macres --theme winamp --view byte
target/debug/macres --theme macos --view settings
target/debug/macres --theme night --view cpu
target/debug/macres --theme terminal
```

The launch flag alone leaves your saved theme intact. A snapshot starts with Night Pixel unless you pass a theme. For a running app, [settings commands](CLI.md#configure-the-running-app) can preview or save a selection. The existing `--byte` switch controls whichever companion is active.

## Extend the collection

1. Add the stable key, display name and semantic colors in [theme.rs](../src/ui/theme.rs). The picker, [CLI catalog](../src/control/theme.rs) and skill all use `Skin::ALL`. Update settings help and [the install check](../scripts/check-themes.py). Cache the meaning of a message or series so a paused view can change color immediately.
2. Define typography, panels and controls in [style.rs](../src/ui/style.rs). Register the header and mark in [appearance.rs](../src/ui/appearance.rs). Set `Skin::graph_style` to `Curve`, `Levels` or `Blocks`. [Charts](../src/ui/chart.rs) share [column boundaries](../src/ui/analyzer.rs) with pointer inspection. Keep the time axis, statistics and [tile identities](../src/ui/tiles.rs) common to all themes.
3. Map the theme to a [persona](../src/ui/byte/persona.rs). Give it five expressions in the order idle, greeting, focused, surprised and resting. [build.rs](../build.rs) packs the drawings for the [native scene](../src/ui/byte/scene.rs) and viewer. Write sample-based phrasing in [voice.rs](../src/ui/byte/voice.rs).
4. Add the viewer’s fixed artwork routes, [palette](../src/viewer/inspect.css) and [guide](../src/viewer/inspect.js). Check contrast, pause, reduced motion, compact layouts and mid-conversation switches.
5. Add a [gallery entry](themes/gallery.js), a five-expression portrait and simulated screenshots for the dashboard, compact view, editor, rearranged layout, Settings and six detail panels. Update the [gallery checks](../scripts/gallery-cases.js) and run the [WebKit and skill tests](../CONTRIBUTING.md#browser-checks).
