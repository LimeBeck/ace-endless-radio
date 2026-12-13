// ACE Music V1 Flash local API. Never fall back to a cloud endpoint.
use crate::music::{Owned, Track, VocalMode};
use crate::player::{Clip, Shared, RATE};
use serde_json::{json, Value};
use std::{
    fs,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
const WORKSPACE: &str = "ACE Radio";
const POLL: Duration = Duration::from_millis(500);
const DEADLINE: Duration = Duration::from_secs(900);

struct Ace {
    http: ureq::Agent,
    base: String,
}

pub fn session_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|v| v.is_ascii_hexdigit())
}

#[tauri::command]
pub async fn song_lyrics(id: String, state: tauri::State<'_, Shared>) -> Result<String> {
    if !session_id(&id)
        || !state
            .lock()
            .unwrap()
            .profile
            .find(&id)
            .is_some_and(|t| t.vocal.is_some())
    {
        return Err("Нет текста для этой записи".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let song = Ace::new().get(&format!("/sessions/{id}"))?;
        song["options"]["lyrics"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "В ACE нет текста этой песни".into())
    })
    .await
    .map_err(|_| "Не удалось открыть текст")?
}

// Playback can use the available preview of a stopped song. An export must
// wait for the complete listening master of the originally selected session.
fn export_ready(song: &Value, id: &str) -> Result<bool> {
    if song["id"] != id {
        return Err("ACE вернул другую запись. Файл не сохранён.".into());
    }
    match song["status"].as_str() {
        Some("complete") => Ok(true),
        Some("running" | "queued" | "created") => Ok(false),
        _ => Err("ACE не завершил трек. Файл не сохранён.".into()),
    }
}

pub fn export_audio(id: &str, format: &str, report: impl Fn(&str)) -> Result<ureq::Body> {
    let mut ace = Ace::new();
    let start = Instant::now();
    if ace.info().is_err() {
        report("Запускаем ACE Music для сохранения трека…");
        launch()?;
        loop {
            thread::sleep(Duration::from_secs(1));
            ace = Ace::new();
            if ace.info().is_ok() {
                break;
            }
            if start.elapsed() > Duration::from_secs(60) {
                return Err("Нет связи с ACE Music. Проверьте сервис и повторите попытку.".into());
            }
        }
    }
    let session = format!("/sessions/{id}");
    let mut waiting = false;
    loop {
        let song = ace.get(&session).map_err(|e| {
            if e.contains("HTTP 404") {
                "Запись не найдена в библиотеке ACE Music".to_owned()
            } else {
                e
            }
        })?;
        if export_ready(&song, id)? {
            break;
        }
        if start.elapsed() >= DEADLINE {
            return Err("ACE слишком долго готовит трек. Попробуйте сохранить его позже.".into());
        }
        if !waiting {
            report("ACE дописывает трек. Сохраним его целиком, когда он будет готов.");
            waiting = true;
        }
        thread::sleep(Duration::from_secs(1));
    }
    report("Сохраняем трек…");
    let request = ace
        .http
        .get(format!("{}{session}/{format}", ace.base))
        .config()
        .timeout_global(Some(DEADLINE))
        .build();
    let body = Ace::check_response("Экспорт трека", request.call())?;
    if !body
        .mime_type()
        .is_some_and(|mime| mime.starts_with("audio/"))
    {
        return Err("ACE не прислал аудиофайл".into());
    }
    Ok(body)
}

fn port() -> u16 {
    dirs::config_dir()
        .and_then(|p| fs::read(p.join("acemusic/service.json")).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["port"].as_u64()?.try_into().ok())
        .unwrap_or(23765)
}

fn launch() -> Result<()> {
    let bin = dirs::data_local_dir()
        .map(|p| p.join("acemusic/desktop/bin/acemusic"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "acemusic".into());
    let mut child = Command::new(bin)
        .args(["service", "start", "--quiet"])
        .env_remove("ACEMUSIC_HOST")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Откройте ACE Music и повторите попытку. {e}"))?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

impl Ace {
    fn new() -> Self {
        let http = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .into();
        Self {
            http,
            base: format!("http://127.0.0.1:{}/api", port()),
        }
    }

    fn check_response(
        path: &str,
        result: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<ureq::Body> {
        let res = result.map_err(|e| format!("ACE Music • {path} • {e}"))?;
        let status = res.status();
        let mut body = res.into_body();
        if !status.is_success() {
            let problem = body
                .with_config()
                .limit(65536)
                .read_json::<Value>()
                .unwrap_or_default();
            let detail = problem["error"]
                .as_str()
                .unwrap_or("Ошибка сервиса ACE Music");
            return Err(format!(
                "ACE Music • {path} • HTTP {} • {detail}",
                status.as_u16()
            ));
        }
        Ok(body)
    }

    fn get(&self, path: &str) -> Result<Value> {
        let res = self.http.get(format!("{}{path}", self.base)).call();
        Self::check_response(path, res)?
            .read_json()
            .map_err(|e| format!("ACE Music • {path} • {e}"))
    }

    fn post(&self, path: &str, body: Value) -> Result<Value> {
        let res = self
            .http
            .post(format!("{}{path}", self.base))
            .send_json(&body);
        Self::check_response(path, res)?
            .read_json()
            .map_err(|e| format!("ACE Music • {path} • {e}"))
    }

    fn info(&self) -> Result<Value> {
        if self.get("/identity")?["service"] != "acemusic" {
            return Err("На порту ACE отвечает другое приложение".into());
        }
        self.get("/info")
    }

    fn workspace(&self) -> Result<String> {
        fn lookup(lib: &Value) -> Option<String> {
            lib["workspaces"]
                .as_array()?
                .iter()
                .find(|w| w["name"] == WORKSPACE)?["id"]
                .as_str()
                .map(String::from)
        }
        if let Some(id) = lookup(&self.get("/library")?) {
            return Ok(id);
        }
        let lib = self.post(
            "/library",
            json!({"action":"create_workspace","name":WORKSPACE}),
        )?;
        lookup(&lib).ok_or("Не удалось создать раздел ACE Radio".into())
    }

    fn request(track: &Track, workspace: &str, caption: &str, lyrics: &str) -> Value {
        // Omit duration entirely so ACE plans the length of each song.
        json!({
            "caption": caption, "lyrics": lyrics,
            "seed": track.seed, "bpm":track.bpm, "streaming":true,
            "workspace":workspace
        })
    }

    fn create(&self, track: &mut Track, caption: String, lyrics: &str) -> Result<Owned> {
        let workspace = self.workspace()?;
        let song = self.post(
            "/sessions",
            Self::request(track, &workspace, &caption, lyrics),
        )?;
        let id = song["id"]
            .as_str()
            .filter(|id| session_id(id))
            .ok_or("ACE не вернул ID трека")?;
        track.id = id.into();
        let title = if self
            .post(
                &format!("/sessions/{id}/song"),
                json!({"title":track.title}),
            )
            .is_ok()
        {
            track.title.clone()
        } else {
            song["song"]["title"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        };
        Ok(Owned {
            id: id.into(),
            workspace,
            title,
            seed: track.seed,
            caption,
        })
    }

    fn pcm(&self, id: &str, start: usize, end: usize, replay: bool) -> Result<Vec<f32>> {
        let mix = if replay { "track" } else { "preview" };
        let url = format!(
            "{}/sessions/{id}/pcm?start={start}&end={end}&mix={mix}",
            self.base
        );
        let size = (end - start) * 8;
        let bytes = Self::check_response("pcm", self.http.get(url).call())?
            .with_config()
            .limit(size as u64 + 1)
            .read_to_vec()
            .map_err(|e| format!("Ошибка загрузки звука • {e}"))?;
        if bytes.len() != size {
            return Err("Неполный блок звука ACE".into());
        }
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect())
    }

    fn stream(&self, state: &Shared, id: &str, epoch: u64, replay: bool) -> Result<()> {
        let path = format!("/sessions/{id}");
        let mut started = Instant::now();
        let (mut seq, mut fetched, mut available) = (0, 0, 0);
        'pages: loop {
            let (stale, closing, keep_generating) = {
                let r = state.lock().unwrap();
                (
                    r.epoch != epoch,
                    r.closing,
                    r.saving.contains(id) || r.profile.likes.iter().any(|t| t.id == id),
                )
            };
            if closing || stale {
                if !replay && !keep_generating {
                    let _ = self.post(&format!("{path}/stop"), json!({}));
                }
                return Ok(());
            }
            // ACE 0.1.2 creates events.jsonl only when a queued job starts.
            // Poll the same session instead of treating a missing file as a failed job.
            if seq == 0 {
                let session = self.get(&path)?;
                match session["status"].as_str() {
                    Some("queued" | "created") => {
                        state.lock().unwrap().phase = "queued";
                        thread::sleep(POLL);
                        started = Instant::now();
                        continue;
                    }
                    Some("failed") => return Err("ACE не удалось создать трек".into()),
                    _ => {}
                }
            }
            if started.elapsed() > DEADLINE {
                return Err("ACE слишком долго готовит трек".into());
            }
            let page = match self.get(&format!("{path}/events?since={seq}")) {
                // The status can switch to running just before the file appears.
                Err(e)
                    if seq == 0
                        && started.elapsed() < Duration::from_secs(30)
                        && e.contains("HTTP 400")
                        && e.contains("No such file or directory") =>
                {
                    thread::sleep(POLL);
                    continue;
                }
                result => result?,
            };
            let events = page["events"].as_array().ok_or("Некорректный ответ ACE")?;
            for e in events {
                seq = e["seq"].as_u64().unwrap_or(seq);
                if e["event"] == "error" {
                    return Err(e["message"].as_str().unwrap_or("Ошибка ACE").to_string());
                }
                if e["event"] == "metadata" {
                    if let Some(seconds) = e["metadata"]["duration"].as_f64() {
                        if let Some(clip) = state.lock().unwrap().clip_mut(id) {
                            clip.set_plan(seconds as f32);
                        }
                    }
                }
                if e["event"] == "audio" {
                    available = e["end"].as_u64().ok_or("В ответе ACE нет длины звука")? as usize;
                    if available > 600 * RATE {
                        return Err("Слишком длинная запись ACE".into());
                    }
                }
            }
            let status = page["status"].as_str().unwrap_or_default();
            let done = matches!(status, "complete" | "stopped" | "paused");
            if status == "failed" {
                return Err("ACE не удалось создать трек".into());
            }
            {
                let mut r = state.lock().unwrap();
                r.phase = if replay {
                    "replay"
                } else if status == "queued" {
                    "queued"
                } else {
                    "generating"
                };
            }
            while fetched < available {
                let end = available.min(fetched + 12 * RATE);
                let samples = self.pcm(id, fetched, end, replay)?;
                let mut r = state.lock().unwrap();
                if r.closing || r.epoch != epoch {
                    continue 'pages;
                }
                let Some(clip) = r.clip_mut(id) else {
                    return Ok(());
                };
                clip.pcm.extend_from_slice(&samples);
                fetched = end;
            }
            // The API can report "complete" on an intermediate page of a replay.
            if events.len() >= 256 {
                continue;
            }
            if done {
                if fetched == 0 {
                    return Err("ACE не прислал звук".into());
                }
                return Ok(());
            }
            thread::sleep(POLL);
        }
    }

    // Check both local ownership and live ACE metadata before retiring an old
    // temporary session. Leave externally curated songs alone.
    fn retire(&self, item: &Owned) -> Result<bool> {
        if !session_id(&item.id) {
            return Ok(true);
        }
        let song = match self.get(&format!("/sessions/{}", item.id)) {
            Ok(song) => song,
            Err(e) if e.contains("404") => return Ok(true),
            Err(e) => return Err(e),
        };
        if !matches!(
            song["status"].as_str(),
            Some("stopped" | "complete" | "failed")
        ) {
            return Ok(false);
        }
        let lib = self.get("/library")?;
        if disposable(item, &song, &lib) {
            self.post("/library", json!({"action":"delete_song","id":item.id}))?;
        }
        Ok(true)
    }
}

fn disposable(item: &Owned, song: &Value, lib: &Value) -> bool {
    let entry = &song["song"];
    entry["workspace"] == item.workspace
        && entry["title"] == item.title
        && entry["rating"] == 0
        && song["id"] == item.id
        && song["options"]["seed"] == item.seed
        && song["options"]["caption"] == item.caption
        && lib["workspaces"].as_array().is_some_and(|ws| {
            ws.iter()
                .any(|w| w["name"] == WORKSPACE && w["id"] == item.workspace)
        })
        && lib["playlists"].as_array().is_some_and(|lists| {
            lists.iter().all(|p| {
                p["songs"]
                    .as_array()
                    .is_some_and(|songs| songs.iter().all(|id| id != &item.id))
            })
        })
}

fn produce(ace: &Ace, state: &Shared, mut track: Track, replay: bool, epoch: u64) -> Result<()> {
    if !replay {
        let settings = {
            let mut r = state.lock().unwrap();
            if r.epoch != epoch || r.closing || !r.playing {
                return Ok(());
            }
            r.phase = if track.vocal.is_some() {
                "lyrics"
            } else {
                "arranging"
            };
            r.profile.vocals.clone()
        };
        let cancelled = || {
            let r = state.lock().unwrap();
            r.epoch != epoch || r.closing || !r.playing
        };
        let mut lyrics = String::new();
        if track.vocal.is_some() {
            let result = crate::lyrics::write_song(&track, &settings.model, cancelled);
            let mut r = state.lock().unwrap();
            if r.epoch != epoch || r.closing || !r.playing {
                return Ok(());
            }
            match result {
                Ok(song) => {
                    track.title = song.title;
                    lyrics = song.lyrics;
                }
                Err(e) if settings.mode == VocalMode::Sometimes => {
                    track.vocal = None;
                    r.error = format!("{e} Продолжаем без вокала.");
                }
                Err(e) => return Err(e),
            }
            r.phase = "arranging";
        }
        // Keep station and favourite descriptions out of the songwriter's context.
        let (context, personal) = state.lock().unwrap().profile.music_context(&track);
        let result = crate::lyrics::write_music(&track, &context, &settings.model, cancelled);
        let caption = {
            let mut r = state.lock().unwrap();
            if r.epoch != epoch || r.closing || !r.playing {
                return Ok(());
            }
            r.phase = "request";
            match result {
                Ok(caption) => {
                    track.personal |= personal;
                    caption
                }
                Err(e) => {
                    eprintln!("Музыкальный запрос из каталога. {e}");
                    track.fallback_caption()
                }
            }
        };
        let owned = ace.create(&mut track, caption, &lyrics)?;
        let mut r = state.lock().unwrap();
        r.profile.owned.push(owned);
        r.dirty = true;
    }
    if !session_id(&track.id) {
        return Err("Некорректный ID трека".into());
    }
    let id = track.id.clone();
    {
        let mut r = state.lock().unwrap();
        if r.epoch == epoch {
            r.next = Some(Clip::new(track));
        }
    }
    let result = ace.stream(state, &id, epoch, replay);
    let mut r = state.lock().unwrap();
    if let Some(c) = r.clip_mut(&id) {
        c.done = true;
        if c.pcm.is_empty() {
            r.next = None;
        }
    }
    if r.epoch == epoch {
        r.replay = None;
    }
    result
}

fn clean(ace: &Ace, state: &Shared) {
    let pending = {
        let r = state.lock().unwrap();
        r.profile
            .owned
            .iter()
            .filter(|s| !r.keep(&s.id))
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
    };
    for item in pending {
        if ace.retire(&item).unwrap_or(false) {
            let mut r = state.lock().unwrap();
            r.profile.owned.retain(|s| s.id != item.id);
            r.dirty = true;
        }
    }
}

pub fn run(state: Shared) {
    let mut last_start = None::<Instant>;
    let mut check = Instant::now();
    let mut retry = Instant::now();
    let mut last_epoch = 0;
    loop {
        let (want, epoch) = {
            let r = state.lock().unwrap();
            if r.closing {
                break;
            }
            (r.playing && r.next.is_none(), r.epoch)
        };
        if epoch != last_epoch {
            last_epoch = epoch;
            retry = Instant::now();
        }
        if (!want && Instant::now() < check) || (want && Instant::now() < retry) {
            thread::sleep(Duration::from_millis(150));
            continue;
        }
        let ace = Ace::new();
        check = Instant::now() + Duration::from_secs(6);
        retry = Instant::now() + Duration::from_secs(2);
        let info = ace.info();
        let ready = info.as_ref().is_ok_and(|i| i["readiness"] == "ready");
        state.lock().unwrap().online = ready;
        if !want {
            continue;
        }
        match info {
            Err(_) => {
                let mut err = String::new();
                if last_start.is_none_or(|t| t.elapsed().as_secs() > 120) {
                    last_start = Some(Instant::now());
                    if let Err(e) = launch() {
                        err = e
                    }
                } else if last_start.unwrap().elapsed().as_secs() > 30 {
                    err = "Нет связи с ACE Music. Проверьте сервис, радио повторит попытку.".into();
                }
                let mut r = state.lock().unwrap();
                r.phase = "starting";
                if !err.is_empty() {
                    r.error = err;
                }
                continue;
            }
            Ok(i) if !ready => {
                if i["readiness"] == "cold" {
                    let _ = ace.post("/model/wake", json!({}));
                }
                let mut r = state.lock().unwrap();
                r.phase = "warming";
                if i["readiness"] == "failed" {
                    r.error = "Проверьте загрузку моделей в ACE Music".into();
                }
                continue;
            }
            Ok(i) => {
                last_start = None;
                // A failed read or an app restart must not pile up new jobs
                // behind an already accepted radio session.
                let mut r = state.lock().unwrap();
                if r.replay.is_none() && has_active_job(&i, &r.profile.owned) {
                    r.phase = "queued";
                    continue;
                }
            }
        }
        clean(&ace, &state);
        let (track, replay) = {
            let mut r = state.lock().unwrap();
            if r.epoch != epoch || !r.playing || r.closing {
                continue;
            }
            r.error.clear();
            r.phase = "request";
            match &r.replay {
                Some(t) => (t.clone(), true),
                None => (r.profile.generate(&mut rand::rng()), false),
            }
        };
        let result = produce(&ace, &state, track, replay, epoch);
        let mut r = state.lock().unwrap();
        if epoch != r.epoch {
            continue;
        }
        if let Err(e) = result {
            r.error = if replay {
                format!("Не удалось воспроизвести запись. Продолжаем эфир. {e}")
            } else {
                e
            };
            r.phase = "retry";
            retry = Instant::now() + Duration::from_secs(6);
        } else {
            r.phase = "ready";
            retry = Instant::now();
        }
    }
}

fn has_active_job(info: &Value, owned: &[Owned]) -> bool {
    ["running", "queued"].iter().any(|k| {
        info[*k].as_array().is_some_and(|ids| {
            ids.iter().any(|id| {
                id.as_str()
                    .is_some_and(|id| owned.iter().any(|song| song.id == id))
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_requires_the_complete_original_session() {
        let song = |status| json!({"id": "selected", "status": status});
        for status in ["created", "queued", "running"] {
            assert!(!export_ready(&song(status), "selected").unwrap());
        }
        for status in ["failed", "stopped", "paused", "unknown"] {
            assert!(export_ready(&song(status), "selected").is_err());
        }
        assert!(export_ready(&song("complete"), "selected").unwrap());
        assert!(export_ready(&song("complete"), "another").is_err());
    }

    #[test]
    fn radio_lets_ace_plan_each_tracks_duration() {
        let mut t = crate::music::Profile::default().generate(&mut rand::rng());
        let request = Ace::request(&t, "radio", "A custom instrumental arrangement", "");
        assert_eq!(request["caption"], "A custom instrumental arrangement");
        assert_eq!(request["lyrics"], "");
        assert!(request.get("duration").is_none());
        assert!(request.get("max_duration").is_none());
        assert_eq!(request["streaming"], true);
        t.vocal = Some(crate::music::Vocal {
            language: Some("Russian".into()),
        });
        let text = "[Verse]\nСтрока для проверки";
        let vocal = Ace::request(&t, "radio", "Close-miked Russian vocals", text);
        assert_eq!(vocal["caption"], "Close-miked Russian vocals");
        assert_eq!(vocal["lyrics"], text);
        assert!(vocal.get("duration").is_none());
        assert_eq!(vocal["streaming"], true);
    }

    #[test]
    fn only_an_active_job_from_this_radio_blocks_resubmission() {
        let owned = [Owned {
            id: "mine".into(),
            title: "Club".into(),
            workspace: "radio".into(),
            seed: 7,
            caption: "jazz".into(),
        }];
        assert!(has_active_job(&json!({"queued":["mine"]}), &owned));
        assert!(has_active_job(&json!({"running":["mine"]}), &owned));
        assert!(!has_active_job(
            &json!({"running":["desktop"],"queued":[]}),
            &owned
        ));
    }

    #[test]
    #[ignore = "binds a local HTTP test server"]
    fn queued_then_running_before_first_event() {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let mut ace = Ace::new();
        ace.base = format!("http://{}/api", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let session = "/api/sessions/test";
            let events = "/api/sessions/test/events?since=0";
            let pcm = "/api/sessions/test/pcm?start=0&end=1&mix=preview";
            let responses = [
                (session, 200, r#"{"status":"created"}"#),
                (session, 200, r#"{"status":"queued"}"#),
                (session, 200, r#"{"status":"running"}"#),
                (
                    events,
                    400,
                    r#"{"error":"No such file or directory (os error 2)"}"#,
                ),
                (session, 200, r#"{"status":"running"}"#),
                (
                    events,
                    200,
                    r#"{"status":"complete","events":[{"event":"audio","seq":1,"end":1}]}"#,
                ),
                (pcm, 200, "\0\0\0\0\0\0\0\0"),
            ];
            for (path, code, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = BufReader::new(&stream).lines();
                assert_eq!(
                    request.next().unwrap().unwrap(),
                    format!("GET {path} HTTP/1.1")
                );
                for line in request {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(
                    stream,
                    "HTTP/1.1 {code} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let state = Shared::default();
        let mut track = state.lock().unwrap().profile.generate(&mut rand::rng());
        track.id = "test".into();
        state.lock().unwrap().next = Some(Clip::new(track));
        ace.stream(&state, "test", 0, false).unwrap();
        server.join().unwrap();
        assert_eq!(state.lock().unwrap().next.as_ref().unwrap().pcm.len(), 2);
    }

    #[test]
    fn keep_other_music_and_external_favourites() {
        let own = Owned {
            id: "abc".into(),
            workspace: "radio".into(),
            title: "Club".into(),
            seed: 7,
            caption: "jazz".into(),
        };
        let mut song = json!({"id":"abc","options":{"caption":"jazz","seed":7},"song":{"rating":0,"workspace":"radio","title":"Club"}});
        let mut lib = json!({"workspaces":[{"name":WORKSPACE,"id":"radio"}],"playlists":[]});
        assert!(disposable(&own, &song, &lib));
        song["song"]["title"] = json!("Renamed");
        assert!(!disposable(&own, &song, &lib));
        song["song"]["title"] = json!("Club");
        song["song"]["rating"] = json!(1);
        assert!(!disposable(&own, &song, &lib));
        song["song"]["rating"] = json!(0);
        song["song"]["workspace"] = json!("default");
        assert!(!disposable(&own, &song, &lib));
        song["song"]["workspace"] = json!("radio");
        lib["playlists"] = json!([{"songs":["abc"]}]);
        assert!(!disposable(&own, &song, &lib));
    }

    #[test]
    #[ignore = "uses an installed ACE Music service and GPU"]
    fn live_ace() {
        test_live_song(VocalMode::Never);
    }

    #[test]
    #[ignore = "uses a local language model, ACE Music and GPU"]
    fn live_vocal_ace() {
        test_live_song(VocalMode::Always);
    }

    fn test_live_song(mode: VocalMode) {
        let ace = Ace::new();
        assert_eq!(ace.info().unwrap()["readiness"], "ready");
        let state = Shared::default();
        state.lock().unwrap().playing = true;
        state.lock().unwrap().profile.vocals.mode = mode;
        let t = state.lock().unwrap().profile.generate(&mut rand::rng());
        produce(&ace, &state, t, false, 0).unwrap();
        let item = {
            let mut r = state.lock().unwrap();
            let c = r.next.take().unwrap();
            eprintln!("ACE supplied {:.2}s", c.buffered());
            assert!(c.ready() && c.done && c.pcm.iter().any(|v| v.abs() > 0.001));
            c.track
        };
        let path = format!("/sessions/{}", item.id);
        let session = ace.get(&path).unwrap();
        assert_eq!(session["song"]["title"], item.title);
        produce(&ace, &state, item, true, 0).unwrap();
        state.lock().unwrap().next.take();
        clean(&ace, &state);
        assert!(state.lock().unwrap().profile.owned.is_empty());
        assert!(ace.get(&path).is_err());
        if mode == VocalMode::Always {
            let lyrics = session["options"]["lyrics"].as_str().unwrap();
            assert!(lyrics.contains("[Chorus]") && lyrics.contains("[Verse]"));
        }
    }
}
