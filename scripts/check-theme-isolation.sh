#!/usr/bin/env bash
# Fails if UI chrome hardcodes colors, or if the canvas reads the UI theme.
set -euo pipefail
src="$(cd "$(dirname "$0")/.." && pwd)/android/app/src/main/kotlin/com/motionstudio"
[ -d "$src" ] || { echo "source directory not found: $src"; exit 1; }
if grep -rnE 'Color\(0x|Color\.(Black|White|Red|Green|Blue|Gray|Yellow|Cyan|Magenta|DarkGray|LightGray)\b' "$src" \
    | grep -vE "/(canvas|ui/theme)/"; then
    echo "FAIL: hardcoded color in UI chrome"; exit 1
fi
if grep -rnE '^import .*(MaterialTheme|material3|ui\.theme)|MaterialTheme\.|colorScheme\.' "$src/canvas"; then
    echo "FAIL: canvas depends on the UI theme"; exit 1
fi
echo "OK: theme isolation"
