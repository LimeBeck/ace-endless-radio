// Single writer, atomic replacement and a last known good copy. Never let a
// failed read turn an existing library into an empty, writable profile.
use crate::{music::Profile, player::Shared};
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    thread,
    time::Duration,
};

const VERSION: u64 = 1;

fn decode(bytes: &[u8]) -> Result<Profile, &'static str> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| "@profileInvalid")?;
    if value.get("version").is_some_and(|v| v != VERSION) {
        return Err("@profileVersion");
    }
    // 0.1.0 profiles did not have a version field.
    if !value.is_object() || value.get("likes").is_none() {
        return Err("@profileInvalid");
    }
    let mut p: Profile = serde_json::from_value(value).map_err(|_| "@profileInvalid")?;
    if !p.tune.valid() {
        p.tune = Profile::default().tune;
    }
    p.volume = p.volume.min(100);
    p.fade = p.fade.clamp(1, 10);
    p.queue_depth = p.queue_depth.clamp(1, crate::player::MAX_QUEUE);
    Ok(p)
}

fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

fn load(path: &Path) -> Result<(Profile, &'static str), &'static str> {
    let original = match fs::read(path) {
        Ok(bytes) => match decode(&bytes) {
            Ok(p) => return Ok((p, "")),
            Err("@profileInvalid") => Some(bytes),
            Err(e) => return Err(e),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(_) => return Err("@profileInvalid"),
    };
    let backup = match fs::read(path.with_extension("bak")) {
        Ok(bytes) => bytes,
        Err(e) if original.is_none() && e.kind() == io::ErrorKind::NotFound => {
            return Ok((Profile::default(), ""))
        }
        Err(_) => return Err("@profileInvalid"),
    };
    let p = decode(&backup)?;
    if let Some(bytes) = original {
        let archive = || -> io::Result<()> {
            let mut tmp = tempfile::Builder::new()
                .prefix("profile.damaged-")
                .tempfile_in(path.parent().unwrap())?;
            tmp.write_all(&bytes)?;
            tmp.as_file().sync_all()?;
            tmp.keep()?;
            Ok(())
        };
        archive().map_err(|_| "@profileInvalid")?;
    }
    atomic(path, &backup).map_err(|_| "@profileInvalid")?;
    Ok((p, "@profileRestored"))
}

pub fn initialize(state: &Shared, path: &Path) {
    let mut r = state.lock().unwrap();
    match load(path) {
        Ok((profile, notice)) => {
            r.profile = profile;
            r.storage_notice = notice;
        }
        Err(notice) => {
            r.storage_notice = notice;
            r.read_only = true;
        }
    }
}

fn write(path: &Path, p: &Profile) -> io::Result<()> {
    let mut value = serde_json::to_value(p)?;
    value["version"] = VERSION.into();
    let bytes = serde_json::to_vec(&value)?;
    // Keep the original on migration and refuse to rotate corrupt data into the backup.
    let previous = match fs::read(path) {
        Ok(previous) => {
            decode(&previous).map_err(io::Error::other)?;
            previous
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => bytes.clone(),
        Err(e) => return Err(e),
    };
    atomic(&path.with_extension("bak"), &previous)?;
    atomic(path, &bytes)?;
    fs::File::open(path.parent().unwrap())?.sync_all()
}

pub fn save(state: &Shared, path: &Path) {
    let profile = {
        let mut r = state.lock().unwrap();
        if !r.dirty || r.read_only {
            return;
        }
        r.dirty = false;
        r.profile.clone()
    };
    let result = write(path, &profile);
    let mut r = state.lock().unwrap();
    r.storage_error = result.is_err();
    r.dirty |= r.storage_error;
}

pub fn persist(state: Shared, path: &Path) {
    loop {
        let closing = state.lock().unwrap().closing;
        save(&state, path);
        if closing {
            break;
        }
        thread::sleep(Duration::from_millis(350));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_profiles_default_to_one_and_depth_survives_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let mut p = decode(br#"{"likes":[]}"#).unwrap();
        assert_eq!(p.queue_depth, 1);
        p.queue_depth = 3;
        write(&path, &p).unwrap();
        assert_eq!(load(&path).unwrap().0.queue_depth, 3);
        assert_eq!(
            decode(br#"{"likes":[],"queue_depth":0}"#)
                .unwrap()
                .queue_depth,
            1
        );
        assert_eq!(
            decode(br#"{"likes":[],"queue_depth":255}"#)
                .unwrap()
                .queue_depth,
            3
        );
    }

    #[test]
    fn migration_and_recovery_preserve_likes_and_damaged_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        let mut p = Profile::default();
        let mut track = p.generate(&mut rand::rng());
        track.id = "favorite".into();
        p.likes.push(track);
        fs::write(&path, serde_json::to_vec(&p).unwrap()).unwrap();
        write(&path, &p).unwrap();
        let mut corrupt: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(corrupt["version"], VERSION);
        corrupt["volume"] = "65".into();
        let bad = serde_json::to_vec(&corrupt).unwrap();
        fs::write(&path, &bad).unwrap();
        let (loaded, warning) = load(&path).unwrap();
        assert_eq!(warning, "@profileRestored");
        assert_eq!(loaded.likes[0].id, "favorite");
        assert!(fs::read_dir(dir.path())
            .unwrap()
            .any(|f| fs::read(f.unwrap().path()).unwrap() == bad));
        assert_eq!(load(&path).unwrap().1, "");
    }

    #[test]
    fn never_replace_an_unrecoverable_or_future_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("profile.json");
        for bytes in ["{", r#"{"version":999,"likes":[]}"#] {
            fs::write(&path, bytes).unwrap();
            let state = Shared::default();
            initialize(&state, &path);
            state.lock().unwrap().dirty = true;
            save(&state, &path);
            assert_eq!(fs::read_to_string(&path).unwrap(), bytes);
            assert!(state.lock().unwrap().read_only);
            write(&dir.path().join("other.json"), &Profile::default()).unwrap();
            fs::copy(dir.path().join("other.json"), path.with_extension("bak")).unwrap();
        }
    }
}
