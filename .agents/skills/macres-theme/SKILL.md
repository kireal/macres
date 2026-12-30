---
name: macres-theme
description: Create, customize, validate, install and apply local MacRes themes without rebuilding. Use for MacRes palettes, chart styles, artwork, guide personalities and switching or restoring the active theme.
---

# MacRes themes

Run [the helper](scripts/theme.sh) from this skill’s directory. It finds a compatible MacRes executable and returns JSON. For a specific installation, set `MACRES_BIN` to its full executable path for all calls. No checkout, compiler, browser viewer or Swarm connection is needed. When testing an explicitly requested development build in a trusted MacRes checkout, set `MACRES_BIN` to the full path of `target/debug/MacRes.app/Contents/MacOS/MacRes`.

```sh
sh scripts/theme.sh list
sh scripts/theme.sh status
```

- For questions, use only read commands. Match the user’s request to a key in `themes`. Check `issues` for broken packs. If a requested switch has no match, report the choices. Create a design only when requested.
- **Create, edit or import** using [the file format and workflow](references/authoring.md). A theme is a folder with `theme.json` and optional local PNGs. Keep a draft separate if the user wants options. A request to create or install alone leaves the active selection alone.
- **Preview a switch** with `sh scripts/theme.sh set ID --dry-run`. This returns the proposed selection, not a screenshot. For an installed theme the app also accepts `--theme ID` on its next launch.
- **Apply** with `sh scripts/theme.sh set ID`, then check `sh scripts/theme.sh status`. Verify `theme` and `saved_theme`. For custom designs also compare `revision` with `validate`. Reapplying a key reloads edited files, including image-only changes. Report the theme, guide and whether the change is live or saved for next launch.
- If the change is unconfirmed, check status before retrying. If the executable or running app lacks local theme support, explain the one-time app update needed. Leave the app running and preserve recording, guide visibility, layout and sharing settings. Never edit preferences to bypass a failed switch.

## GitHub examples

Consult the [format rules](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/README.md) and [JSON Schema](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/schema.json) when authoring. Follow the pack links for the complete file layout or the manifest links for exact field names. These examples are pinned to the same version. Offline, `new ID --base BUILTIN` copies the installed pack with its PNGs. Use the local validator for the installed app’s supported fields.

| Pack | Manifest | Useful example |
| --- | --- | --- |
| [Night Pixel](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/night) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/night/theme.json) | Pixel skyline, header mark and Byte’s five poses |
| [Expanse](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/expanse) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/expanse/theme.json) | Panoramic header and Vega’s voice |
| [Winamp Classic](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/winamp) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/winamp/theme.json) | Level charts and Riff’s portrait strip |
| [macOS](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/macos) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/macos/theme.json) | Light palette and coastal header |
| [Studio](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/studio) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/themes/studio/theme.json) | Sidebar layout and indigo selection states |
| [Aurora](https://github.com/kireal/macres/tree/0d4892a46ab2fa5d3bd82401a368a9d59964163c/docs/theme-packs/aurora) | [theme.json](https://github.com/kireal/macres/blob/0d4892a46ab2fa5d3bd82401a368a9d59964163c/docs/theme-packs/aurora/theme.json) | Installable custom ID, static portrait and level charts |
