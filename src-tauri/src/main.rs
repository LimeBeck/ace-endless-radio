#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ace;
mod diagnostics;
mod export;
mod llama;
mod lyrics;
mod meter;
mod mpris;
mod music;
mod player;
mod storage;

use music::{Track, Tune, Vocals};
use player::Shared;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{fs, thread, time::Duration};
use tauri::{Manager, State};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Ru,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Toggle,
    QueueDepth {
        value: u8,
    },
    Sleep {
        minutes: u16,
    },
    Tune {
        tune: Tune,
        #[serde(default)]
        start: bool,
    },
    Skip,
    Replay {
        id: String,
    },
    Like {
        id: String,
    },
    Volume {
        value: u8,
    },
    Personal {
        value: bool,
    },
    Vocals {
        value: Vocals,
    },
    Animations {
        value: bool,
    },
    Covers {
        value: bool,
    },
    Fade {
        value: u8,
    },
}

#[tauri::command]
fn control(state: State<'_, Shared>, action: Action) -> Result<(), String> {
    let mut r = state.lock().unwrap();
    match action {
        Action::QueueDepth { value } => r.set_queue_depth(value),
        Action::Sleep { minutes } => return r.set_timer(minutes),
        Action::Toggle => r.toggle(),
        Action::Tune { tune, start } => r.select(tune, start)?,
        Action::Skip => r.skip(),
        Action::Replay { id } => {
            let track = r.profile.find(&id).ok_or("@missingRecording")?.clone();
            r.replay_track(track)?;
        }
        Action::Like { id } => {
            r.profile.like(&id)?;
            r.library_revision += 1;
        }
        Action::Volume { value } => r.profile.volume = value.min(100),
        Action::Personal { value } => r.profile.personal = value,
        Action::Vocals { value } => r.set_vocals(value),
        Action::Animations { value } => r.profile.animations = Some(value),
        Action::Covers { value } => r.profile.covers = Some(value),
        Action::Fade { value } => r.profile.fade = value.clamp(1, 10),
    }
    if !r.playing() || r.profile.volume == 0 || r.profile.animations == Some(false) {
        r.meter.reset();
    }
    r.dirty = true;
    Ok(())
}

#[tauri::command]
fn levels(state: State<'_, Shared>) -> meter::Levels {
    let mut r = state.lock().unwrap();
    if r.playing()
        && r.current.is_some()
        && r.profile.volume > 0
        && r.profile.animations != Some(false)
    {
        r.meter.read()
    } else {
        meter::Levels::default()
    }
}

fn track_view(track: &Track, language: Language) -> Value {
    json!({
        "id":track.id, "title":track.display_title(language), "tune":track.tune,
        "bpm":track.bpm, "personal":track.personal, "vocal":track.vocal
    })
}

#[tauri::command]
fn library(state: State<'_, Shared>, language: Language) -> Value {
    let (revision, likes, history) = {
        let r = state.lock().unwrap();
        (
            r.library_revision,
            r.profile.likes.clone(),
            r.profile.history.clone(),
        )
    };
    let view = |track: &Track| track_view(track, language);
    json!({
        "revision":revision, "likes":likes.iter().map(view).collect::<Vec<_>>(),
        "history":history.iter().map(view).collect::<Vec<_>>()
    })
}

#[tauri::command]
fn snapshot(state: State<'_, Shared>, language: Language) -> Value {
    playback_view(&state, language)
}

fn playback_view(state: &Shared, language: Language) -> Value {
    let mut r = state.lock().unwrap();
    r.language = language;
    let p = &r.profile;
    let current = r.current.as_ref();
    let next = r.queue.front();
    let view = |track: &Track| track_view(track, language);
    let (minutes, remaining) = r.timer();
    let message = if r.storage_error {
        "@writeProfile"
    } else if !r.audio_error.is_empty() {
        &r.audio_error
    } else {
        &r.error
    };
    json!({
        "playing":r.playing(),"paused":r.paused(),"online":r.online,"phase":r.phase,"error":message,
        "volume":p.volume,"fade":p.fade,"personal":p.personal,"tune":p.tune,
        "animations": p.animations, "covers": p.covers, "vocals":p.vocals,
        "revision":r.library_revision,"notice":r.storage_notice,
        "queueDepth":p.queue_depth,"queueReady":r.queue.iter().take_while(|c| c.ready()).count(),
        "sleepMinutes":minutes, "remaining":remaining, "speed":r.generation_speed,
        "current":current.map(|c|view(&c.track)),
        "position":current.map_or(0.,|c|c.position()),
        "duration":current.and_then(|c|c.duration()),
        "pending":next.map(|c| &c.track).or(r.replay.as_ref()).map(view),
        "buffered":next.map_or(0.,|c|c.buffered()),
        "ready":next.is_some_and(|c|c.ready()),
        "changing":r.change
    })
}

fn allowed_link(url: &str) -> bool {
    matches!(
        url,
        env!("CARGO_PKG_REPOSITORY")
            | "https://acemusic.ai"
            | "https://www.apache.org/licenses/LICENSE-2.0"
            | "https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE"
    )
}

#[tauri::command]
fn open_link(url: &str) -> Result<(), ()> {
    if !allowed_link(url) {
        return Err(());
    }
    gtk::gio::AppInfo::launch_default_for_uri(url, None::<&gtk::gio::AppLaunchContext>)
        .map_err(|_| ())
}

fn main() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            control,
            snapshot,
            library,
            open_link,
            diagnostics::diagnose,
            levels,
            export::save_track,
            lyrics::local_models,
            lyrics::translate_lyrics,
            ace::song_lyrics
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить Endless Radio");
    let dir = app.path().app_data_dir().unwrap();
    fs::create_dir_all(&dir).expect("Не удалось создать каталог профиля");
    let lock = fs::File::create(dir.join("radio.lock")).unwrap();
    if lock.try_lock().is_err() {
        eprintln!("Endless Radio уже запущено");
        return;
    }
    let path = dir.join("profile.json");
    let state = Shared::default();
    storage::initialize(&state, &path);
    mpris::start(app.handle().clone(), state.clone());
    app.manage(state.clone());
    let api = state.clone();
    let (done, stopped) = std::sync::mpsc::channel();
    thread::spawn(move || {
        ace::run(api);
        let _ = done.send(());
    });
    let player = state.clone();
    thread::spawn(move || player::audio_thread(player));
    let store = state.clone();
    let profile_path = path.clone();
    let mut writer = Some(thread::spawn(move || {
        storage::persist(store, &profile_path)
    }));
    app.run(move |_, event| {
        if let tauri::RunEvent::Exit = event {
            state.lock().unwrap().closing = true;
            // Allow the worker to stop our pending ACE session, never the shared service.
            let _ = stopped.recv_timeout(Duration::from_millis(1800));
            if let Some(w) = writer.take() {
                let _ = w.join();
            }
            storage::save(&state, &path);
            let _ = lock.unlock();
        }
    });
}

#[test]
fn only_known_public_links_can_open_in_the_browser() {
    let html = include_str!("../../index.html");
    for link in html.split("href=\"https://").skip(1) {
        assert!(allowed_link(&format!(
            "https://{}",
            link.split('"').next().unwrap()
        )));
    }
    assert!(allowed_link("https://acemusic.ai"));
    assert!(allowed_link(env!("CARGO_PKG_REPOSITORY")));
    assert!(!allowed_link("https://acemusic.ai.example.com"));
    assert!(!allowed_link("file:///tmp/test"));
}

#[test]
fn playback_poll_is_independent_of_the_size_of_favorites() {
    let state = Shared::default();
    let before = playback_view(&state, Language::Ru);
    {
        let mut r = state.lock().unwrap();
        let track = r.profile.generate(&mut rand::rng());
        r.profile.likes = vec![track; 5000];
    }
    assert_eq!(playback_view(&state, Language::Ru), before);
    assert!(before.get("history").is_none() && before.get("likes").is_none());
}
