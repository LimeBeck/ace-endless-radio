#!/usr/bin/env bash
# Run under xvfb-run. Do not open the user's profile or start playback.
set -euo pipefail
image=$(realpath "${1:?Pass the path to the AppImage}")
work=$(mktemp -d)
trap 'if [[ -n ${player:-} ]]; then kill "$player" 2>/dev/null || true; fi; rm -rf -- "$work"' EXIT
cd "$work"
export HOME="$work" XDG_DATA_HOME="$work/data" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache"
export GDK_BACKEND=x11
"$image" --appimage-extract > /dev/null
test -x squashfs-root/usr/bin/endless-ace-radio
./squashfs-root/AppRun &
player=$!
timeout 30 xdotool search --sync --onlyvisible --all --pid "$player" --name '^ACE Radio$'
sleep 2
kill -0 "$player"
