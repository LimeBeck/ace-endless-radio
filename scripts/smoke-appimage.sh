#!/usr/bin/env bash
# Run under xvfb-run. Do not open the user's profile or start playback.
set -euo pipefail
image=$(realpath "${1:?Pass the path to the AppImage}")
license=$(realpath "$(dirname "$0")/../LICENSE")
work=$(mktemp -d)
cleanup() {
    if [[ -n ${player:-} ]]; then
        kill "$player" 2>/dev/null || true
        wait "$player" 2>/dev/null || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
cd "$work"
export HOME="$work" XDG_DATA_HOME="$work/data" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache"
export GDK_BACKEND=x11
# WebKit subprocesses can otherwise write shaders while the test removes HOME.
export MESA_SHADER_CACHE_DISABLE=true
"$image" --appimage-extract > /dev/null
test -x squashfs-root/usr/bin/endless-radio
resources="squashfs-root/usr/lib/Endless Radio"
cmp "$license" "$resources/LICENSE"
for file in Lucide Onest Tauri-API; do
    test -s "$resources/licenses/$file.txt"
done
./squashfs-root/AppRun &
player=$!
timeout 30 xdotool search --sync --onlyvisible --all --pid "$player" --name '^Endless Radio$'
sleep 2
kill -0 "$player"

# Check the actual packaged D-Bus endpoint on the isolated test bus, without
# starting music generation or touching the desktop user's player.
name=org.mpris.MediaPlayer2.EndlessRadio
player_iface=org.mpris.MediaPlayer2.Player
gdbus wait --session --timeout 10 "$name"
owner=$(gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
    --method org.freedesktop.DBus.GetConnectionUnixProcessID "$name")
[[ "$owner" == "(uint32 $player,)" ]]
mpris_call() {
    gdbus call --session --dest "$name" --object-path /org/mpris/MediaPlayer2 --method "$@"
}
mpris_call org.freedesktop.DBus.Properties.Get "$player_iface" PlaybackStatus | grep -Fq "Stopped"
mpris_call org.freedesktop.DBus.Properties.Get org.mpris.MediaPlayer2 Identity | grep -Fq "Endless Radio"
mpris_call org.freedesktop.DBus.Properties.Set "$player_iface" Volume '<0.5>'
mpris_call org.freedesktop.DBus.Properties.Get "$player_iface" Volume | grep -Fq "0.5"
mpris_call "$player_iface.Pause"
mpris_call "$player_iface.Stop"
mpris_call org.freedesktop.DBus.Properties.GetAll "$player_iface" | grep -Fq "Metadata"
mpris_call org.mpris.MediaPlayer2.Quit
timeout 15 tail --pid="$player" -f /dev/null
wait "$player"
player=
