//! Local inference for song lyrics, ACE music captions and translation.
use crate::music::{plain_title, Track};
use crate::player::Shared;
use crate::{llama, Language};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    time::Duration,
};

const API: &str = "http://127.0.0.1:11434/api";
const UNAVAILABLE: &str = "@installModel";
type Result<T> = std::result::Result<T, String>;

fn client(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build()
        .into()
}

fn local(row: &Value) -> bool {
    !["remote_host", "remote_model"]
        .iter()
        .any(|key| row[*key].as_str().is_some_and(|s| !s.is_empty()))
}

fn capabilities(info: &Value, name: &str) -> (bool, bool) {
    let supports = |cap: &str| {
        info["capabilities"]
            .as_array()
            .is_some_and(|list| list.iter().any(|s| s == cap))
    };
    let remote = name.to_ascii_lowercase();
    let allowed = !name.is_empty()
        && !remote.ends_with(":cloud")
        && !remote.ends_with("-cloud")
        && local(info)
        && supports("completion");
    (allowed, supports("thinking"))
}

#[derive(Debug)]
struct Model {
    name: String,
    size: u64,
    engine: Engine,
}

#[derive(Debug)]
enum Engine {
    Llama(std::path::PathBuf),
    Ollama { tag: String, thinking: bool },
}

fn ollama_models(selected: &str) -> Result<Vec<Model>> {
    let agent = client(4);
    let data: Value = agent
        .get(format!("{API}/tags"))
        .call()
        .map_err(|_| UNAVAILABLE)?
        .body_mut()
        .read_json()
        .map_err(|_| UNAVAILABLE)?;
    let mut rows: Vec<_> = data["models"]
        .as_array()
        .ok_or(UNAVAILABLE)?
        .iter()
        .filter(|r| local(r))
        .collect();
    rows.sort_by_key(|r| r["size"].as_u64().unwrap_or(u64::MAX));
    let mut models = Vec::new();
    for row in rows {
        let Some(name) = row["name"].as_str() else {
            continue;
        };
        let label = format!("Ollama · {name}");
        if !selected.is_empty() && label != selected {
            continue;
        }
        let Ok(mut reply) = agent
            .post(format!("{API}/show"))
            .send_json(json!({"model":name}))
        else {
            continue;
        };
        let Ok(info) = reply.body_mut().read_json::<Value>() else {
            continue;
        };
        let (allowed, thinking) = capabilities(&info, name);
        if allowed {
            models.push(Model {
                name: label,
                size: row["size"].as_u64().unwrap_or(u64::MAX),
                engine: Engine::Ollama {
                    tag: name.into(),
                    thinking,
                },
            });
        }
    }
    Ok(models)
}

fn discover(selected: &str) -> Result<Vec<Model>> {
    let mut models = Vec::new();
    for (path, size) in llama::models() {
        let name = format!(
            "llama.cpp · {}",
            path.file_stem().unwrap().to_string_lossy()
        );
        if selected.is_empty() || selected == name {
            models.push(Model {
                name,
                size,
                engine: Engine::Llama(path),
            });
        }
    }
    if selected.is_empty() || selected.starts_with("Ollama · ") {
        match ollama_models(selected) {
            Ok(list) => models.extend(list),
            Err(e) if models.is_empty() => return Err(e),
            Err(_) => {}
        }
    }
    models.sort_by_key(|m| m.size);
    Ok(models)
}

#[tauri::command]
pub async fn local_models() -> Result<Vec<String>> {
    tauri::async_runtime::spawn_blocking(|| Ok(discover("")?.into_iter().map(|m| m.name).collect()))
        .await
        .map_err(|_| UNAVAILABLE)?
}

#[derive(Clone, Copy)]
pub enum Task<'a> {
    Music {
        seed: u32,
    },
    Song {
        language: Option<&'a str>,
        seed: u32,
    },
    Translate(usize, Language),
}

fn schema(task: Task) -> Value {
    if let Task::Music { .. } = task {
        return json!({
            "type":"object", "required":["caption"], "additionalProperties":false,
            "properties":{"caption":{"type":"string","minLength":60,"maxLength":640}}
        });
    }
    if let Task::Translate(count, _) = task {
        return json!({
            "type": "object", "required": ["lines"], "additionalProperties": false,
            "properties": {"lines": {"type":"array", "items":{"type":"string"},
                                     "minItems": count, "maxItems": count}}
        });
    }
    let section = json!({"type":"array","items":{"type":"string"},"minItems":4,"maxItems":4});
    json!({
        "type":"object","required":["about","verse1","chorus","verse2","bridge","title"],
        "properties":{"about":{"type":"string","minLength":1,"maxLength":141},
                      "verse1":section,"chorus":section,"verse2":section,"bridge":section,"title":{"type":"string"}},
        "additionalProperties":false
    })
}

// Plan the subject before the first verse, in the same inference pass.
// Quoted UI labels can turn into names or hooks, even in another alphabet.
fn prompt(track: &Track, language: Option<&str>) -> String {
    let tone = track.lyric_setting(language);
    if language == Some("Russian") {
        return format!(
            "Напиши песню на русском языке. Ориентир для интонации — {tone}. \
             Сначала придумай свою тему под это настроение. Одним предложением опиши, что происходит с героем и что для него меняется. \
             Затем напиши песню об этом. Раскрой тему через поступки и точные детали, в припеве вырази главное чувство героя. \
             Пиши естественными фразами. Согласуй слова в роде, числе и падеже, даже если придётся отказаться от рифмы. Завершай мысль в каждом четверостишии. \
             Не упоминай жанр или радиостанцию. В конце дай песне короткое название по конкретной детали из сюжета. \
             Не переноси слова из описания настроения в название или строки песни, даже в транслитерации."
        );
    }
    let language = language.unwrap_or("a language of your choice");
    format!(
        "Write an original song in {language}. Let the voice convey {tone}. \
         First invent a subject that fits this feeling. In one sentence describe what happens to someone and what changes for them. \
         Then write the song about that situation. Show it through actions and specific details. Let the chorus express the central feeling. \
         Avoid naming music genres or radio stations. End with a short plain title in the same language drawn from a specific detail in the story. \
         Never copy or transliterate the mood description into the title or lyrics."
    )
}

#[derive(Deserialize)]
struct Song {
    about: String,
    title: String,
    verse1: [String; 4],
    chorus: [String; 4],
    verse2: [String; 4],
    bridge: [String; 4],
}

impl Song {
    // llama.cpp writes plain stanzas. Ollama returns the same sections as JSON.
    fn parse(content: &str) -> Option<Self> {
        let Some(content) = content.strip_prefix("[Theme]\n") else {
            return serde_json::from_str(content).ok();
        };
        let (about, content) = content.split_once("\n\n")?;
        let (body, title) = content.rsplit_once("\n\n[Title]\n")?;
        let mut lines = body.lines();
        let mut stanza = |header: &str| -> Option<[String; 4]> {
            if lines.find(|line| !line.is_empty())? != header {
                return None;
            }
            lines
                .by_ref()
                .take(4)
                .map(str::to_owned)
                .collect::<Vec<_>>()
                .try_into()
                .ok()
        };
        let song = Self {
            about: about.to_owned(),
            title: title.to_owned(),
            verse1: stanza("[Verse 1]")?,
            chorus: stanza("[Chorus]")?,
            verse2: stanza("[Verse 2]")?,
            bridge: stanza("[Bridge]")?,
        };
        lines.all(str::is_empty).then_some(song)
    }
}

pub struct WrittenSong {
    pub title: String,
    pub lyrics: String,
}

impl WrittenSong {
    fn echoes_mood(&self, terms: [&str; 2]) -> bool {
        fn words(text: &str) -> Vec<&str> {
            text.split(|c: char| !c.is_alphabetic())
                .filter(|word| !word.is_empty())
                .collect()
        }
        let text = format!("{}\n{}", self.title, self.lyrics).to_lowercase();
        let tokens = words(&text);
        // Match complete labels and descriptions, not individual words like "мечта".
        if terms.iter().any(|term| {
            let lower = term.to_lowercase();
            let phrase = words(&lower);
            !phrase.is_empty() && tokens.windows(phrase.len()).any(|part| part == phrase)
        }) {
            return true;
        }
        // Latin-only grammars sometimes distort the ending of a Russian label.
        tokens.iter().any(|word| {
            (word.len() >= 8 && word.starts_with("mecht"))
                || ["spokoino", "spokoyno", "energichn", "radostno", "grustno"]
                    .iter()
                    .any(|prefix| word.starts_with(prefix))
                || (*word == "fokus" && terms[0] == "Фокус")
        })
    }
}

fn format_lyrics(content: &str, language: Option<&str>) -> Result<WrittenSong> {
    const INVALID: &str = "@incompleteLyrics";
    let song = Song::parse(content).ok_or(INVALID)?;
    if !song.about.chars().any(char::is_alphabetic) || song.about.contains(['\n', '\r', '[', ']']) {
        return Err(INVALID.into());
    }
    let title = plain_title(&song.title);
    if !title.chars().any(char::is_alphabetic)
        || title.chars().any(char::is_control)
        || title.contains(['[', ']', '<', '>', '�'])
        || title.chars().count() > 120
    {
        return Err(INVALID.into());
    }
    let mut text = String::new();
    for (tag, section) in [
        ("Verse", &song.verse1),
        ("Chorus", &song.chorus),
        ("Verse", &song.verse2),
        ("Chorus", &song.chorus),
        ("Bridge", &song.bridge),
        ("Chorus", &song.chorus),
    ] {
        text.push_str(&format!("[{tag}]\n"));
        for line in section {
            let line = line.trim();
            let label = line
                .trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == ':')
                .to_ascii_lowercase();
            if matches!(
                label.as_str(),
                "verse" | "chorus" | "bridge" | "instrumental"
            ) || !line.chars().any(char::is_alphabetic)
                || line.contains(['[', ']', '\n', '\r', '<', '>', '_', '{', '}', '�', ':'])
                || line.chars().count() > 120
            {
                return Err(INVALID.into());
            }
            text.push_str(line);
            text.push('\n');
        }
        text.push('\n');
    }
    let correct_script = |c: char| match language {
        Some("Russian") => matches!(c, 'А'..='я' | 'ё' | 'Ё'),
        Some("English" | "Swedish" | "Spanish" | "French" | "Portuguese") => {
            c.is_ascii_alphabetic()
        }
        Some("Chinese" | "Mandarin Chinese" | "Cantonese") => ('一'..='鿿').contains(&c),
        Some("Japanese") => ('ぁ'..='ヿ').contains(&c),
        Some("Korean") => ('가'..='힣').contains(&c),
        _ => true,
    };
    let lines = text
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('['));
    if lines
        .clone()
        .filter(|line| line.chars().any(correct_script))
        .count()
        < 16
    {
        return Err("@wrongLanguage".into());
    }
    let unique: std::collections::HashSet<_> = lines.collect();
    if unique.len() < 11 {
        return Err("@repeatedLines".into());
    }
    Ok(WrittenSong {
        title,
        lyrics: text.trim_end().to_owned(),
    })
}

// Translation and track preparation can overlap. Run a single model
// at a time without holding the audio state lock during inference.
fn complete(
    task: Task,
    prompt: &str,
    selected: &str,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    static INFERENCE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INFERENCE.lock().map_err(|_| "@modelUnavailable")?;
    if cancelled() {
        return Err("@cancelled".into());
    }
    let model = discover(selected)?
        .into_iter()
        .next()
        .ok_or("@modelMissing")?;
    if cancelled() {
        return Err("@cancelled".into());
    }
    match model.engine {
        Engine::Llama(path) => llama::generate(&path, prompt, task, cancelled),
        Engine::Ollama { tag, thinking } => ollama_chat(&tag, thinking, prompt, task, cancelled),
    }
}

pub fn write_song(
    track: &Track,
    selected: &str,
    cancelled: impl Fn() -> bool,
) -> Result<WrittenSong> {
    compose_song(track, |task, prompt| {
        complete(task, prompt, selected, &cancelled)
    })
}

fn compose_song(
    track: &Track,
    mut generate: impl FnMut(Task, &str) -> Result<String>,
) -> Result<WrittenSong> {
    let language = track
        .vocal
        .as_ref()
        .ok_or("@instrumental")?
        .language
        .as_deref();
    let prompt = prompt(track, language);
    // Rewrite the whole song once, preserving rhyme and metre instead of deleting words.
    for seed in [track.seed, track.seed.wrapping_add(1)] {
        let content = generate(Task::Song { language, seed }, &prompt)?;
        let song = format_lyrics(&content, language)?;
        if !song.echoes_mood(track.mood_terms(language)) {
            return Ok(song);
        }
    }
    Err("@repeatedMood".into())
}

pub fn write_music(
    track: &Track,
    context: &str,
    selected: &str,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    let content = complete(
        Task::Music { seed: track.seed },
        &track.music_prompt(context),
        selected,
        cancelled,
    )?;
    music_caption(track, &content).ok_or_else(|| {
        #[cfg(test)]
        eprintln!("Rejected caption: {content}");
        "@noCaption".into()
    })
}

fn music_caption(track: &Track, content: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Response {
        caption: String,
    }
    let response: Response = serde_json::from_str(content).ok()?;
    let mut caption = response.caption.trim().to_owned();
    if !(60..=640).contains(&caption.chars().count())
        || caption.contains(['[', ']', '{', '}', '*', '<', '>', '\n', '\r', '�'])
        || caption.chars().filter(char::is_ascii_alphabetic).count() < 40
    {
        return None;
    }
    let lower = caption.to_ascii_lowercase();
    let incompatible: &[&str] = if track.vocal.is_some() {
        &[
            "no vocals",
            "without vocals",
            "instrumental only",
            "purely instrumental",
        ]
    } else {
        &[
            "vocal",
            "singer",
            "singing",
            "choir",
            "spoken word",
            "lyrics",
        ]
    };
    if lower.contains("as an ai") || incompatible.iter().any(|s| lower.contains(s)) {
        return None;
    }
    // Some models echo a tempo from the brief or a favourite. Keep just
    // one tempo and make it match the numeric BPM sent in the request.
    if let Some(index) = lower.find("bpm") {
        let before = lower[..index].trim_end();
        let start = before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        if start == before.len() || lower[index + 3..].contains("bpm") {
            return None;
        }
        caption.replace_range(start..index + 3, &format!("{} BPM", track.bpm));
    }
    Some(track.caption(&caption))
}

fn ollama_chat(
    name: &str,
    thinking: bool,
    prompt: &str,
    task: Task,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    let options = match task {
        Task::Music { seed } => {
            json!({"temperature":0.9,"repeat_penalty":1.08,"num_ctx":2048,"num_predict":240,"seed":seed})
        }
        Task::Song { seed, .. } => {
            json!({"temperature":0.65,"repeat_penalty":1.04,"num_ctx":2048,"num_predict":800,"seed":seed})
        }
        Task::Translate(..) => json!({"temperature":0.15,"num_ctx":4096,"num_predict":1600}),
    };
    let message = match task {
        Task::Song { .. } => format!(
            "{prompt} Return JSON in this order. Start with about (one sentence describing the subject), then verse1, chorus, verse2, bridge (four lines each), then title (plain text without Markdown or translation)."
        ),
        Task::Music { .. } | Task::Translate(..) => prompt.to_owned(),
    };
    let mut body = json!({
        "model":name, "stream":true, "keep_alive":0,
        "options":options,
        "format":schema(task), "messages":[{"role":"user","content":message}]
    });
    if thinking {
        body["think"] = json!(false);
    }
    let mut response = client(150)
        .post(format!("{API}/chat"))
        .send_json(body)
        .map_err(|e| format!("Ollama • {name} • {e}"))?;
    let mut content = String::new();
    for line in BufReader::new(response.body_mut().as_reader()).lines() {
        if cancelled() {
            return Err("@cancelled".into());
        }
        let line = line.map_err(|_| "@ollamaDisconnected")?;
        let row: Value = serde_json::from_str(&line).map_err(|_| "@ollamaInvalid")?;
        if let Some(err) = row["error"].as_str() {
            return Err(format!("Ollama • {name} • {err}"));
        }
        if let Some(part) = row["message"]["content"].as_str() {
            content.push_str(part);
        }
        if row["done"] == true {
            return Ok(content);
        }
    }
    Err("@ollamaIncomplete".into())
}

#[tauri::command]
pub async fn translate_lyrics(
    text: String,
    language: Language,
    state: tauri::State<'_, Shared>,
) -> Result<String> {
    let radio = state.inner().clone();
    let selected = radio.lock().unwrap().profile.vocals.model.clone();
    tauri::async_runtime::spawn_blocking(move || {
        translate(&text, language, |task, prompt| {
            complete(task, prompt, &selected, || radio.lock().unwrap().closing)
        })
    })
    .await
    .map_err(|_| "@translationError")?
}

// Translate repeated lines only once so all choruses keep the same wording.
fn translate(
    text: &str,
    language: Language,
    run: impl FnOnce(Task, &str) -> Result<String>,
) -> Result<String> {
    if text.len() > 16_384 {
        return Err("@translationLength".into());
    }
    enum Part<'a> {
        Line(usize),
        Label(&'a str),
    }
    let mut source = Vec::new();
    let mut parts = Vec::new();
    for line in text.lines().map(str::trim) {
        let label = match line {
            "" => "",
            "[Verse]" if language == Language::Ru => "[Куплет]",
            "[Chorus]" if language == Language::Ru => "[Припев]",
            "[Bridge]" if language == Language::Ru => "[Бридж]",
            _ if line.starts_with('[') && line.ends_with(']') => line,
            _ => {
                let index = source.iter().position(|s| s == &line).unwrap_or_else(|| {
                    source.push(line);
                    source.len() - 1
                });
                parts.push(Part::Line(index));
                continue;
            }
        };
        parts.push(Part::Label(label));
    }
    if source.is_empty() || source.len() > 32 {
        return Err("@parseLyrics".into());
    }
    let count = source.len();
    let (target, pronouns) = match language {
        Language::Ru => ("Russian", " Use informal singular ты for you."),
        Language::En => ("English", ""),
    };
    let prompt = format!(
        "Translate these {count} lines into natural {target}. Translate the meaning of each line faithfully, preserving every detail, tense, and the order of lines.{pronouns} No rhyming, commentary or new lyrics. Return JSON with a lines array of exactly {count} {target} translations. Source lines:\n{}",
        json!(source)
    );
    let output = run(Task::Translate(count, language), &prompt)?;
    #[derive(Deserialize)]
    struct Translation {
        lines: Vec<String>,
    }
    let invalid = "@translationIncomplete";
    let Translation { lines } = serde_json::from_str(&output).map_err(|_| invalid)?;
    if lines.len() != count
        || lines.iter().any(|s| {
            s.contains(['\r', '\n', '[', ']', '�'])
                || !s.chars().any(|c| match language {
                    Language::En => c.is_ascii_alphabetic(),
                    Language::Ru => matches!(c, 'а'..='я'|'А'..='Я'|'ё'|'Ё'),
                })
        })
    {
        return Err(invalid.into());
    }
    Ok(parts
        .into_iter()
        .map(|part| match part {
            Part::Line(index) => lines[index].trim(),
            Part::Label(label) => label,
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::{Profile, VocalMode};

    #[test]
    fn lyrics_do_not_depend_on_a_catalog_title_or_audio_prompt() {
        let mut t = Profile::default().generate(&mut rand::rng());
        for language in [Some("Russian"), Some("Japanese"), None] {
            let instruction = prompt(&t, language);
            assert!(instruction.contains(&t.lyric_setting(language)));
            assert!(!instruction.contains("Ночной город"));
            t.title.push_str(" changed");
            t.instrument.clear();
            t.rhythm.clear();
            t.bpm += 10;
            assert_eq!(prompt(&t, language), instruction);
        }
    }

    #[test]
    fn doomer_sets_the_tone_without_naming_the_station_or_genre() {
        let mut profile = Profile::default();
        profile.tune.wave = "doomer".into();
        profile.tune.mood = "blue".into();
        let track = profile.generate(&mut rand::rng());
        for lang in [Some("Russian"), Some("English"), None] {
            let instruction = prompt(&track, lang).to_lowercase();
            if lang == Some("Russian") {
                assert!(instruction.contains("печаль") && instruction.contains("сдержанность"));
            } else {
                assert!(instruction.contains("sadness") && instruction.contains("restraint"));
            }
            for label in ["грустное", "doomer", "думер", "постпанк", "coldwave"]
            {
                assert!(!instruction.contains(label));
            }
        }
        assert!(track.music_prompt("").contains("Russian doomer music"));
    }

    #[test]
    fn music_description_keeps_the_requested_tempo_and_vocals() {
        let mut track = Profile::default().generate(&mut rand::rng());
        track.bpm = 114;
        let body = "An airy arpeggio answers a clipped snare while a muted synth bass grows into a broken groove";
        let response = |tail: &str| json!({"caption":format!("{body}{tail}")}).to_string();
        for tail in ["", " at 136 BPM.", " at 114bpm."] {
            let result = music_caption(&track, &response(tail)).unwrap();
            assert!(result.starts_with(body));
            assert!(result.contains("synthwave"));
            assert!(result.contains("Instrumental, no vocals"));
            assert!(result.contains("114 BPM") && !result.contains("136"));
            assert_eq!(result.matches("BPM").count(), 1);
        }
        for bad in [
            "{}",
            "not JSON",
            &response(" with a choir"),
            &response("\n[Chorus]"),
        ] {
            assert!(music_caption(&track, bad).is_none());
        }
        track.vocal = Some(crate::music::Vocal {
            language: Some("Japanese".into()),
        });
        assert!(music_caption(&track, &response(" with no vocals")).is_none());
        let result = music_caption(&track, &response(" with bright vocal harmonies")).unwrap();
        assert!(result.contains("Vocals sung in Japanese"));
        assert!(!result.contains("Instrumental"));
    }

    #[test]
    #[ignore = "uses a local language model, without sending audio jobs to ACE"]
    fn live_music() {
        use rand::{rngs::StdRng, SeedableRng};
        let mut profile = Profile::default();
        let mut rng = StdRng::seed_from_u64(572);
        let selected = std::env::var("TEST_MODEL").unwrap_or_default();
        for (wave, mode) in [
            ("doomer", VocalMode::Always),
            ("china", VocalMode::Never),
            ("citypop", VocalMode::Always),
            ("doomer", VocalMode::Always),
        ] {
            profile.tune.wave = wave.into();
            profile.vocals.mode = mode;
            profile.likes = vec![profile.generate(&mut rng)];
            let mut track = profile.generate(&mut rng);
            let (context, _) = profile.music_context(&track, std::iter::empty());
            let caption = write_music(&track, &context, &selected, || false).unwrap();
            eprintln!("{wave} · {caption}");
            assert!(caption.contains(&format!("{} BPM", track.bpm)));
            assert_ne!(caption, track.fallback_caption());
            assert!(profile.owned.iter().all(|old| old.caption != caption));
            track.id = track.seed.to_string();
            profile.owned.push(crate::music::Owned {
                id: track.id.clone(),
                workspace: "test".into(),
                title: track.title.clone(),
                seed: track.seed,
                caption,
            });
            profile.played(track);
        }
    }

    fn sample_song() -> String {
        let mut content = String::from("[Theme]\nA private story idea");
        for (i, tag) in ["Verse 1", "Chorus", "Verse 2", "Bridge"]
            .iter()
            .enumerate()
        {
            content.push_str(&format!("\n\n[{tag}]"));
            for j in 0..4 {
                content.push_str(&format!("\nLine {i} {j}"));
            }
        }
        content.push_str("\n\n[Title]\nNew title");
        content
    }

    #[test]
    fn only_singable_sections_reach_ace() {
        let content = sample_song();
        let content = content.as_str();
        let song = format_lyrics(content, Some("English")).unwrap();
        assert_eq!(song.title, "New title");
        assert!(!song.lyrics.contains(&song.title));
        assert!(!song.lyrics.contains("private story"));
        assert!(!song.lyrics.contains("[Theme]"));
        assert!(format_lyrics(content.split_once("\n\n").unwrap().1, None).is_err());
        assert_eq!(song.lyrics.matches("[Chorus]").count(), 3);
        let long = "The long way home through the quiet streets of a city that never sleeps";
        let decorated = content.replace("New title", &format!("**{long}**"));
        assert_eq!(format_lyrics(&decorated, None).unwrap().title, long);
        for invalid in ["", "****", "[Instrumental]", "A\nB"] {
            assert!(format_lyrics(&content.replace("New title", invalid), None).is_err());
        }
    }

    #[test]
    fn rewrites_leaked_mood_labels_before_sending_a_song_to_ace() {
        let mut profile = Profile::default();
        profile.tune.wave = "cabaret".into();
        profile.tune.mood = "dream".into();
        profile.vocals.mode = VocalMode::Always;
        let track = profile.generate(&mut rand::rng());
        let clean = sample_song();
        for bad in [
            clean.replace("New title", "**Mechtaevoye**"),
            clean.replace("New title", "Mechtaevoe"),
            clean.replace("Line 1 1", "Sing, MECHTELEVO!"),
            clean.replace("Line 3 2", "Мечтательное..."),
            clean.replace("Line 0 2", "A drifting wistful sense of possibility!"),
        ] {
            let mut seeds = Vec::new();
            let result = compose_song(&track, |task, instruction| {
                let Task::Song { seed, .. } = task else {
                    panic!()
                };
                seeds.push(seed);
                assert!(instruction.contains("wistful") && instruction.contains("flirtation"));
                assert!(instruction.is_ascii());
                Ok(if seeds.len() == 1 {
                    bad.clone()
                } else {
                    clean.clone()
                })
            })
            .unwrap();
            assert_eq!(seeds, [track.seed, track.seed.wrapping_add(1)]);
            assert_eq!(result.title, "New title");
            assert_eq!(result.lyrics, format_lyrics(&clean, None).unwrap().lyrics);
        }
    }

    #[test]
    fn repeated_leaks_stop_after_one_retry_and_ordinary_words_survive() {
        let mut profile = Profile::default();
        profile.vocals.mode = VocalMode::Always;
        let mut track = profile.generate(&mut rand::rng());
        track.vocal.as_mut().unwrap().language = None;
        let mut calls = 0;
        assert!(compose_song(&track, |_, _| {
            calls += 1;
            Ok(sample_song().replace("New title", "Mechtatelnoe"))
        })
        .is_err());
        assert_eq!(calls, 2);
        let song = compose_song(&track, |_, _| {
            Ok(sample_song()
                .replace("New title", "Мечта")
                .replace("Line 0 0", "Я буду мечтать"))
        })
        .unwrap();
        assert_eq!(song.title, "Мечта");
        assert!(song.lyrics.contains("Я буду мечтать"));
    }

    #[test]
    fn english_translation_uses_english_sections_and_rejects_wrong_script() {
        let text = "[Verse]\nПадает снег\n\n[Chorus]\nМы поём";
        let result = translate(text, Language::En, |task, prompt| {
            assert!(matches!(task, Task::Translate(2, Language::En)));
            assert!(prompt.contains("natural English"));
            assert!(!prompt.contains("Russian"));
            Ok(json!({"lines":["Snow falls", "We sing"]}).to_string())
        })
        .unwrap();
        assert_eq!(result, "[Verse]\nSnow falls\n\n[Chorus]\nWe sing");
        assert!(translate(text, Language::En, |_, _| Ok(
            json!({"lines":["Snow falls", "Мы поём"]}).to_string()
        ))
        .is_err());
    }

    #[test]
    fn translation_preserves_sections_and_reuses_refrains() {
        let text = "[Verse]\nSnow falls\n\n[Chorus]\nWe sing\n\n[Chorus]\nWe sing";
        let result = translate(text, Language::Ru, |task, prompt| {
            assert!(matches!(task, Task::Translate(2, Language::Ru)));
            assert_eq!(prompt.matches("We sing").count(), 1);
            Ok(json!({"lines":["Падает снег", "Мы поём"]}).to_string())
        })
        .unwrap();
        assert_eq!(
            result,
            "[Куплет]\nПадает снег\n\n[Припев]\nМы поём\n\n[Припев]\nМы поём"
        );
        for bad in [json!([]), json!(["Нет"]), json!(["Snow", "Мы поём"])] {
            assert!(translate(text, Language::Ru, |_, _| Ok(
                json!({"lines":bad}).to_string()
            ))
            .is_err());
        }
    }

    #[test]
    #[ignore = "uses a local language model"]
    fn live_translation() {
        let selected = std::env::var("TEST_MODEL").unwrap_or_default();
        let original = "[Verse]\nThe morning train has gone\nI wait alone at the station\nYour red scarf is on the bench\nSnow is falling on the tracks\n\n[Chorus]\nI can still hear your voice\nCome back before the spring\nLight a candle in the window\nI will find my way home";
        let result = translate(original, Language::Ru, |task, prompt| {
            complete(task, prompt, &selected, || false)
        })
        .unwrap();
        eprintln!("{result}");
        assert!(result.contains("[Припев]"));

        let original = "[Verse]\nПоезд ушёл\nСнег ложится на рельсы\n\n[Chorus]\nЯ слышу твой голос\nВернись до весны";
        let english = translate(original, Language::En, |task, prompt| {
            complete(task, prompt, &selected, || false)
        })
        .unwrap();
        eprintln!("{english}");
        assert!(english.contains("[Chorus]"));
    }

    #[test]
    fn excludes_remote_and_non_generative_models() {
        let mut info = json!({"capabilities":["completion","thinking"]});
        assert_eq!(capabilities(&info, "qwen4:latest"), (true, true));
        assert!(!capabilities(&info, "anything:cloud").0);
        assert!(!capabilities(&info, "large:70b-cloud").0);
        info["remote_host"] = json!("https://example.org");
        assert!(!capabilities(&info, "alias").0);
        assert!(!capabilities(&json!({"capabilities":["embedding"]}), "embed").0);
    }
    #[test]
    fn formats_sections_and_rejects_incomplete_songs() {
        let part = [
            "Первая строка",
            "Вторая строка",
            "Третья строка",
            "Последняя строка",
        ];
        let mut song = json!({"about":"Замысел песни","title":"Заголовок", "verse1":part,"chorus":part,"verse2":part,"bridge":part});
        assert!(format_lyrics(&song.to_string(), Some("Russian")).is_err());
        for key in ["verse1", "verse2", "chorus", "bridge"] {
            song[key] = json!(part.map(|line| format!("{key} {line}")));
        }
        let text = format_lyrics(&song.to_string(), Some("Russian"))
            .unwrap()
            .lyrics;
        assert_eq!(text.matches("[Chorus]").count(), 3);
        assert_eq!(text.matches("[Verse]").count(), 2);
        assert_eq!(text.matches("[Bridge]").count(), 1);
        assert!(!text.contains("Замысел"));
        let idea = song["about"].take();
        assert!(format_lyrics(&song.to_string(), Some("Russian")).is_err());
        song["about"] = idea;
        song["chorus"][0] = json!("[Instrumental]");
        assert!(format_lyrics(&song.to_string(), Some("Russian")).is_err());
        assert!(format_lyrics("{}", Some("Russian")).is_err());
    }
    #[test]
    #[ignore = "uses the smallest local language model"]
    fn live_lyrics() {
        use rand::{rngs::StdRng, SeedableRng};
        let mut p = Profile::default();
        p.vocals.mode = VocalMode::Always;
        if let Ok(wave) = std::env::var("TEST_WAVE") {
            p.tune.wave = wave;
        }
        if let Ok(mood) = std::env::var("TEST_MOOD") {
            p.tune.mood = mood;
        }
        let seed = std::env::var("TEST_SEED")
            .map(|s| s.parse::<u64>().expect("invalid TEST_SEED"))
            .unwrap_or_else(|_| rand::random());
        let mut t = p.generate(&mut StdRng::seed_from_u64(seed));
        eprintln!(
            "Test seed: {seed} · {} · track seed: {}",
            t.tune.wave, t.seed
        );
        if let Ok(language) = std::env::var("TEST_LANGUAGE") {
            t.vocal.as_mut().unwrap().language = Some(language);
        }
        eprintln!("Requested: {:?}", t.vocal);
        let selected = std::env::var("TEST_MODEL").unwrap_or_default();
        eprintln!("Model: {}", discover(&selected).unwrap()[0].name);
        let WrittenSong {
            title,
            lyrics: text,
        } = write_song(&t, &selected, || false).unwrap();
        assert!(text.contains("[Chorus]"));
        eprintln!("{} | {} chars\n{}", title, text.chars().count(), text);
    }
}
