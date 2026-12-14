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

# Check the actual packaged D-Bus endpoint on the isolated test bus, without
# starting music generation or touching the desktop user's player.
name=org.mpris.MediaPlayer2.AceRadio
player_iface=org.mpris.MediaPlayer2.Player
gdbus wait --session --timeout 10 "$name"
owner=$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.GetConnectionUnixProcessID "$name")
[[ "$owner" == "(uint32 $player,)" ]]
mpris_call() {
    gdbus call --session --dest "$name" --object-path /org/mpris/MediaPlayer2 --method "$@"
}
mpris_call org.freedesktop.DBus.Properties.Get "$player_iface" PlaybackStatus | grep -Fq "Stopped"
mpris_call org.freedesktop.DBus.Properties.Set "$player_iface" Volume '<0.5>'
mpris_call org.freedesktop.DBus.Properties.Get "$player_iface" Volume | grep -Fq "0.5"
mpris_call "$player_iface.Pause"
mpris_call "$player_iface.Stop"
mpris_call org.freedesktop.DBus.Properties.GetAll "$player_iface" | grep -Fq "Metadata"
