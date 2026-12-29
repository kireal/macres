#!/bin/sh
# Works from a copied skill directory, including on a Mac without Homebrew.
set -eu
usage() {
  echo "Usage: theme.sh list | status | set THEME [--dry-run]" >&2
  exit 1
}
case "${1-}" in
  list|status) [ "$#" -eq 1 ] || usage ;;
  set)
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
  "$1" settings --help 2>/dev/null | /usr/bin/grep -Fq 'macres theme --help'
}

if [ -n "${MACRES_BIN-}" ]; then
  if supports_themes "$MACRES_BIN"; then
    exec "$MACRES_BIN" theme "$@" --private --json
  fi
  echo "MACRES_BIN must point to a MacRes 0.6.2 or later executable with theme support." >&2
else
  for app in "$(command -v macres || true)" \
    "$HOME/Applications/MacRes.app/Contents/MacOS/MacRes" \
    "/Applications/MacRes.app/Contents/MacOS/MacRes" \
    /opt/homebrew/bin/macres "$HOME/.local/bin/macres"; do
    if supports_themes "$app"; then
      exec "$app" theme "$@" --private --json
    fi
  done
  echo "No compatible local MacRes found. Install MacRes 0.6.2 or later, or set MACRES_BIN to its executable." >&2
fi
exit 3
