# Сборка и выпуск Endless Radio

[Главная](../README.ru.md) · [English](development.md) · [Обложки волн и запросы для их генерации](artwork.md)

Приложение работает на Tauri 2. Интерфейс на TypeScript отвечает за плеер, обложки и управление. Rust ведёт очередь, обращается к локальным моделям и сводит звук.

## Запуск из исходников

Нужны Node.js 22.12+ или 24, Rust 1.92+, системные библиотеки GTK 3, WebKitGTK 4.1 и ALSA. Для обычного запуска собранного приложения Node.js и Cargo не нужны. См. также [зависимости Tauri для Linux](https://v2.tauri.app/start/prerequisites/). В Ubuntu 22.04 установите пакеты для сборки следующей командой.

```sh
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev librsvg2-dev patchelf xdg-utils
```

```sh
git clone https://github.com/LimeBeck/ace-endless-radio.git
cd ace-endless-radio
npm ci
npm start
```

Команда `npm run dev` запускает только интерфейс Vite для вёрстки. Полный режим с доступом к локальному генератору и аудиоустройству запускает `npm start`. Для воспроизведения установите [ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash) и подготовьте модели.

## Локальная установка и AppImage

```sh
npm run desktop
bash scripts/install-linux.sh
```

Откройте **Endless Radio** в меню приложений или запустите собранный файл из корня проекта.

```sh
./src-tauri/target/release/endless-radio
```

После сборки команда `bash scripts/install-linux.sh` копирует бинарный файл и иконку в `~/.local/share/endless-radio` и создаёт ярлык `~/.local/share/applications/endless-radio.desktop`. Если задана переменная `XDG_DATA_HOME`, скрипт использует её. Повторите команду после сборки новой версии, чтобы обновить установленную копию. Профиль и модели хранятся отдельно. После обновления перезапустите плеер.

Чтобы собрать [AppImage](https://v2.tauri.app/distribute/appimage/), выполните `npm run appimage`. При первой сборке Tauri скачает инструменты упаковки. Готовый файл появится в `src-tauri/target/release/bundle/appimage/`.

Если linuxdeploy не может удалить отладочные символы библиотек, попробуйте `NO_STRIP=true npm run appimage`. Для проверки окна, статуса MPRIS и громкости упакованного плеера установите Xvfb, xauth, xdotool, dbus-run-session и gdbus. Выполните команду из корня репозитория. Тест использует временный профиль, виртуальный экран и отдельный сеанс D-Bus.

```sh
xvfb-run -a -s "-screen 0 1440x960x24" dbus-run-session -- bash scripts/smoke-appimage.sh src-tauri/target/release/bundle/appimage/*.AppImage
```

## Проверки

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml queued_then_running_before_first_event -- --ignored
```

Последний тест запускает локальный HTTP-сервер и проверяет очередь при задержке файла событий, восстановление после HTTP 503 и повторное чтение неполного блока звука. Для него не нужен GPU. Следующие дополнительные тесты проверяют музыкальные описания, тексты песен и перевод в обоих направлениях на установленной текстовой модели.

```sh
cargo test --manifest-path src-tauri/Cargo.toml live_music -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_lyrics -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_translation -- --ignored --nocapture
```

Эти два теста требуют ACE Music и GPU. Они создают запись, проверяют звук, название и повторную загрузку, затем удаляют свою тестовую запись. Для проверки вокала также нужна локальная текстовая модель.

```sh
cargo test --manifest-path src-tauri/Cargo.toml live_ace -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_vocal_ace -- --ignored --nocapture
```

## Как добавить волну или настроение

Измените массивы `waves` или `moods` в [src/catalog.json](../src/catalog.json). Укажите уникальный идентификатор. Для волны добавьте обложку `public/art/<id>.webp`, описание звучания, темп, инструменты, ритмы и названия. Анимация задаётся в [сценах обложек](../src/covers). После изменений пересоберите приложение.

В полях `name` и `nameEn` задайте русскую и английскую подписи. Если жанр нужно перевести, добавьте `genreEn`. В `titlesEn` перечислите английские названия треков в том же порядке, что и в `titles`. Перевод виден в плеере и при экспорте. Оригинальное название в ACE сохраняется.

В `atmosphere` опишите интонацию по-русски, без названия жанра и готовых сюжетов. В `atmosphereEn` добавьте английский вариант для песен на других языках. Если его нет, радио использует `atmosphere`. Для волны без описания модель придумает тему по настроению.

В необязательном поле волны `languages` укажите названия языков на английском. Вот как это выглядит у «Токио 80-х».

```json
{
  "atmosphere": "беззаботность и лёгкий флирт с оттенком ностальгии",
  "atmosphereEn": "carefree flirtation with a touch of nostalgia",
  "languages": ["Japanese", "English"]
}
```

Для каждой новой песни радио случайно выбирает один язык из списка и передаёт его обеим моделям. Единственный элемент закрепляет язык. Если поле отсутствует или массив пуст, язык выбирает сама текстовая модель. Качество текста и произношения зависит от языковой поддержки обеих моделей.

Строки интерфейса и идентификаторы сообщений собраны в [src/i18n.ts](../src/i18n.ts). Чтобы проверить оба языка, запустите `npm test`.

## Как выпустить релиз

[GitHub Actions](../.github/workflows/ci.yml) запускает проверки для пул-реквестов, изменений в `master` и версионных тегов. В Ubuntu 22.04 собирается AppImage для x86-64. Тест открывает упакованный плеер на виртуальном экране Xvfb. AppImage и контрольная сумма SHA-256 сохраняются в артефактах сборки. Ручной запуск выполняет только проверки и сборку.

1. Обновите версию в `package.json`, `src-tauri/Cargo.toml` и `src-tauri/tauri.conf.json`. Обновите файлы зависимостей командами `npm install --package-lock-only` и `cargo check --manifest-path src-tauri/Cargo.toml`.
2. Зафиксируйте изменения и дождитесь успешных проверок в `master`. На проверенном коммите создайте и отправьте тег.

   ```sh
   tag="v$(node -p "require('./package.json').version")"
   git tag -a "$tag" -m "Endless Radio $tag"
   git push origin "$tag"
   ```

Релиз публикуется только после успешных проверок тега формата `vMAJOR.MINOR.PATCH`, совпадающего с версией проекта. Для проверки скачанного AppImage положите оба файла релиза в одну папку и выполните `sha256sum --check Endless-Radio-x86_64.AppImage.sha256`.
