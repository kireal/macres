---
name: macres-theme
description: List, check, preview or switch the local MacRes dashboard theme and companion. Use for MacRes appearance requests such as Terminal with Dash, Winamp with Riff or restoring the default. Works with the app running or closed.
---

# MacRes Themes

Use [the local helper](scripts/theme.sh) from this skill's directory. It finds the installed MacRes CLI or app bundle and returns JSON. No source checkout, Swarm host or browser viewer is required. For a user-specified installation, set `MACRES_BIN` to its exact executable for all calls.

```sh
sh scripts/theme.sh list
sh scripts/theme.sh status
sh scripts/theme.sh set terminal --dry-run
sh scripts/theme.sh set terminal
sh scripts/theme.sh status
```

- For a question, run only the relevant read commands. `list` reports supported keys, names, guides and the default. Match the user's theme or companion to that list. For a macmon or Ghostty look in MacRes, use `terminal` if offered. Leave the terminal emulator itself alone.
- For a preview, use `set KEY --dry-run` and describe the proposed selection. This returns data only. A request to see choices does not authorize a saved change.
- For an explicit switch, apply the matched key once and verify `status`. Report the theme and guide. If `running` is false, the selection is saved for the next launch. If the app is open, `theme` is live and `saved_theme` is the next launch choice. A temporary launch override can make them differ.
- On an unconfirmed result, read `status` before any retry. If the CLI or running app is too old, explain the required update. Do not start another copy, edit preferences directly or change companion visibility, dashboard layout, monitoring or sharing as part of a theme change.
