#!/bin/sh
# Works from a copied skill directory, including on a Mac without Homebrew.
set -eu
usage() {
  echo "Usage: theme.sh list | status | set ID [--dry-run] | new ID [--base BUILTIN] [--out FOLDER] | validate ID_OR_PATH | install PATH [--dry-run]" >&2
  exit 1
}
case "${1-}" in
  list|status) [ "$#" -eq 1 ] || usage ;;
  new)
    case "${2-}" in ''|-*) usage ;; esac
    case "$#" in 2|4|6) ;; *) usage ;; esac ;;
  validate)
    [ "$#" -eq 2 ] || usage
    case "$2" in ''|-*) usage ;; esac ;;
  set|install)
    [ "$#" -eq 2 ] || { [ "$#" -eq 3 ] && [ "$3" = --dry-run ]; } || usage
    case "$2" in ''|-*) usage ;; esac ;;
  *) usage ;;
esac

# Older releases can start their GUI when given an unfamiliar subcommand.
# Check version and the established settings help before sending "theme".
supports_themes() {
  [ -f "$1" ] && [ -x "$1" ] || return 1
  "$1" --version 2>/dev/null | /usr/bin/awk -F '[ .]' '
    /^MacRes [0-9]+\.[0-9]+\.[0-9]+$/ {
      ok = $2 > 0 || $3 > 6 || ($3 == 6 && $4 >= 2)
    }
    END { exit !ok }
  ' || return 1
  "$1" settings --help 2>/dev/null | /usr/bin/grep -Fq 'macres theme --help' || return 1
  # Older 0.6.2 previews knew only the five presets. Prefer a CLI with packs.
  "$1" theme --help 2>/dev/null | /usr/bin/grep -Fq 'macres theme validate'
}

if [ -n "${MACRES_BIN-}" ]; then
  if supports_themes "$MACRES_BIN"; then
    exec "$MACRES_BIN" theme "$@" --private --json
  fi
  echo "MACRES_BIN must point to MacRes 0.6.2 or later with local theme support." >&2
else
  bundled=
  scripts=$(CDPATH= cd -P -- "$(dirname "$0")" && pwd)
  case "$scripts" in
    *.app/Contents/Resources/skills/macres-theme/scripts)
      bundled="${scripts%/Resources/skills/macres-theme/scripts}/MacOS/MacRes" ;;
  esac
  for app in "$bundled" "$(command -v macres || true)" \
    "$HOME/Applications/MacRes.app/Contents/MacOS/MacRes" \
    "/Applications/MacRes.app/Contents/MacOS/MacRes" \
    /opt/homebrew/bin/macres "$HOME/.local/bin/macres"; do
    if supports_themes "$app"; then
      exec "$app" theme "$@" --private --json
    fi
  done
  echo "No compatible local MacRes found. Install MacRes 0.6.2 or later with local theme support, or set MACRES_BIN to its executable." >&2
fi
exit 3
