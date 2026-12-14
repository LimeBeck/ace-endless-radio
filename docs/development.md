# Building and releasing Endless Radio

[Endless Radio](../README.md) · [Русский](development.ru.md) · [Artwork and generation prompts](artwork.md)

The desktop app uses Tauri 2. The TypeScript frontend handles the player, cover animations and controls. Rust manages the queue, talks to local models and mixes audio.

## Run from source

Use Linux, Node.js 22.12+ or 24, Rust 1.92+ with Cargo, the [Tauri Linux prerequisites](https://v2.tauri.app/start/prerequisites/) and ALSA development files. The build uses GTK 3 and WebKitGTK 4.1. On Ubuntu 22.04, install the development packages with the following command.

```sh
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev librsvg2-dev patchelf xdg-utils
```

```sh
git clone https://github.com/LimeBeck/ace-endless-radio.git
cd ace-endless-radio
npm ci
npm start
```

`npm start` launches the desktop app. For playback, set up [ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash) separately. To work on the interface without ACE or the audio device, run `npm run dev`.

## Install locally or build an AppImage

```sh
npm run desktop
bash scripts/install-linux.sh
```

Start **Endless Radio** from the applications menu or run `./src-tauri/target/release/endless-radio` directly. The script installs the executable and icon in `~/.local/share/endless-radio/` and the launcher in `~/.local/share/applications/endless-radio.desktop`. It honors `XDG_DATA_HOME`. Rebuild, repeat the installation and restart the player to update. The profile and models live separately.

For a portable [AppImage](https://v2.tauri.app/distribute/appimage/), run `npm run appimage`. Find the result in `src-tauri/target/release/bundle/appimage/`. The first build downloads packaging tools. Running the finished player requires neither Node.js nor Cargo.

If linuxdeploy fails while stripping shared libraries, try `NO_STRIP=true npm run appimage`. To check the packaged window, MPRIS status and volume on a virtual display, install Xvfb, xauth, xdotool, dbus-run-session and gdbus, then run the following from the repository root. This uses a temporary profile and a private session bus.

```sh
xvfb-run -a -s "-screen 0 1440x960x24" dbus-run-session -- bash scripts/smoke-appimage.sh src-tauri/target/release/bundle/appimage/*.AppImage
```

## Checks

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
npm test
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml queued_then_running_before_first_event -- --ignored
```

The last test uses a local HTTP server to simulate a queued job, a missing first event file, an HTTP 503 response and a truncated audio block. It needs no GPU. The following optional tests use an installed text model for music descriptions, lyrics and translation in both directions.

```sh
cargo test --manifest-path src-tauri/Cargo.toml live_music -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_lyrics -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_translation -- --ignored --nocapture
```

The two live audio tests require ACE Music and a GPU. They generate a recording, check the audio, title and replay, then remove their test recording. The vocal test also needs a local text model.

```sh
cargo test --manifest-path src-tauri/Cargo.toml live_ace -- --ignored --nocapture
cargo test --manifest-path src-tauri/Cargo.toml live_vocal_ace -- --ignored --nocapture
```

## Add a station or mood

Edit `waves` or `moods` in [src/catalog.json](../src/catalog.json). Use a unique ID. For a station, supply `public/art/<id>.webp`, a sound description, a base tempo, instruments, rhythms and titles. See the [cover scenes](../src/covers) for animations. Rebuild after changes.

- Set `name` and `nameEn` for the two interfaces. If the genre needs translation, add `genreEn`. Keep `titlesEn` in the same order as `titles`. Only display and export names change.
- Describe the emotional tone in `atmosphere` in Russian and `atmosphereEn` in English, without a genre or fixed plot. The Russian text is the fallback. Without a station atmosphere the model uses the mood.
- List vocal languages in English in the optional `languages` array. One entry fixes the language, several allow random selection and an empty or missing array leaves the choice to the model.

For example, **Tokyo in the 80s** includes these fields.

```json
{
  "atmosphere": "беззаботность и лёгкий флирт с оттенком ностальгии",
  "atmosphereEn": "carefree flirtation with a touch of nostalgia",
  "languages": ["Japanese", "English"]
}
```

Keep interface strings and native message IDs in [src/i18n.ts](../src/i18n.ts). Run `npm test` to check both languages.

## Publish a release

[GitHub Actions](../.github/workflows/ci.yml) tests pull requests, pushes to `master` and version tags. It builds the x86-64 AppImage on Ubuntu 22.04, opens the packaged window on Xvfb and uploads the AppImage and SHA-256 checksum as a workflow artifact. A manual run only tests and builds.

1. Update the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. Refresh both lockfiles with `npm install --package-lock-only` and `cargo check --manifest-path src-tauri/Cargo.toml`.
2. Commit the changes and wait for the checks on `master` to pass. From that commit, push a matching tag.

   ```sh
   tag="v$(node -p "require('./package.json').version")"
   git tag -a "$tag" -m "Endless Radio $tag"
   git push origin "$tag"
   ```

Only a matching `vMAJOR.MINOR.PATCH` tag triggers publication after all checks pass. The release job verifies the checksum before publishing both files. To verify a download, place both files in one directory and run `sha256sum --check Endless-Radio-x86_64.AppImage.sha256`.
