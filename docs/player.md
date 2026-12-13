# Player guide

[ACE Radio](../README.md) · [Русский](player.ru.md) · [Vocals and personalization](models.md)

![ACE Radio showing the player, mood selector and station cards](ace-radio.en.png)

## Tune in

Pick a mood and click a station card, or press **Play** to start the selected station. Scroll down for all 28 stations. Each works with all six moods.

- Try **Ancient China** with **Dreamy** for pentatonic melodies, plucked strings and bamboo flutes. [Cranes over the Yangtze](cranes-over-the-yangtze.mp3?raw=1) is one such recording.
- **Tokyo in the 80s** mixes city pop, jazz harmonies and funk bass. Its songs are in Japanese or English. **Russian Doomer** pairs Russian vocals with post-punk guitar and drum machines.
- **Sunny Jamaica** plays reggae, **Bristol in the 90s** plays trip-hop and **Backstage** plays symphonic and progressive metal.

Change the station or mood while listening and the current track keeps playing until the new one is ready. When paused, the player keeps your position and prepares one track ahead. If you change stations on pause, pressing **Play** waits for the new station.

In **Settings**, choose a crossfade from 1 to 10 seconds. **Interface language** switches between English and Russian. The first launch uses Russian on Russian-language systems and English elsewhere. The player remembers your choice. The station determines the [language of the vocals](models.md).

## Save or replay

Click the heart to add a track to **Favorites**. With **Use my favorites** enabled, future requests favor similar tempos, rhythms and instruments. **History** holds the last 12 distinct tracks. Replay an entry from either list to hear that recording, then continue on its station and mood.

Click the download arrow in the player or either list. Pick a destination and format (MP3 by default, FLAC or WAV). You can export without starting playback. If ACE is still generating audio, the player waits for the full recording. You can switch stations, but keep the app open until you see the confirmation. Exported files stay on disk even if you remove the favorite or delete the recording from ACE.

## Keyboard and display

| Key | Action |
| --- | --- |
| Space | Play or pause when a button does not have keyboard focus |
| F11 | Enter or leave full screen |
| H | Toggle full-screen controls |
| Tab | Restore hidden controls |
| Esc | Leave full screen |

You can also double-click the cover or use its top-right button for full screen. Click the cover to show hidden controls. Playback continues when you return to the previous tab.

**Animated covers** moves the main cover and the thumbnail under the pointer. Each station cycles through three scenes, fading between them over 4–8 seconds independently of track changes. The same scene appears on every visible instance of a station. Motion continues while paused and rendering stops when the window is hidden. [Watch the covers](live-covers.mp4?raw=1).

**Sync effects to the music** drives the spectrum, cover glow and play ring from 25 frequency bands of the stereo mix. It uses no microphone. Muting or pausing stops these effects. Both motion settings follow the system reduced-motion preference until you override them.

## If playback takes time to start

ACE Radio was tested with ACE Music V1 Flash 0.1.2 on Linux. It calls the [local API](https://github.com/ACE-Music/ACE-Music-V1-Flash/blob/main/docs/API.md) at `127.0.0.1`, using the port in `~/.config/acemusic/service.json` or `23765` by default.

- **Disconnected.** Press Play to start the service. If that fails, open ACE Music and check that its models have finished installing. The radio looks for `~/.local/share/acemusic/desktop/bin/acemusic` or `acemusic` on `PATH` to run `service start`.
- **Queued in ACE.** The player waits for the accepted job, even if its event file has yet to appear. The first request may also need to load the models.
- **Buffering.** ACE streams 48 kHz stereo audio. Playback can begin after eight seconds of audio arrive, or sooner for a completed shorter recording. ACE chooses the duration. The player shows the planned time or `–:––`, then the final duration. If the next track runs late, the current one loops with a crossfade.

The shared ACE service keeps running when you quit the radio. Stop it in ACE Music to release memory.

## Where recordings live

The default profile is `~/.local/share/local.endless.ace-radio/profile.json`. Recordings live in the **ACE Radio** workspace in ACE Music. Deleting one there prevents replay. Export a copy to keep it independently.

Before generating new tracks, the radio cleans up its older temporary recordings. It keeps favorites, history, queued tracks and active exports. It checks the recording ID, workspace, title, generation settings, rating and playlists before removal. Tracks you rename, move, rate or add to a playlist in ACE are preserved. Favorites continue to use disk space.
