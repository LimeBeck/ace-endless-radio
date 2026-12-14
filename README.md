# ACE Radio

[![Latest release](https://img.shields.io/github/v/release/LimeBeck/ace-endless-radio)](https://github.com/LimeBeck/ace-endless-radio/releases/latest)
[![Linux CI](https://github.com/LimeBeck/ace-endless-radio/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/LimeBeck/ace-endless-radio/actions/workflows/ci.yml)
[![Linux x86-64](https://img.shields.io/badge/Linux-x86--64-326994?logo=linux&logoColor=white)](#system-requirements)

[Русский](README.ru.md) · [Download for Linux](https://github.com/LimeBeck/ace-endless-radio/releases/latest) · [Build from source](docs/development.md)

Pick a station and a mood. ACE Radio uses [ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash) on your Linux computer to generate new music as you listen. It prepares the next track in the background and crossfades into it.

https://github.com/user-attachments/assets/64ebb5c9-f3aa-4c60-ad79-593a6ccc1814

*“Cranes over the Yangtze” was generated on the Ancient China station in the Dreamy mood.* [Listen to the full track](docs/cranes-over-the-yangtze.mp3?raw=1) · [Download the demo](docs/ace-radio.en.mp4?raw=1)

## What’s new in 0.2.0

- [Prepare up to three tracks ahead](docs/player.md#tracks-ahead). Choose **Settings → Tracks ahead → 3** and wait for **3/3** to skip three times without waiting for generation.
- [Search Favorites and History](docs/player.md#find-a-recording) by title, station or tempo. Use [media keys or a sleep timer](docs/player.md#sleep-timer-and-media-keys) to control playback.
- Click **ACE Music** to [check the models, audio output and generation speed](docs/player.md#diagnostics).

[All changes](CHANGELOG.md) · [Update the AppImage](docs/player.md#update-the-appimage)

## System requirements

The player runs on **Linux x86-64** with a graphical desktop and an audio output. For music generation, install ACE Music V1 Flash separately. Allow about **13 GB** for its models, plus space for the runtime and recordings. A supported NVIDIA or AMD GPU is recommended. The [ACE Music installation guide](https://github.com/ACE-Music/ACE-Music-V1-Flash/blob/main/docs/INSTALL.md) covers GPUs with 8 GB of VRAM and CPU options.

## Start listening

1. [Install ACE Music V1 Flash](https://github.com/ACE-Music/ACE-Music-V1-Flash#readme) and let it download its models. These are separate from the player.
2. Download [ACE-Radio-x86_64.AppImage](https://github.com/LimeBeck/ace-endless-radio/releases/latest/download/ACE-Radio-x86_64.AppImage) and run these commands in the download folder.

   ```sh
   chmod +x ACE-Radio-x86_64.AppImage
   ./ACE-Radio-x86_64.AppImage
   ```

3. Pick one of six moods and click one of 28 stations. The first track can take a little longer while the models load.

Switch between English and Russian in **Settings → Interface language**. Click the heart to save a favorite and influence future tracks. Use the download button to keep a copy as MP3, FLAC or WAV.

Playback starts with instrumental music. To add vocals, [set up a local text model](docs/models.md) with Ollama or llama.cpp.

## How a track is generated

```mermaid
flowchart TD
    Station["Station and mood"] --> Mix["Choose tempo, instrument and rhythm"]
    Likes["Favorites, if enabled"] -.-> Mix
    Mix -->|Songs only| Lyrics["Local model writes lyrics and a title"]
    Mix --> Prompt["Music prompt from the local model or catalog"]
    Lyrics -->|Lyrics| ACE["ACE Music V1 Flash generates and streams audio"]
    Prompt --> ACE
    ACE -->|8 seconds buffered| Play["Start playback or crossfade"]
    ACE -->|Generation complete| Next["Prepare another track if the queue has room"]
```

For songs, the model writes lyrics first and describes the music in a separate request. Replaying a track uses the original recording.

## Documentation

- [Player guide](docs/player.md) — stations, shortcuts, animated covers, exports and storage
- [Local models](docs/models.md) — vocals, lyrics, translation and personalization
- [Development](docs/development.md) — building, testing, adding stations and publishing releases
