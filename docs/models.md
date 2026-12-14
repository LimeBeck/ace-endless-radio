# Local models, lyrics and personalization

[Endless Radio](../README.md) · [Русский](models.ru.md) · [Player guide](player.md)

ACE Music V1 Flash is enough for instrumental radio. An optional local text model writes music prompts, song lyrics and translations. Endless Radio does not download models for you.

## Connect a text model

Choose one of these options, then open **Settings** and refresh the model list.

- **[Ollama](https://ollama.com/)**. Run the local service on `127.0.0.1:11434` and install a text model with a command such as `ollama pull qwen3:1.7b`. The player skips cloud and embedding-only models and asks Ollama to unload the model after inference.
- **[llama.cpp](https://github.com/ggml-org/llama.cpp)**. Put a recent `llama-cli` on `PATH` and a chat-capable `.gguf` file or symlink in `~/.local/share/local.endless.ace-radio/models/`. If you set `XDG_DATA_HOME`, use `$XDG_DATA_HOME/local.endless.ace-radio/models/`. [Qwen3.5 0.8B Q4_K_M](https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/blob/main/Qwen3.5-0.8B-Q4_K_M.gguf) is a tested example. The player runs the CLI offline and waits for it to exit before submitting audio jobs.

Under **Model for ACE prompts and lyrics**, select a model or leave **Automatic** to use the smallest detected model by file size.

## Vocals

| Mode | What to expect |
| --- | --- |
| Never (default) | Instrumental tracks only. |
| Sometimes | About one song in three. If lyrics fail, the player continues with an instrumental. |
| Always | Lyrics for every new track. The player reports errors and retries. |

For each song, the radio chooses a language from the [station catalog](../src/catalog.json). For example, **Edo Period** uses Japanese and **Soviet Dacha** uses Russian. Without a language list, the text model chooses. Quality depends on both models' language support.

The model gets a mood and the atmosphere of the station. It writes a story, verses, a chorus and a bridge, then picks a title from a detail in the story. If the title or lyrics copy the mood label, its transliteration or the full mood hint, the radio requests one rewrite. Only the lyrics go into the vocal field. Instrumental titles come from the catalog.

## Read, translate or copy lyrics

Click **Lyrics** in the player. When the song is in another language, choose **Translate to English** or **Перевести на русский**, depending on your interface language. The original stays visible while the local model works. Use **Show original** to return to it. Small models can mistranslate individual lines.

Translations stay in memory. The original lyrics and recording in ACE remain unchanged. **Copy** copies the displayed version. Select lines and use Ctrl+C for an excerpt.

## How favorites influence the music

With **Use my favorites** enabled, the latest 80 favorites influence instrument, rhythm and tempo choices. Recent matches for both station and mood carry the most weight. Other choices remain possible. Removing a favorite removes its influence on new requests. Queued tracks and ACE model weights stay unchanged.

The text model writes a separate English music prompt for each track, including instrumentals. It receives the station sound, mood, tempo, lead instrument and rhythm, plus a recent arrangement to vary the opening, timbre and phrasing. Up to three matching favorites contribute musical details. Closely related tracks can also contribute short descriptions of their arrangements. Titles, lyrics and audio from favorites stay out of the prompt. The lyrics request excludes station names, genres and favorite examples.

The player checks the tempo and vocal mode before submitting the prompt. If the model is unavailable or the description is invalid, the player builds a prompt from the catalog.
