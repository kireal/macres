# MacRes theme packs

A theme is a folder with `theme.json` and optional PNGs. These five folders ship in MacRes and use the same format as local themes. Start with a folder that has the look you want, or [try Aurora](../docs/theme-packs/aurora), a complete community-style example with a static portrait.

| Pack | Manifest | What to look at |
| --- | --- | --- |
| [Night Pixel](night/) | [theme.json](night/theme.json) | A separate header mark, pixel skyline and five Byte expressions |
| [Expanse](expanse/) | [theme.json](expanse/theme.json) | A panoramic header, cyan and orange readings, and Vega’s voice |
| [Winamp Classic](winamp/) | [theme.json](winamp/theme.json) | Equalizer levels and Riff’s five poses |
| [macOS](macos/) | [theme.json](macos/theme.json) | Blue controls on light panels and Mica at the coast |
| [Studio](studio/) | [theme.json](studio/theme.json) | The responsive sidebar, indigo selection and Quill |
| [Aurora](../docs/theme-packs/aurora/) | [theme.json](../docs/theme-packs/aurora/theme.json) | An installable sixth design using a custom header, Lumi and level charts |

## Make a copy

```sh
macres theme new harbor --base studio
open "$HOME/Library/Application Support/MacRes/Themes/harbor"
```

Edit the copied files, then run the following commands. The last two apply the change and confirm the active theme.

```sh
macres theme validate harbor
macres theme set harbor --dry-run
macres theme set harbor
macres theme status
```

Repeat `set` after editing a color or replacing a PNG. The running app reloads the same ID. No restart or rebuild is needed. For a portable draft, add `--out "/path/to/new folder"` to `new`. You can also copy a folder from this repository and change its `id` and `name`. Leave the signed app’s resources alone.

## Start with one file

This complete file inherits Studio’s artwork and layout.

```json
{
  "schema_version": 1,
  "id": "harbor",
  "name": "Harbor",
  "base": "studio",
  "colors": {
    "accent": "#076058",
    "active_bg": "#def5ee",
    "active_edge": "#80bcb3"
  },
  "guide": {
    "name": "Pip",
    "role": "Harbor pilot",
    "greeting": "I’m {name}. Choose a reading to see what changed."
  }
}
```

To install a file or a folder someone sent you, substitute its path below. The installer checks the manifest and copies only the files it references. It refuses an occupied ID and leaves the current selection alone.

```sh
macres theme validate ./harbor
macres theme install ./harbor --dry-run
macres theme install ./harbor
macres theme set harbor
```

## Format rules

The [JSON Schema](schema.json) describes the structure. Use `macres theme validate` to check local files, decoded dimensions, reserved IDs and contrast. An unrecognized field is an error. Keep the manifest under 64 KiB.

- `schema_version` is `1`. Choose a unique `id` with 1–32 lowercase ASCII letters, digits or hyphens, starting with a letter. The five preset IDs, guide voice names and `help` are reserved. The installed folder uses the ID. The display `name` has up to 32 characters.
- `base` is `night`, `expanse`, `winamp`, `macos` or `studio`. It selects the layout, fonts and control shapes, and supplies any omitted colors and art. A custom theme always starts from a preset. The five originals supply their full palettes and identify their own rendering style.
- `graphs` accepts `curve` or `levels`. The latter adds segmented bars and peak ticks. Overlapping readings on the same axis keep curves.
- `colors` accepts any subset of the 34 named `#RRGGBB` roles in the examples. Pair `accent` with `active_bg`, `secondary` with `alt_bg` and `text` with `bubble_bg`. Check the reported contrast warnings on selected and hovered rows.
- `guide` may set `name` (up to 8 characters, excluding commas and colons), `role` (24), `greeting` and `waiting` (200 each). In both messages, `{name}` expands to the chosen name. `voice` selects `byte`, `vega`, `riff`, `mica` or `quill` for replies based on measured activity. It also supplies a portrait when you omit `portrait`. Switching themes preserves guide visibility, so press `B` to see a hidden guide.
- `header` supplies a panorama. `mark` replaces the small mark beside MacRes inside the window. `guide.portrait` supplies a scene. A static scene needs no `frames` field. For expressions, set `guide.frames` to `5` and stack five equal-height scenes vertically in idle, greeting, focused, surprised and resting order. Center the face in each 160∶56 scene so small, square report portraits also work.
- Put PNGs beside the JSON. Filenames have up to 96 ASCII letters, digits, dots, underscores or hyphens, end in `.png` and cannot start with a dot. Use ordinary files. Paths, symlinks, URLs and animated PNGs are rejected. Each file can be up to 4 MiB, 4096 pixels on either axis and 2,097,152 pixels total.

If an edit is invalid, fix the reported field or file and apply again. A failed switch keeps the running theme. If a saved pack is unavailable at launch, MacRes displays Night Pixel and retains the saved ID. Use `macres theme set night` to return to the default permanently.

See the [theme guide](../docs/Themes.md) for the offline comparison and [the local skill](../.agents/skills/macres-theme/SKILL.md) to create or apply a theme with an agent.
