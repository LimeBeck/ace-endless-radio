#!/usr/bin/env bash
# User-local installation. No service registration or modifications to ACE Music.
set -euo pipefail
cd "$(dirname "$0")/.."
data="${XDG_DATA_HOME:-$HOME/.local/share}"
dest="$data/endless-ace-radio"
entry="$data/applications/endless-ace-radio.desktop"
bin=src-tauri/target/release/endless-ace-radio

if [[ ! -x "$bin" ]]; then
    echo "Сначала выполните npm run desktop" >&2
    exit 1
fi
if [[ -e "$dest" && ! -f "$dest/.installed-by-ace-radio" ]] ||
   { [[ -e "$entry" ]] && ! grep -q '^X-Endless-ACE-Radio=true$' "$entry"; }; then
    echo "Каталог или ярлык уже используется другим приложением" >&2
    exit 1
fi

install -d "$dest" "$data/applications"
touch "$dest/.installed-by-ace-radio"
# Keep the running player on its existing executable until the next launch.
next=$(mktemp "$dest/.radio.XXXXXX")
install -m755 "$bin" "$next"
mv -T "$next" "$dest/endless-ace-radio"
install -m644 src-tauri/icons/icon.png "$dest/icon.png"
cat > "$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=ACE Radio
Comment=Endless local radio powered by ACE Music
Comment[ru]=Бесконечное радио с локальной генерацией музыки
Exec="$dest/endless-ace-radio"
Icon=$dest/icon.png
Categories=AudioVideo;Audio;Music;
Terminal=false
StartupWMClass=endless-ace-radio
X-Endless-ACE-Radio=true
DESKTOP
printf 'Установлено в %s\n' "$dest"
