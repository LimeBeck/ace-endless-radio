use crate::{ace, player::Shared, Language};
use gtk::{prelude::*, FileChooserAction, FileChooserDialog, FileFilter, ResponseType};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};
use tauri::{async_runtime, ipc::Channel, State, WebviewWindow};

const FORMATS: [&str; 3] = ["mp3", "flac", "wav"];

fn suggested_name(title: &str) -> String {
    let name = title.replace(|c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c), " ");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches([' ', '.']);
    let end = name.floor_char_boundary(220);
    let stem = if name.is_empty() {
        "Endless Radio"
    } else {
        &name[..end]
    };
    format!("{stem}.mp3")
}

fn format_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    FORMATS.into_iter().find(|f| ext.eq_ignore_ascii_case(f))
}

struct Destination {
    path: PathBuf,
    format: &'static str,
    replace: bool,
}

impl Destination {
    fn new(path: PathBuf, selected: &'static str) -> Self {
        if let Some(format) = format_of(&path) {
            // GTK confirms replacement only for the exact path in the dialog.
            let replace = path.exists();
            Self {
                path,
                format,
                replace,
            }
        } else {
            Self {
                path: path.with_added_extension(selected),
                format: selected,
                replace: false,
            }
        }
    }

    fn write(&self, mut audio: impl Read, length: Option<u64>) -> io::Result<()> {
        let mut tmp =
            tempfile::NamedTempFile::new_in(self.path.parent().unwrap_or(Path::new(".")))?;
        let bytes = io::copy(&mut audio, &mut tmp)?;
        if bytes == 0 || length.is_some_and(|n| n != bytes) {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "@incompleteAudio",
            ));
        }
        tmp.as_file().sync_all()?;
        if self.replace {
            tmp.persist(&self.path)?;
        } else {
            tmp.persist_noclobber(&self.path)?;
        }
        Ok(())
    }
}

fn selected_format(dialog: &FileChooserDialog) -> &'static str {
    let name = dialog.filter().and_then(|f| f.name()).unwrap_or_default();
    FORMATS
        .into_iter()
        .find(|f| name.eq_ignore_ascii_case(f))
        .unwrap_or("mp3")
}

// Keep all filesystem choices in the native dialog. The webview supplies only
// a track ID and never gains permission to write arbitrary paths.
async fn choose_file(
    window: WebviewWindow,
    name: String,
    language: Language,
) -> Result<Option<Destination>, String> {
    let (sender, mut receiver) = async_runtime::channel(1);
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let Ok(parent) = parent.gtk_window() else {
                return;
            };
            let (title, cancel, save) = match language {
                Language::En => ("Save track", "Cancel", "Save"),
                Language::Ru => ("Сохранить трек", "Отмена", "Сохранить"),
            };
            let dialog = FileChooserDialog::with_buttons(
                Some(title),
                Some(&parent),
                FileChooserAction::Save,
                &[(cancel, ResponseType::Cancel), (save, ResponseType::Accept)],
            );
            dialog.set_modal(true);
            dialog.set_do_overwrite_confirmation(true);
            dialog.set_default_response(ResponseType::Accept);
            if let Some(dir) = dirs::audio_dir()
                .filter(|p| p.is_dir())
                .or_else(dirs::home_dir)
            {
                dialog.set_current_folder(dir);
            }
            for format in FORMATS {
                let filter = FileFilter::new();
                filter.set_name(Some(&format.to_uppercase()));
                filter.add_pattern(&format!("*.{format}"));
                dialog.add_filter(filter);
            }
            dialog.set_current_name(&name);
            dialog.connect_filter_notify(|dialog| {
                if let Some(name) = dialog.current_name() {
                    let path = Path::new(name.as_str());
                    let format = selected_format(dialog);
                    let updated = if format_of(path).is_some() {
                        path.with_extension(format)
                    } else {
                        path.with_added_extension(format)
                    };
                    dialog.set_current_name(&updated.to_string_lossy());
                }
            });
            gtk::glib::MainContext::default().spawn_local(async move {
                let path = if dialog.run_future().await == ResponseType::Accept {
                    dialog
                        .filename()
                        .map(|path| Destination::new(path, selected_format(&dialog)))
                } else {
                    None
                };
                dialog.close();
                let _ = sender.send(path).await;
            });
        })
        .map_err(|e| e.to_string())?;
    receiver.recv().await.ok_or_else(|| "@openSave".into())
}

#[tauri::command]
pub async fn save_track(
    window: WebviewWindow,
    state: State<'_, Shared>,
    id: String,
    language: Language,
    progress: Channel<String>,
) -> Result<Option<String>, String> {
    let name = {
        let mut radio = state.lock().unwrap();
        let track = radio
            .profile
            .find(&id)
            .filter(|_| ace::session_id(&id))
            .ok_or("@trackMissing")?;
        let name = suggested_name(track.display_title(language));
        if !radio.saving.insert(id.clone()) {
            return Err("@alreadySaving".into());
        }
        name
    };
    let result = save(window, name, id.clone(), language, progress).await;
    state.lock().unwrap().saving.remove(&id);
    result
}

async fn save(
    window: WebviewWindow,
    name: String,
    id: String,
    language: Language,
    progress: Channel<String>,
) -> Result<Option<String>, String> {
    let Some(dest) = choose_file(window, name, language).await? else {
        return Ok(None);
    };
    async_runtime::spawn_blocking(move || {
        let mut body = ace::export_audio(&id, dest.format, |text| {
            let _ = progress.send(text.to_owned());
        })?;
        let length = body.content_length();
        let reader = body.with_config().limit(256 * 1024 * 1024).reader();
        dest.write(reader, length).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => "@fileExists".into(),
            _ => format!("@saveError. {e}"),
        })?;
        Ok(Some(dest.path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|_| "@saveError")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn suggested_name_is_a_single_safe_unicode_file_name() {
        assert_eq!(suggested_name(".../冬の雨: \n Зима?"), "冬の雨 Зима.mp3");
        assert_eq!(suggested_name("..\\/\0"), "Endless Radio.mp3");
        let name = suggested_name(&"Я🎼".repeat(100));
        assert!(name.len() <= 224);
        assert_eq!(format_of(Path::new(&name)), Some("mp3"));
    }

    #[test]
    fn explicit_audio_extension_wins_and_missing_extension_uses_the_filter() {
        let dir = tempfile::tempdir().unwrap();
        let typed = Destination::new(dir.path().join("Track.WAV"), "mp3");
        assert_eq!(typed.format, "wav");
        assert!(typed.path.ends_with("Track.WAV"));
        let selected = Destination::new(dir.path().join("Track 1.5"), "flac");
        assert!(selected.path.ends_with("Track 1.5.flac"));
        assert_eq!(selected.format, "flac");
    }

    #[test]
    fn only_a_complete_export_replaces_a_confirmed_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Song.mp3");
        fs::write(&path, b"old").unwrap();
        let dest = Destination::new(path.clone(), "mp3");
        assert!(dest.write(&b""[..], None).is_err());
        assert!(dest.write(&b"short"[..], Some(15)).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        dest.write(&b"new"[..], Some(3)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[test]
    fn adding_an_extension_or_waiting_for_ace_never_silently_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Song.mp3");
        let pending = Destination::new(path.clone(), "mp3");
        fs::write(&path, b"old").unwrap();
        let extended = Destination::new(dir.path().join("Song"), "mp3");
        for dest in [pending, extended] {
            assert_eq!(
                dest.write(&b"new"[..], None).unwrap_err().kind(),
                io::ErrorKind::AlreadyExists
            );
        }
        assert_eq!(fs::read(&path).unwrap(), b"old");
    }
}
