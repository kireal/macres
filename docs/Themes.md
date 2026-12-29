# Themes and companions

Press `⌘,` or `F1` and choose a portrait under **Theme**. The dashboard, details, tables, charts and companion change together. You can try all four while paused. On a normal launch, MacRes saves your selection when you close the window or quit. Older preferences open in **Night Pixel**.

## Compare the designs

Open [the gallery](themes/index.html) from a local copy of the repository. On macOS, run `open docs/themes/index.html` from the repository root. The entire gallery travels with the `docs/themes` folder.

Choose **Compare** and drag the divider, or focus it and press the arrow keys. The gallery uses the same simulated workload for all four dashboards, compact windows, CPU panels and Settings screens. **Companions** shows two guides side by side when Compare is on. Select **Busy CPU** to see how both explain the same four minutes of activity.

| [Night Pixel · Byte](themes/night.webp) | [Expanse · Vega](themes/expanse.webp) |
| --- | --- |
| [![Byte at a desk under a pixel skyline, beside six dark charts](themes/night.webp)](themes/night.webp) | [![Vega on an orbital bridge, cyan instruments and orange GPU trace](themes/expanse.webp)](themes/expanse.webp) |
| The original skyline, pixel lettering and mint meters keep the familiar default. Byte points out the busy app and how long it led. | A ship crosses the horizon above angular panels. Vega gives short flight briefings with the measured threshold and duration. |
| **[Winamp Classic · Riff](themes/winamp.webp)** | **[macOS · Mica](themes/macos.webp)** |
| [![Riff at the turntables, with LED digits and a CPU history display](themes/winamp.webp)](themes/winamp.webp) | [![Mica by a sunny window, with rounded white panels and blue controls](themes/macos.webp)](themes/macos.webp) |
| Inset displays, silver controls and a green process list recall a classic player. The analyzer shows CPU history, newest at right. Riff calls out who topped the chart. | A light workspace with continuous meters and a coastal sunrise. Mica, a cat at a sunny desk, describes busy stretches in everyday language. |

Each theme keeps the six readings in the same places. Keeping units, sorting, keyboard shortcuts and chart scales consistent makes it possible to switch during an investigation. The artwork lives in the header and companion panel, away from plotted values and process names. The Winamp analyzer uses the selected CPU history range. Lit bars show time-weighted load, dots show peaks and gaps remain visible.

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
2. Define typography, panels and controls in [style.rs](../src/ui/style.rs). Register the header and mark in [appearance.rs](../src/ui/appearance.rs). Keep measurement and input logic shared.
3. Map the theme to a [persona](../src/ui/byte/persona.rs). Give it five expressions in the order idle, greeting, focused, surprised and resting. [build.rs](../build.rs) packs the drawings for the [native scene](../src/ui/byte/scene.rs) and viewer. Write sample-based phrasing in [voice.rs](../src/ui/byte/voice.rs).
4. Add the viewer’s fixed artwork routes, [palette](../src/viewer/inspect.css) and [guide](../src/viewer/inspect.js). Check contrast, pause, reduced motion, compact layouts and mid-conversation switches. Follow the [WebKit checks](../CONTRIBUTING.md#browser-checks) and refresh the gallery with simulated data.
