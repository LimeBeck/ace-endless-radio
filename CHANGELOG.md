# Changelog

[Player guide](docs/player.md) · [Update the AppImage](docs/player.md#update-the-appimage) · [Русский](CHANGELOG.ru.md)

## [0.2.1](https://github.com/LimeBeck/ace-endless-radio/releases/tag/v0.2.1) — 2026-12-14

- The player is now **Endless Radio** and has a new icon. [Updating the AppImage](docs/player.md#update-the-appimage) keeps your profile, settings and history. The new filename is `Endless-Radio-x86_64.AppImage`.
- The [ACE Music](https://acemusic.ai) link opens the model developer’s website. Click the connection icon beside it for diagnostics.
- The player code is available under the [Apache License 2.0](LICENSE). You can find both the player license and the model license in Settings.

## [0.2.0](https://github.com/LimeBeck/ace-endless-radio/releases/tag/v0.2.0) — 2026-12-14

### Playback and library

- Choose [one, two or three tracks ahead](docs/player.md#tracks-ahead). The queue starts at one and remembers your choice. The counter shows how many tracks are ready to play.
- Set a sleep timer for up to two hours. Control playback and volume from the Linux desktop with [MPRIS](docs/player.md#sleep-timer-and-media-keys).
- [Search Favorites and History](docs/player.md#find-a-recording) by title, genre, station, mood, vocal language or tempo. Combine filters and load long lists 50 tracks at a time.
- The compact player now slides into view as you scroll. Click the station name to scroll smoothly back to the main player.

### Diagnostics and recovery

- Check the ACE service, models, audio output, media controls, storage and generation speed in [Diagnostics](docs/player.md#diagnostics). Find the running version and GitHub link at the bottom of Settings.
- Interrupted audio downloads retry from the last position up to three times. Waiting and streaming share a 15-minute limit per request.
- The player keeps a [profile backup](docs/player.md#where-recordings-live) and restores it if the main file is missing or damaged. It disables saving if recovery fails or the profile comes from a newer version.

[Compare 0.1.0 and 0.2.0](https://github.com/LimeBeck/ace-endless-radio/compare/v0.1.0...v0.2.0)

## [0.1.0](https://github.com/LimeBeck/ace-endless-radio/releases/tag/v0.1.0) — 2026-12-14

- First Linux x86-64 AppImage with English and Russian controls, 28 stations and six moods.
- Local streaming through ACE Music V1 Flash, adjustable crossfades, animated covers and full-screen playback.
- Favorites, history, personalized music prompts and export to MP3, FLAC or WAV.
- Optional [local text models](docs/models.md) for song titles, lyrics and translation through Ollama or llama.cpp.
