#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod ace;
mod export;
mod llama;
mod lyrics;
mod meter;
mod music;
mod player;

use music::{Profile, Track, Tune, Vocals};
use player::Shared;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};
use tauri::{Manager, State};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Ru,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Toggle,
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
        Action::Toggle => r.toggle(),
        Action::Tune { tune, start } => r.select(tune, start)?,
        Action::Skip => r.skip(),
        Action::Replay { id } => {
            let track = r.profile.find(&id).ok_or("@missingRecording")?.clone();
            r.replay_track(track)?;
        }
        Action::Like { id } => r.profile.like(&id)?,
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

#[tauri::command]
fn snapshot(state: State<'_, Shared>, language: Language) -> Value {
    let r = state.lock().unwrap();
    let p = &r.profile;
    let current = r.current.as_ref();
    let next = r.next.as_ref();
    // Display metadata is independent of the original session in the ACE library.
    let view = |track: &Track| {
        json!({
            "id":track.id, "title":track.display_title(language), "tune":track.tune,
            "bpm":track.bpm, "personal":track.personal, "vocal":track.vocal
        })
    };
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
        "likes":p.likes.iter().map(view).collect::<Vec<_>>(),
        "history":p.history.iter().map(view).collect::<Vec<_>>(),
        "current":current.map(|c|view(&c.track)),
        "position":current.map_or(0.,|c|c.position()),
        "duration":current.and_then(|c|c.duration()),
        "pending":next.map(|c| &c.track).or(r.replay.as_ref()).map(view),
        "buffered":next.map_or(0.,|c|c.buffered()),
        "ready":next.is_some_and(|c|c.ready()),
        "changing":r.change
    })
}

fn save(state: &Shared, path: &Path) {
    let profile = {
        let mut r = state.lock().unwrap();
        if !r.dirty {
            return;
        }
        r.dirty = false;
        r.profile.clone()
    };
    let tmp = path.with_extension("tmp");
    let res =
        fs::write(&tmp, serde_json::to_vec(&profile).unwrap()).and_then(|_| fs::rename(tmp, path));
    let mut r = state.lock().unwrap();
    r.storage_error = res.is_err();
    r.dirty |= r.storage_error;
}

fn persist(state: Shared, path: PathBuf) {
    loop {
        let closing = state.lock().unwrap().closing;
        save(&state, &path);
        if closing {
            break;
        }
        thread::sleep(Duration::from_millis(350));
    }
}

fn main() {
    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            control,
            snapshot,
            levels,
            export::save_track,
            lyrics::local_models,
            lyrics::translate_lyrics,
            ace::song_lyrics
        ])
        .build(tauri::generate_context!())
        .expect("Не удалось запустить ACE Radio");
    let dir = app.path().app_data_dir().unwrap();
    fs::create_dir_all(&dir).expect("Не удалось создать каталог профиля");
    let lock = fs::File::create(dir.join("radio.lock")).unwrap();
    if lock.try_lock().is_err() {
        eprintln!("ACE Radio уже запущено");
        return;
    }
    let path = dir.join("profile.json");
    let mut profile: Profile = fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if !profile.tune.valid() {
        profile.tune = Profile::default().tune;
    }
    let state = Shared::default();
    state.lock().unwrap().profile = profile;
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
    let mut writer = Some(thread::spawn(move || persist(store, profile_path)));
    app.run(move |_, event| {
        if let tauri::RunEvent::Exit = event {
            state.lock().unwrap().closing = true;
            // Allow the worker to stop our pending ACE session, never the shared service.
            let _ = stopped.recv_timeout(Duration::from_millis(1800));
            if let Some(w) = writer.take() {
                let _ = w.join();
            }
            save(&state, &path);
            let _ = lock.unlock();
        }
    });
}
