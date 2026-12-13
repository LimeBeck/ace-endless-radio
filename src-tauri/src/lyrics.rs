//! Local language models share the same song structure and validation.
use crate::llama;
use crate::music::Track;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader},
    time::Duration,
};

const API: &str = "http://127.0.0.1:11434/api";
const UNAVAILABLE: &str = "Добавьте GGUF для llama.cpp или запустите Ollama.";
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

fn schema() -> Value {
    let section = json!({"type":"array","items":{"type":"string"},"minItems":4,"maxItems":4});
    json!({
        "type":"object","required":["verse1","chorus","verse2","bridge"],
        "properties":{"verse1":section,"chorus":section,"verse2":section,"bridge":section},
        "additionalProperties":false
    })
}

fn prompt(track: &Track, language: Option<&str>) -> String {
    if language == Some("Russian") {
        format!("Сочини красивую песню на русском языке под названием {}. В первом куплете опиши сцену через детали, во втором расскажи, что изменилось. В припеве обыграй название песни. Рифмуй соседние строки. Пиши просто и кратко, по 4–6 слов в строке, без повторов. Только стихи. Верни JSON, по четыре разные строки в каждом массиве verse1, chorus, verse2 и bridge.", track.theme())
    } else {
        let instruction = match language {
            None => "Choose any language that suits the theme and music. Use that language throughout the song.".to_owned(),
            Some(lang) => format!("Write every line in {lang}. Translate the theme into {lang}. Use only {lang}."),
        };
        format!("Write original song lyrics. {instruction} Theme: {}. Music: {}. Tell a small story with vivid images and a catchy chorus. Return JSON with verse1, chorus, verse2, bridge. Each is an array of four different, short, singable lines of about five words each. No labels, comments or translations.", track.title, track.caption())
    }
}

#[derive(Deserialize)]
struct Song {
    verse1: [String; 4],
    chorus: [String; 4],
    verse2: [String; 4],
    bridge: [String; 4],
}

fn format_lyrics(content: &str, language: Option<&str>) -> Result<String> {
    const INVALID: &str = "Модель вернула неполный текст. Попробуйте другую модель.";
    let song: Song = serde_json::from_str(content).map_err(|_| INVALID)?;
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
        return Err("Модель написала текст на другом языке. Попробуйте другую модель.".into());
    }
    let unique: std::collections::HashSet<_> = lines.collect();
    if unique.len() < 11 {
        return Err("Слишком много повторов в тексте песни.".into());
    }
    Ok(text.trim_end().into())
}

// Reading one token at a time lets a station change cancel a long response.
// No audio state is locked during local model inference.
pub fn write_song(track: &Track, selected: &str, cancelled: impl Fn() -> bool) -> Result<String> {
    let model = discover(selected)?
        .into_iter()
        .next()
        .ok_or("Локальная языковая модель не найдена. Проверьте выбор в настройках.")?;
    if cancelled() {
        return Err("Запрос отменён".into());
    }
    let language = track
        .vocal
        .as_ref()
        .ok_or("Запрошен инструментальный трек")?
        .language
        .as_deref();
    let prompt = prompt(track, language);
    let content = match model.engine {
        Engine::Llama(path) => llama::generate(&path, &prompt, language, track.seed, cancelled)?,
        Engine::Ollama { tag, thinking } => {
            ollama_chat(&tag, thinking, &prompt, track.seed, cancelled)?
        }
    };
    format_lyrics(&content, language)
}

fn ollama_chat(
    name: &str,
    thinking: bool,
    prompt: &str,
    seed: u32,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    let mut body = json!({
        "model":name, "stream":true, "keep_alive":0,
        "options":{"temperature":0.8,"repeat_penalty":1.15,"num_ctx":2048,"num_predict":800,"seed":seed},
        "format":schema(), "messages":[{"role":"user","content":prompt}]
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
            return Err("Запрос отменён".into());
        }
        let line = line.map_err(|_| "Прервано соединение с Ollama")?;
        let row: Value = serde_json::from_str(&line).map_err(|_| "Некорректный ответ Ollama")?;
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
    Err("Ollama не завершила генерацию текста".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::{Profile, VocalMode};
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
        let mut song = json!({"verse1":part,"chorus":part,"verse2":part,"bridge":part});
        assert!(format_lyrics(&song.to_string(), Some("Russian")).is_err());
        for key in ["verse1", "verse2", "chorus", "bridge"] {
            song[key] = json!(part.map(|line| format!("{key} {line}")));
        }
        let text = format_lyrics(&song.to_string(), Some("Russian")).unwrap();
        assert_eq!(text.matches("[Chorus]").count(), 3);
        assert_eq!(text.matches("[Verse]").count(), 2);
        assert_eq!(text.matches("[Bridge]").count(), 1);
        song["chorus"][0] = json!("[Instrumental]");
        assert!(format_lyrics(&song.to_string(), Some("Russian")).is_err());
        assert!(format_lyrics("{}", Some("Russian")).is_err());
    }
    #[test]
    #[ignore = "uses the smallest local language model"]
    fn live_lyrics() {
        let mut p = Profile::default();
        p.vocals.mode = VocalMode::Always;
        let mut t = p.generate(&mut rand::rng());
        if let Ok(language) = std::env::var("TEST_LANGUAGE") {
            t.vocal.as_mut().unwrap().language = Some(language);
        }
        eprintln!("Requested: {:?}", t.vocal);
        let selected = std::env::var("TEST_MODEL").unwrap_or_default();
        eprintln!("Model: {}", discover(&selected).unwrap()[0].name);
        let text = write_song(&t, &selected, || false).unwrap();
        assert!(text.contains("[Chorus]"));
        eprintln!("{} | {} chars\n{}", t.title, text.chars().count(), text);
    }
}
