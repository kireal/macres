# Themes and companions

In **MacRes 0.6.2** or later, press `⌘,` or `F1` to open [Settings](themes/studio-settings.webp). Choose a portrait under **Theme**. MacRes saves the choice and changes the dashboard, detail panels, charts and companion immediately, even while paused. **macOS** is the default. Existing theme choices stay in place.

You can also [choose a theme from the CLI](CLI.md#choose-a-theme) or [install the local theme skill](#install-the-local-theme-skill). The skill works with the app open or closed. [Make your own theme](#extend-the-collection) with a JSON file and optional PNGs. You can change the running app without rebuilding it.

## Compare the designs

Open [the gallery](themes/index.html) from a local copy of the repository. On macOS, run `open docs/themes/index.html` from the repository root. The entire gallery travels with the `docs/themes` folder.

Start with [Studio and Winamp Classic](themes/index.html#studio/dashboard/winamp). Drag the divider or focus it and use the arrow keys. Both sides show the same simulated workload. The **Full size** links open the original captures.

- Press `1`–`5` to change the first theme and `C` to toggle **Compare**. Use the menu for the second theme or the arrows between the names to swap sides.
- Under **Dashboard**, switch between **Default** and [With guide](themes/index.html#studio/guide) to see how much room the charts have. [Edit Layout](themes/index.html#studio/edit) and [Rearranged](themes/index.html#studio/layout) preview the tile controls. To move your own tiles, [edit the layout in MacRes](Guide.md#arrange-tiles-on-this-mac).
- Try **Compact** at 740 × 480, or choose **Details** and switch between all six instruments. The address keeps your theme, view and comparison partner so you can bookmark a pairing.
- Open **Companions** and select **Busy CPU** to see how two guides explain the same four minutes of activity.

| [Night Pixel · Byte](themes/night.webp) | [Expanse · Vega](themes/expanse.webp) |
| --- | --- |
| [![Byte at a desk under a pixel skyline, beside six dark charts](themes/night.webp)](themes/night.webp) | [![Vega on an orbital bridge, cyan instruments and orange GPU trace](themes/expanse.webp)](themes/expanse.webp) |
| Night Pixel keeps the original skyline, pixel lettering and mint meters. Byte points out the busy app and how long it led. | A ship crosses the horizon above angular panels. Vega gives short flight briefings with the measured threshold and duration. |
| **[Winamp Classic · Riff](themes/winamp.webp)** | **[macOS · Mica](themes/macos.webp)** |
| [![Riff at the turntables beside six segmented LED history charts](themes/winamp.webp)](themes/winamp.webp) | [![Mica by a sunny window, with rounded white panels and blue controls](themes/macos.webp)](themes/macos.webp) |
| Inset displays, silver controls and six equalizer-style charts recall a classic player. Riff calls out who topped the chart. | A light workspace with continuous meters and a coastal sunrise. Mica, a cat at a sunny desk, describes busy stretches in everyday language. |

## Studio and Quill

[![Studio dashboard with an indigo sidebar selection, white instrument cards and Quill at a reading desk](themes/studio.webp)](themes/studio.webp)

Studio has a light gray sidebar, white cards and indigo controls. Open any instrument from the sidebar, even if you’ve hidden its tile. **Overview** returns to this Mac. **Swarm** shows the combined readings. **Report**, **History** and **Settings** open the same panels as their keyboard shortcuts.

Press **Control-B** or click the sidebar button at the left of the title bar to hide or show the sidebar. MacRes remembers this choice for Studio and themes based on it.

When the window gets narrower, the sidebar shows just the icons. Hover to see their names. If the charts need more space, MacRes moves the controls back into the top bar. Widen the window to bring back the sidebar button. Your tile sizes, hidden tiles, time window and sort order stay the same.

Quill is an owl who keeps track of busy periods and the apps that led them. Ask “Quill, top apps” or choose **Overview** in the guide for a summary. [Compare Studio with macOS](themes/index.html#studio/dashboard/macos) to see how Quill’s desk and Mica’s window differ.

## Compare reports

With **Settings → Advisor** enabled, the small portrait follows the selected guide, even when the main guide panel is hidden. Turning Advisor off also removes these portraits. **Reports** in the gallery lets you compare [Swarm History](themes/index.html#macos/report/studio), [Tasks now](themes/index.html#night/report-tasks/expanse) and the [Agent Board](themes/index.html#winamp/agents/macos). All names and values in these examples are simulated.

| [macOS · Mica](themes/macos-report.webp) | [Studio · Quill](themes/studio-report.webp) |
| --- | --- |
| [![Mica in the selected minute of a Swarm report](themes/macos-report.webp)](themes/macos-report.webp) | [![Quill in the same report with an indigo time series](themes/studio-report.webp)](themes/studio-report.webp) |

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

Turn on **Settings → Advisor** to start [local analysis](Guide.md#ask-byte). Advisor starts off. Once enabled, press `B` or click the guide’s name to show or hide it. MacRes remembers whether you keep the panel open on wide windows, even when you change themes. In compact windows the guide opens over the dashboard.

Press `⌘B` and ask “Who are you?” or address a question to the guide, such as “Vega, CPU peak”. **Recap**, **Briefing**, **Replay**, **Summary** and **Overview** all ask for the same overview.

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
- “Switch MacRes to Studio with Quill.”
- “Create a theme named Harbor based on Studio. Use teal accents, level charts and a guide called Pip. Check the contrast, then apply it.”
- “Make a portable copy of Night Pixel called Midnight. Keep my current theme active.”
- “Bring back Byte.”

The helper asks MacRes for its catalog and checks the saved setting after a switch. It works without a source checkout or a running viewer. To target a specific installation, set `MACRES_BIN` to the full path of its executable. If an older app is running, quit it and open 0.6.2 or later before switching.

## Preview or save

Run `macres theme set studio --dry-run` to check what would change. Run `macres theme set studio` to save it. With MacRes open, you see the change immediately. With MacRes closed, it takes effect at the next launch. Use `macres theme status` to check the current and saved selections.

For a temporary preview from a debug build, run one of these from the repository root.

```sh
target/debug/macres --theme expanse
target/debug/macres --theme winamp --view byte
target/debug/macres --theme macos --view settings
target/debug/macres --theme night --view cpu
target/debug/macres --theme studio
```

The launch flag alone leaves your saved theme intact. A snapshot starts with macOS unless you pass a theme. For a running app, [settings commands](CLI.md#configure-the-running-app) can preview or save a selection. Use `--advisor on` to start analysis and `--byte on|off` to control panel visibility.

## Extend the collection

Each [built-in theme](../themes/) ships as a folder with `theme.json` and PNGs. The [skill](../.agents/skills/macres-theme/SKILL.md#github-examples) links to the exact examples and their rules on GitHub. You can also make a full copy offline with the installed app.

### Try Aurora

[![Aurora on the MacRes dashboard with mint and violet level graphs, a northern lights header and Lumi the arctic fox](theme-packs/aurora-preview.webp)](theme-packs/aurora-preview.webp)

[Aurora](theme-packs/aurora/) is an optional pack based on Night Pixel. Its [manifest](theme-packs/aurora/theme.json) pairs a static fox portrait with Vega’s voice and Winamp-style level charts. The screenshot uses simulated readings. From the repository root, run these commands to try it.

```sh
macres theme validate ./docs/theme-packs/aurora
macres theme install ./docs/theme-packs/aurora
macres theme set aurora
```

Open **Settings → Theme → Local** to see it. With **Advisor** enabled, press `B` to show Lumi if the panel is hidden. Return to **Built-in** to select any of the five originals.

### Make a theme with your own files

1. Choose a base from `macres theme list`. Run `macres theme new harbor --base studio` to create a copy. The app keeps your current selection.
2. Open `~/Library/Application Support/MacRes/Themes/harbor` in Finder. Edit `theme.json` in a text editor. Try `"graphs": "levels"`, `"accent": "#076058"` under `colors` and `"name": "Pip"` under `guide`. You can remove values to inherit them. See the [minimal one-file example](../themes/README.md#start-with-one-file) and [format rules](../themes/README.md#format-rules).
3. Run `macres theme validate harbor`. Fix any errors and review the contrast warnings. Use `macres theme set harbor --dry-run` to check the proposed switch, then `macres theme set harbor` to apply. Check `macres theme status`.
4. Edit the file or replace an image and reselect the theme in Settings, or run `macres theme set harbor` again. If a file is invalid, MacRes keeps the last valid design. Hover over **Unavailable** to see the problem. Fix the file and click the same card to retry. Reopen Settings to discover newly added folders.

A base determines fonts, control shapes and layout. The pack sets the palette, graphs, header, mark, portrait, guide name, role and introductory messages. Choose one of five built-in voices for replies about real measurements. A portrait can be a single scene or a strip of five expressions. When changing the voice in a full copy, remove `guide.portrait` and `guide.frames` to inherit the new voice’s artwork.

### Share a pack

Send only `theme.json` and the PNGs it references. For a separate working folder, use `macres theme new harbor --base studio --out "$HOME/Desktop/Harbor"`. Give your design a unique `id`. The recipient can validate the folder or JSON file, preview the import with `macres theme install "/path/to/Harbor" --dry-run` and repeat without `--dry-run` to install. Importing leaves the current theme selected and never overwrites a folder.

If a saved pack is missing at launch, MacRes displays macOS and preserves the ID. Restore the files and reapply the theme or choose a built-in. The [CLI reference](CLI.md#choose-a-theme) explains the status fields.
