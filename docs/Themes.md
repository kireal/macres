# Themes and companions

In **MacRes 0.6.2** or later, press `⌘,` or `F1` to open [Settings](themes/winamp-settings.webp). Choose a portrait under **Theme**. The dashboard, detail panels, charts and companion change immediately, even while paused. MacRes remembers your choice when you close the window or quit. A new installation or an older preferences file starts in **Night Pixel**.

## Compare the designs

Open [the gallery](themes/index.html) from a local copy of the repository. On macOS, run `open docs/themes/index.html` from the repository root. The entire gallery travels with the `docs/themes` folder.

Start with [Winamp Classic and Night Pixel](themes/index.html#winamp/dashboard/night). Drag the divider or focus it and use the arrow keys. Both sides show the same simulated workload. The **Full size** links open the original captures.

- Press `1`–`4` to change the first theme and `C` to toggle **Compare**. Use the menu for the second theme or the arrows between the names to swap sides.
- Try **Compact** at 740 × 480, or choose **Details** and switch between all six instruments. The address keeps your theme, view and comparison partner so you can bookmark a pairing.
- Open **Companions** and select **Busy CPU** to see how two guides explain the same four minutes of activity.

| [Night Pixel · Byte](themes/night.webp) | [Expanse · Vega](themes/expanse.webp) |
| --- | --- |
| [![Byte at a desk under a pixel skyline, beside six dark charts](themes/night.webp)](themes/night.webp) | [![Vega on an orbital bridge, cyan instruments and orange GPU trace](themes/expanse.webp)](themes/expanse.webp) |
| The original skyline, pixel lettering and mint meters keep the familiar default. Byte points out the busy app and how long it led. | A ship crosses the horizon above angular panels. Vega gives short flight briefings with the measured threshold and duration. |
| **[Winamp Classic · Riff](themes/winamp.webp)** | **[macOS · Mica](themes/macos.webp)** |
| [![Riff at the turntables beside six segmented LED history charts](themes/winamp.webp)](themes/winamp.webp) | [![Mica by a sunny window, with rounded white panels and blue controls](themes/macos.webp)](themes/macos.webp) |
| Inset displays, silver controls and six equalizer-style charts recall a classic player. Riff calls out who topped the chart. | A light workspace with continuous meters and a coastal sunrise. Mica, a cat at a sunny desk, describes busy stretches in everyday language. |

Each theme keeps the six readings in the same places. The units, sorting, shortcuts and chart scales stay the same when you switch.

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

Press `B` to show or hide the current guide. Press `⌘B` and ask “Who are you?” or address a question to the guide, such as “Vega, CPU peak”. **Recap**, **Briefing**, **Replay** and **Summary** all ask for the same overview.

- Click the portrait during automatic updates for an introduction. Click the speech bubble to resume updates. If you selected a reading or asked a question, the portrait can react while your answer stays visible.
- Switch themes with a draft or an answer open. MacRes keeps the text you typed, the topic and the time window. The new companion uses the same local observations and calculations.
- Control portrait motion separately from chart motion in Settings. **System** follows Reduce Motion. Pause freezes readings and lets the guide rest.
- If you enable the [browser viewer](Viewer.md), Explore follows the Mac’s theme and companion. Mirror shows the rendered window. The gallery works offline and never connects to your Mac.

## Preview or save

For a temporary preview from a debug build, run one of these from the repository root.

```sh
target/debug/macres --theme expanse
target/debug/macres --theme winamp --view byte
target/debug/macres --theme macos --view settings
target/debug/macres --theme night --view cpu
```

The launch flag alone leaves your saved theme intact. A snapshot starts with Night Pixel unless you pass a theme. For a running app, [settings commands](CLI.md#configure-the-running-app) can preview or save a selection. The existing `--byte` switch controls whichever companion is active.

## Extend the collection

1. Add the stable key, display name and semantic colors in [theme.rs](../src/ui/theme.rs). Keep the key in `Skin::ALL` and the option help. Use the window’s palette when painting. Cache the meaning of a message or series so a paused view can change color immediately.
2. Define typography, panels and controls in [style.rs](../src/ui/style.rs). Register the header and mark in [appearance.rs](../src/ui/appearance.rs). Choose a chart style in [chart.rs](../src/ui/chart.rs). The [LED renderer](../src/ui/analyzer.rs) shares its column boundaries with pointer inspection. Keep the time axis and statistics common to all themes.
3. Map the theme to a [persona](../src/ui/byte/persona.rs). Give it five expressions in the order idle, greeting, focused, surprised and resting. [build.rs](../build.rs) packs the drawings for the [native scene](../src/ui/byte/scene.rs) and viewer. Write sample-based phrasing in [voice.rs](../src/ui/byte/voice.rs).
4. Add the viewer’s fixed artwork routes, [palette](../src/viewer/inspect.css) and [guide](../src/viewer/inspect.js). Check contrast, pause, reduced motion, compact layouts and mid-conversation switches. Follow the [WebKit checks](../CONTRIBUTING.md#browser-checks) and refresh the gallery with simulated data.
