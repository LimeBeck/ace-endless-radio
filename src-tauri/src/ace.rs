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
const WORKSPACE: &str = "Endless Radio";
// Existing recordings keep their original workspace IDs across the rename.
const LEGACY_WORKSPACE: &str = "ACE Radio";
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
        return Err("@noLyrics".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let song = Ace::new().get(&format!("/sessions/{id}"))?;
        song["options"]["lyrics"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "@lyricsMissing".into())
    })
    .await
    .map_err(|_| "@lyricsError")?
}

// Playback can use the available preview of a stopped song. An export must
// wait for the complete listening master of the originally selected session.
fn export_ready(song: &Value, id: &str) -> Result<bool> {
    if song["id"] != id {
        return Err("@differentRecording".into());
    }
    match song["status"].as_str() {
        Some("complete") => Ok(true),
        Some("running" | "queued" | "created") => Ok(false),
        _ => Err("@unfinishedTrack".into()),
    }
}

pub fn export_audio(id: &str, format: &str, report: impl Fn(&str)) -> Result<ureq::Body> {
    let mut ace = Ace::new();
    let start = Instant::now();
    if ace.info().is_err() {
        report("@startExport");
        launch()?;
        loop {
            thread::sleep(Duration::from_secs(1));
            ace = Ace::new();
            if ace.info().is_ok() {
                break;
            }
            if start.elapsed() > Duration::from_secs(60) {
                return Err("@exportConnection".into());
            }
        }
    }
    let session = format!("/sessions/{id}");
    let mut waiting = false;
    loop {
        let song = ace.get(&session).map_err(|e| {
            if e.contains("HTTP 404") {
                "@recordingMissing".to_owned()
            } else {
                e
            }
        })?;
        if export_ready(&song, id)? {
            break;
        }
        if start.elapsed() >= DEADLINE {
            return Err("@exportTimeout".into());
        }
        if !waiting {
            report("@waitExport");
            waiting = true;
        }
        thread::sleep(Duration::from_secs(1));
    }
    report("@savingTrack");
    let request = ace
        .http
        .get(format!("{}{session}/{format}", ace.base))
        .config()
        .timeout_global(Some(DEADLINE))
        .build();
    let body = Ace::check_response("@exportTrack", request.call())?;
    if !body
        .mime_type()
        .is_some_and(|mime| mime.starts_with("audio/"))
    {
        return Err("@noFile".into());
    }
    Ok(body)
}

pub fn port() -> u16 {
    dirs::config_dir()
        .and_then(|p| fs::read(p.join("acemusic/service.json")).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["port"].as_u64()?.try_into().ok())
        .unwrap_or(23765)
}

pub fn executable() -> std::path::PathBuf {
    dirs::data_local_dir()
        .map(|p| p.join("acemusic/desktop/bin/acemusic"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "acemusic".into())
}

fn launch() -> Result<()> {
    let mut child = Command::new(executable())
        .args(["service", "start", "--quiet"])
        .env_remove("ACEMUSIC_HOST")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("@openAce {e}"))?;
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
            let detail = problem["error"].as_str().unwrap_or("@serviceError");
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
            return Err("@portConflict".into());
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
        lookup(&lib).ok_or("@workspaceError".into())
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
            .ok_or("@noId")?;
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
            .map_err(|e| format!("@loadAudio • {e}"))?;
        if bytes.len() != size {
            return Err("@incompleteBlock".into());
        }
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect())
    }

    fn stream(&self, state: &Shared, id: &str, epoch: u64, replay: bool) -> Result<()> {
        let result = self.read_stream(state, id, epoch, replay, DEADLINE);
        let keep = {
            let r = state.lock().unwrap();
            r.saving.contains(id) || r.profile.likes.iter().any(|t| t.id == id)
        };
        if result.is_err() && !replay && !keep {
            let _ = self.post(&format!("/sessions/{id}/stop"), json!({}));
        }
        result
    }

    fn read_stream(
        &self,
        state: &Shared,
        id: &str,
        epoch: u64,
        replay: bool,
        limit: Duration,
    ) -> Result<()> {
        let path = format!("/sessions/{id}");
        let submitted = Instant::now();
        let mut running = None;
        let (mut seq, mut fetched, mut available) = (0, 0, 0);
        let check = || {
            let r = state.lock().unwrap();
            if r.epoch != epoch || r.closing {
                Err("@cancelled".to_owned())
            } else if submitted.elapsed() >= limit {
                Err("@generationTimeout".to_owned())
            } else {
                Ok(())
            }
        };
        loop {
            check()?;
            // ACE 0.1.2 creates events.jsonl only when a queued job starts.
            // Poll the same session instead of treating a missing file as a failed job.
            if seq == 0 {
                let session = retry_read(check, || self.get(&path))?;
                match session["status"].as_str() {
                    Some("queued" | "created") => {
                        state.lock().unwrap().phase = "queued";
                        thread::sleep(POLL);
                        continue;
                    }
                    Some("failed") => return Err("@generationError".into()),
                    _ => {}
                }
            }
            let started = running.get_or_insert_with(Instant::now);
            let page = match retry_read(check, || self.get(&format!("{path}/events?since={seq}"))) {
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
            let events = page["events"].as_array().ok_or("@invalidResponse")?;
            for e in events {
                seq = e["seq"].as_u64().unwrap_or(seq);
                if e["event"] == "error" {
                    return Err(e["message"].as_str().unwrap_or("@aceError").to_string());
                }
                if e["event"] == "metadata" {
                    if let Some(seconds) = e["metadata"]["duration"].as_f64() {
                        if let Some(clip) = state.lock().unwrap().clip_mut(id) {
                            clip.set_plan(seconds as f32);
                        }
                    }
                }
                if e["event"] == "audio" {
                    available = e["end"].as_u64().ok_or("@noLength")? as usize;
                    if available > 600 * RATE {
                        return Err("@tooLong".into());
                    }
                }
            }
            let status = page["status"].as_str().unwrap_or_default();
            let done = matches!(status, "complete" | "stopped" | "paused");
            if status == "failed" {
                return Err("@generationError".into());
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
                let samples = retry_read(check, || self.pcm(id, fetched, end, replay))?;
                let mut r = state.lock().unwrap();
                if r.closing || r.epoch != epoch {
                    return Err("@cancelled".into());
                }
                let Some(clip) = r.clip_mut(id) else {
                    return Ok(());
                };
                clip.pcm.extend_from_slice(&samples);
                fetched = end;
                if !replay {
                    r.generation_speed = Some(
                        fetched as f32 / RATE as f32 / started.elapsed().as_secs_f32().max(0.001),
                    );
                }
            }
            // The API can report "complete" on an intermediate page of a replay.
            if events.len() >= 256 {
                continue;
            }
            if done {
                if fetched == 0 {
                    return Err("@noAudio".into());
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
            Err(e) if e.contains("HTTP 404") => return Ok(true),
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

pub fn readiness() -> Result<String> {
    let info = Ace::new().info()?;
    Ok(info["readiness"].as_str().unwrap_or("unknown").to_owned())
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
            ws.iter().any(|w| {
                w["id"] == item.workspace
                    && (w["name"] == WORKSPACE || w["name"] == LEGACY_WORKSPACE)
            })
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
            if !r.can_prepare(epoch) {
                return Ok(());
            }
            r.phase = if track.vocal.is_some() {
                "lyrics"
            } else {
                "arranging"
            };
            r.profile.vocals.clone()
        };
        let cancelled = || !state.lock().unwrap().can_prepare(epoch);
        let mut lyrics = String::new();
        if track.vocal.is_some() {
            let result = crate::lyrics::write_song(&track, &settings.model, cancelled);
            let mut r = state.lock().unwrap();
            if !r.can_prepare(epoch) {
                return Ok(());
            }
            match result {
                Ok(song) => {
                    track.title = song.title;
                    lyrics = song.lyrics;
                }
                Err(e) if settings.mode == VocalMode::Sometimes => {
                    track.vocal = None;
                    r.error = format!("{e} @withoutVocals");
                }
                Err(e) => return Err(e),
            }
            r.phase = "arranging";
        }
        // Keep station and favourite descriptions out of the songwriter's context.
        let (context, personal) = {
            let r = state.lock().unwrap();
            r.profile.music_context(&track, r.upcoming())
        };
        let result = crate::lyrics::write_music(&track, &context, &settings.model, cancelled);
        let caption = {
            let mut r = state.lock().unwrap();
            if !r.can_prepare(epoch) {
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
        return Err("@invalidId".into());
    }
    let id = track.id.clone();
    {
        let mut r = state.lock().unwrap();
        if r.can_prepare(epoch) {
            let mut clip = Clip::new(track);
            clip.requested = replay;
            r.queue.push_back(clip);
        }
    }
    let result = ace.stream(state, &id, epoch, replay);
    let mut r = state.lock().unwrap();
    r.finish_stream(&id, result.is_ok());
    if r.epoch == epoch {
        r.replay = None;
    }
    result
}

// Only retry idempotent reads. Preserve the exact event sequence and PCM offset.
fn retry_read<T>(check: impl Fn() -> Result<()>, read: impl Fn() -> Result<T>) -> Result<T> {
    for attempt in 0..=3 {
        check()?;
        match read() {
            Err(e) if attempt < 3 && !e.contains("HTTP 4") => thread::sleep(POLL),
            result => return result,
        }
    }
    unreachable!()
}

fn clean(state: &Shared, retire: impl Fn(&Owned) -> Result<bool>) {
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
        {
            let r = state.lock().unwrap();
            if r.closing || !r.wants_track() {
                break;
            }
            if r.keep(&item.id) {
                continue;
            }
        }
        let retired = retire(&item).unwrap_or(false);
        let mut r = state.lock().unwrap();
        if let Some(i) = r.profile.owned.iter().position(|s| s.id == item.id) {
            let item = r.profile.owned.remove(i);
            if !retired {
                // A paused or temporarily unreachable session must not starve later ones.
                r.profile.owned.push(item);
            }
            r.dirty = true;
        }
    }
}

pub fn run(state: Shared) {
    let mut last_start = None::<Instant>;
    let mut check = Instant::now();
    let mut retry = Instant::now();
    let mut last_epoch = 0;
    let mut blocked = None;
    loop {
        let (want, epoch) = {
            let r = state.lock().unwrap();
            if r.closing {
                break;
            }
            (r.wants_track(), r.epoch)
        };
        if epoch != last_epoch {
            last_epoch = epoch;
            blocked = None;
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
        if !want || !state.lock().unwrap().can_prepare(epoch) {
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
                    err = "@retryConnection".into();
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
                    r.error = "@checkModels".into();
                }
                continue;
            }
            Ok(i) => {
                last_start = None;
                // A failed read or an app restart must not pile up new jobs
                // behind an already accepted radio session.
                let mut r = state.lock().unwrap();
                if r.replay.is_none() && has_active_job(&i, &r.profile.owned) {
                    if blocked.get_or_insert_with(Instant::now).elapsed() >= DEADLINE {
                        r.stop();
                        r.error = "@generationTimeout".into();
                    } else {
                        r.phase = "queued";
                    }
                    continue;
                }
            }
        }
        blocked = None;
        clean(&state, |item| ace.retire(item));
        let (track, replay) = {
            let mut r = state.lock().unwrap();
            if !r.can_prepare(epoch) {
                continue;
            }
            r.error.clear();
            r.phase = "request";
            match &r.replay {
                Some(t) => (t.clone(), true),
                None => (
                    r.profile.generate_next(&mut rand::rng(), r.upcoming()),
                    false,
                ),
            }
        };
        let result = produce(&ace, &state, track, replay, epoch);
        let mut r = state.lock().unwrap();
        if epoch != r.epoch {
            continue;
        }
        if let Err(e) = result {
            r.error = if replay {
                format!("@failedReplay {e}")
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
    fn cleanup_moves_past_four_deferred_sessions() {
        let state = Shared::default();
        {
            let mut r = state.lock().unwrap();
            r.toggle();
            r.profile.owned = (1..=5)
                .map(|seed| Owned {
                    id: seed.to_string(),
                    workspace: String::new(),
                    title: String::new(),
                    seed,
                    caption: String::new(),
                })
                .collect();
        }
        for _ in 0..2 {
            clean(&state, |item| {
                if item.seed == 1 {
                    Err("offline".into())
                } else {
                    Ok(item.seed == 5)
                }
            });
        }
        let r = state.lock().unwrap();
        assert_eq!(r.profile.owned.len(), 4);
        assert!(r.profile.owned.iter().all(|s| s.seed != 5));
    }

    #[test]
    fn even_the_initial_queue_has_a_deadline() {
        let state = Shared::default();
        let result = Ace::new().read_stream(&state, "test", 0, false, Duration::ZERO);
        assert_eq!(result.unwrap_err(), "@generationTimeout");
    }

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
                    r#"{"status":"running","events":[{"event":"audio","seq":1,"end":1}]}"#,
                ),
                (pcm, 200, "\0\0\0\0\0\0\0\0"),
                ("/api/sessions/test/events?since=1", 503, "{}"),
                (
                    "/api/sessions/test/events?since=1",
                    200,
                    r#"{"status":"complete","events":[{"event":"audio","seq":2,"end":2}]}"#,
                ),
                (
                    "/api/sessions/test/pcm?start=1&end=2&mix=preview",
                    200,
                    "\0",
                ),
                (
                    "/api/sessions/test/pcm?start=1&end=2&mix=preview",
                    200,
                    "\0\0\0\0\0\0\0\0",
                ),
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
        state.lock().unwrap().queue.push_back(Clip::new(track));
        ace.stream(&state, "test", 0, false).unwrap();
        server.join().unwrap();
        assert_eq!(state.lock().unwrap().queue.front().unwrap().pcm.len(), 4);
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
        lib["workspaces"][0]["name"] = json!("Other");
        assert!(!disposable(&own, &song, &lib));
        lib["workspaces"][0]["name"] = json!(LEGACY_WORKSPACE);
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
        state.lock().unwrap().toggle();
        state.lock().unwrap().profile.vocals.mode = mode;
        let t = state.lock().unwrap().profile.generate(&mut rand::rng());
        produce(&ace, &state, t, false, 0).unwrap();
        let item = {
            let mut r = state.lock().unwrap();
            let c = r.queue.pop_front().unwrap();
            eprintln!("ACE supplied {:.2}s", c.buffered());
            assert!(c.ready() && c.done && c.pcm.iter().any(|v| v.abs() > 0.001));
            c.track
        };
        let path = format!("/sessions/{}", item.id);
        let session = ace.get(&path).unwrap();
        assert_eq!(session["song"]["title"], item.title);
        produce(&ace, &state, item, true, 0).unwrap();
        state.lock().unwrap().queue.pop_front();
        clean(&state, |item| ace.retire(item));
        assert!(state.lock().unwrap().profile.owned.is_empty());
        assert!(ace.get(&path).is_err());
        if mode == VocalMode::Always {
            let lyrics = session["options"]["lyrics"].as_str().unwrap();
            assert!(lyrics.contains("[Chorus]") && lyrics.contains("[Verse]"));
        }
    }
}
