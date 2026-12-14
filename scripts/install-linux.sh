#!/usr/bin/env bash
# User-local installation. No service registration or modifications to ACE Music.
set -euo pipefail
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"
dest="$data/endless-radio"
entry="$data/applications/endless-radio.desktop"
legacy="$data/applications/endless-ace-radio.desktop"
bin=src-tauri/target/release/endless-radio

if [[ ! -x "$bin" ]]; then
    echo "Сначала выполните npm run desktop" >&2
    exit 1
fi
if [[ -e "$dest" && ! -f "$dest/.installed-by-endless-radio" ]] ||
   { [[ -e "$entry" ]] && ! grep -q '^X-Endless-Radio=true$' "$entry"; }; then
    echo "Каталог или ярлык уже используется другим приложением" >&2
    exit 1
fi

install -d "$dest/licenses" "$data/applications"
touch "$dest/.installed-by-endless-radio"
install -m644 LICENSE "$dest/LICENSE"
install -m644 node_modules/@fontsource-variable/onest/LICENSE "$dest/licenses/Onest.txt"
install -m644 node_modules/lucide/LICENSE "$dest/licenses/Lucide.txt"
install -m644 node_modules/@tauri-apps/api/LICENSE-MIT "$dest/licenses/Tauri-API.txt"
# Keep the running player on its existing executable until the next launch.
next=$(mktemp "$dest/.radio.XXXXXX")
install -m755 "$bin" "$next"
mv -T "$next" "$dest/endless-radio"
install -m644 src-tauri/icons/icon.png "$dest/icon.png"
cat > "$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Endless Radio
Comment=Endless local radio powered by ACE Music
Comment[ru]=Бесконечное радио с локальной генерацией музыки
Exec="$dest/endless-radio"
Icon=$dest/icon.png
Categories=AudioVideo;Audio;Music;
Terminal=false
StartupWMClass=endless-radio
X-Endless-Radio=true
DESKTOP
# Retire only a launcher created by our old installer. Preserve the old files.
if [[ -f "$data/endless-ace-radio/.installed-by-ace-radio" && -f "$legacy" && ! -L "$legacy" ]] &&
   grep -qx 'X-Endless-ACE-Radio=true' "$legacy"; then
    mv -nT "$legacy" "$data/endless-ace-radio/launcher.desktop.bak"
fi
printf 'Установлено в %s\n' "$dest"
