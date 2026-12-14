# Player guide

[Endless Radio](../README.md) · [Русский](player.ru.md) · [Vocals and personalization](models.md)

![Endless Radio 0.2.1 playing Tokyo in the 80s with three tracks ready and the sleep timer running](endless-radio.en.png)

*The screenshots use sample data. Your devices, models and diagnostic readings will vary.*

## Tune in

Pick a mood and click a station card, or press **Play** to start the selected station. Scroll down for all 28 stations. Each works with all six moods.

- Try **Ancient China** with **Dreamy** for pentatonic melodies, plucked strings and bamboo flutes. [Cranes over the Yangtze](cranes-over-the-yangtze.mp3?raw=1) is one such recording.
- **Tokyo in the 80s** mixes city pop, jazz harmonies and funk bass. Its songs are in Japanese or English. Listen to [Cobalt Brushstrokes](cobalt-brushstrokes.mp3?raw=1) from the demo. **Russian Doomer** pairs Russian vocals with post-punk guitar and drum machines.
- **Sunny Jamaica** plays reggae, **Bristol in the 90s** plays trip-hop and **Backstage** plays symphonic and progressive metal.

Change the station or mood while listening and the current track keeps playing until the new one is ready. When paused, the player keeps your position and continues filling the queue. If you change stations on pause, pressing **Play** waits for the new station.

In **Settings**, choose a crossfade from 1 to 10 seconds. **Interface language** switches between English and Russian. The first launch uses Russian on Russian-language systems and English elsewhere. The player remembers your choice. The station determines the [language of the vocals](models.md).

## Version and GitHub

Click the gear in the upper right and scroll to the bottom of **Settings**. The last section shows the player version and links to the licenses for the player and the model. Click **GitHub** to open the [project repository](https://github.com/LimeBeck/ace-endless-radio) in your default browser. If the browser fails to open, copy the address that appears below the link.

<details>
<summary>Show all settings in version 0.2.1</summary>

![Settings from the sleep timer and queue size down to the version number and GitHub link](settings.en.png)

</details>

## Update the AppImage

1. Open the [latest release](https://github.com/LimeBeck/ace-endless-radio/releases/latest). Download the `.AppImage` and `.AppImage.sha256` files from that release into an empty folder. Keep their original names.
2. In that folder, verify the checksum and make the download executable.

   ```sh
   sha256sum --check ./*.AppImage.sha256 && chmod +x ./*.AppImage
   ```

3. If verification succeeds, let any exports finish and quit the player. Replace the old AppImage at the same path to keep existing shortcuts working. Launch it and check the version in Settings.

Replacing the AppImage preserves your settings, history and favorites in a separate [profile](#where-recordings-live). If you installed from source, follow the [local build instructions](development.md#install-locally-or-build-an-appimage).

## Save or replay

Click the heart to add a track to **Favorites**. With **Use my favorites** enabled, future requests favor similar tempos, rhythms and instruments. **History** holds the last 12 distinct tracks. Replay an entry from either list to hear that recording, then continue on its station and mood.

Click the download arrow in the player or either list. Pick a destination and format (MP3 by default, FLAC or WAV). You can export without starting playback. If ACE is still generating audio, the player waits for the full recording. You can switch stations, but keep the app open until you see the confirmation. Exported files stay on disk even if you remove the favorite or delete the recording from ACE.

## Tracks ahead

In **Settings → Tracks ahead**, choose 1 (default), 2 or 3. The current recording does not count toward this limit. To skip several times in a row, choose 3 and wait for **3/3** beside the next title. The counter shows how many tracks can start playing. At the default depth, the next title alone indicates readiness.

![The queue counter reads 2/3 beside the next track, Sails of Yokohama](queue.en.png)

**2/3** means you can skip twice while the radio prepares the third track. The radio generates one track at a time and refills the queue after each switch. If the next track is still buffering, the current one keeps playing until the transition can begin. Three tracks lasting three minutes each use approximately 198 MiB of memory for audio alone.

Lowering the limit keeps the nearest tracks. Changing station or mood or replaying a recording replaces the queue. Tracks enter History only when playback begins. The depth setting survives restarts.

## Find a recording

In Favorites or History, search by the displayed title, genre, station, mood, vocal language or tempo. Try `Tokyo 110` for tracks from Tokyo in the 80s at 110 BPM. Both English and Russian catalog labels work. Combine this with station, mood and vocal filters. The reset arrow clears the filters and query. **Show more** displays the next 50 results.

![History shows two instrumental tracks matching “Tokyo 110”](search.en.png)

## Sleep timer and media keys

Choose 1 to 120 minutes in **Settings → Sleep timer**. Click the countdown next to ACE Music to change or cancel it. It keeps counting while paused or minimized and resets when the app exits. When time runs out, playback stops and the radio cancels pending generation except for favorites and exports. The shared ACE service stays running.

On Linux desktops with MPRIS support, use the system player to play, pause, stop, skip, return to the previous history item or adjust volume. It displays the track title and station. Seeking is unavailable.

## Keyboard and display

| Key | Action |
| --- | --- |
| Space | Play or pause when a button does not have keyboard focus |
| F11 | Enter or leave full screen |
| H | Toggle full-screen controls |
| Tab | Restore hidden controls |
| Esc | Leave full screen |

You can also double-click the cover or use its top-right button for full screen. The ACE Music link stays visible when you hide the controls. Click the cover to show the controls again. Playback continues when you return to the previous tab.

**Animated covers** moves the main cover and the thumbnail under the pointer. Each station cycles through three scenes, fading between them over 4–8 seconds independently of track changes. The same scene appears on every visible instance of a station. Motion continues while paused and rendering stops when the window is hidden. [Watch the covers](live-covers.mp4?raw=1).

**Sync effects to the music** drives the spectrum, cover glow and play ring from 25 frequency bands of the stereo mix. It uses no microphone. Muting or pausing stops these effects. Both motion settings follow the system reduced-motion preference until you override them.

## Diagnostics

Click the connection icon next to **ACE Music** at the top of the window or **Settings → Diagnostics**. Check the service port, music model readiness, default audio output, selected text model and MPRIS connection. The checks do not start generation. Click **Check again** after making changes.

![Diagnostics showing ACE Music, models, audio output, MPRIS, recording size and generation speed](diagnostics.en.png)

Disk usage covers radio session folders under the standard ACE location `~/.local/share/acemusic/outputs/versions/`. It excludes model weights and exports. If any folder is inaccessible, the player reports that the total is unavailable.

After audio starts arriving, the panel shows the most recent generation speed. For example, 1.2× means an average of 1.2 seconds of audio per second since generation began. This excludes queue time and replays.

## If playback takes time to start

Endless Radio was tested with ACE Music V1 Flash 0.1.2 on Linux. It calls the [local API](https://github.com/ACE-Music/ACE-Music-V1-Flash/blob/main/docs/API.md) at `127.0.0.1`, using the port in `~/.config/acemusic/service.json` or `23765` by default.

- **Disconnected.** Press Play to start the service. If that fails, open ACE Music and check that its models have finished installing. The radio looks for `~/.local/share/acemusic/desktop/bin/acemusic` or `acemusic` on `PATH` to run `service start`.
- **Queued in ACE.** The player waits for the accepted job, even if its event file has yet to appear. The first request may also need to load the models.
- **Buffering.** ACE streams 48 kHz stereo audio. Playback can begin after eight seconds of audio arrive, or sooner for a completed shorter recording. ACE chooses the duration. The player shows the planned time or `–:––`, then the final duration. If the next track runs late, the current one loops with a crossfade.

An interrupted read retries up to three times at the same offset in the same session. If recovery fails, the player drops an incomplete queued clip. A track already on air can keep playing its buffer until the next track arrives. The limit for waiting and streaming is 15 minutes per request.

The shared ACE service keeps running when you quit the radio. Stop it in ACE Music to release memory.

## Where recordings live

The default profile is `~/.local/share/local.endless.ace-radio/profile.json`. New recordings live in the **Endless Radio** workspace in ACE Music. Tracks from versions up to 0.2.0 stay in **ACE Radio**. Deleting one there prevents replay. Export a copy to keep it independently.

Before generating new tracks, the radio cleans up its older temporary recordings. It keeps favorites, history, queued tracks and active exports. It checks the recording ID, workspace, title, generation settings, rating and playlists before removal. Tracks you rename, move, rate or add to a playlist in ACE are preserved. Favorites continue to use disk space.

Each save keeps the previous good profile in `profile.bak`. If the main file is missing or damaged, the radio restores the backup and keeps any damaged original as `profile.damaged-…`. If recovery fails or the profile version is unsupported, it shows a warning and disables saving. Close the app and copy your profile files elsewhere before attempting manual recovery.
