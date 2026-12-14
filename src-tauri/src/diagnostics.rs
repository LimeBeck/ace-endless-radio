// Read-only, explicit checks. Never wake models or start a service from this panel.
use crate::{ace, player::Shared};
use rodio::cpal::{
    self,
    traits::{DeviceTrait, HostTrait},
};
use serde_json::{json, Value};
use std::{
    fs, io,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};

fn executable(path: &Path) -> bool {
    let runnable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if path.is_absolute() {
        runnable(path)
    } else {
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .any(|dir| runnable(&dir.join(path)))
    }
}

fn bytes_in(dir: &Path) -> io::Result<u64> {
    let mut total = 0;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            total += bytes_in(&entry.path())?;
        } else if kind.is_file() {
            total += entry.metadata()?.blocks() * 512;
        }
    }
    Ok(total)
}

fn usage(root: &Path, ids: &[String]) -> Option<u64> {
    let mut total = 0;
    for id in ids {
        if !ace::session_id(id) || !root.join(id).symlink_metadata().ok()?.is_dir() {
            return None;
        }
        total += bytes_in(&root.join(id)).ok()?;
    }
    Some(total)
}

#[tauri::command]
pub async fn diagnose(state: tauri::State<'_, Shared>) -> Result<Value, String> {
    let (ids, mpris) = {
        let r = state.lock().unwrap();
        (
            r.profile
                .owned
                .iter()
                .map(|o| o.id.clone())
                .collect::<Vec<_>>(),
            r.mpris,
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        let device = cpal::default_host()
            .default_output_device()
            .and_then(|device| {
                device.default_output_config().ok()?;
                device.name().ok()
            });
        let disk = dirs::data_local_dir()
            .and_then(|dir| usage(&dir.join("acemusic/outputs/versions"), &ids));
        let readiness = ace::readiness().unwrap_or_else(|e| {
            if e == "@portConflict" {
                "conflict"
            } else {
                "offline"
            }
            .into()
        });
        json!({
            "port":ace::port(), "readiness":readiness, "installed":executable(&ace::executable()),
            "audio":device, "disk":disk, "recordings":ids.len(), "mpris":mpris,
            "llama":executable(Path::new("llama-cli")),
        })
    })
    .await
    .map_err(|_| "@diagnosticError".into())
}

#[test]
fn disk_usage_counts_only_owned_recordings_and_skips_links() {
    let dir = tempfile::tempdir().unwrap();
    let id = "a".repeat(32);
    let target = dir.path().join(&id);
    fs::create_dir(&target).unwrap();
    let file = target.join("audio");
    fs::write(&file, [42; 8192]).unwrap();
    std::os::unix::fs::symlink(dir.path(), target.join("link")).unwrap();
    assert_eq!(
        usage(dir.path(), &[id]),
        Some(file.metadata().unwrap().blocks() * 512)
    );
    assert_eq!(usage(dir.path(), &["..".into()]), None);
}
