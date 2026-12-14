// Export on GTK's session bus and main loop. No D-Bus calls on the audio callback.
use crate::player::{Radio, Shared};
use gtk::{
    gio,
    glib::{self, prelude::*, variant::ObjectPath, Variant},
};
use std::{collections::BTreeMap, time::Duration};
use tauri::Manager;

const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT: &str = "org.mpris.MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
const NAME: &str = "org.mpris.MediaPlayer2.EndlessRadio";
const XML: &str = include_str!("mpris.xml");

fn metadata(r: &Radio) -> Variant {
    let mut fields = BTreeMap::new();
    if let Some(c) = &r.current {
        let id =
            ObjectPath::try_from(format!("{PATH}/track/{}", c.track.id)).unwrap_or_else(|_| {
                ObjectPath::try_from("/org/mpris/MediaPlayer2/TrackList/NoTrack").unwrap()
            });
        fields.insert("mpris:trackid", id.to_variant());
        fields.insert(
            "xesam:title",
            c.track.display_title(r.language).to_variant(),
        );
        fields.insert(
            "xesam:artist",
            vec![c.track.station_name(r.language)].to_variant(),
        );
        if let Some(seconds) = c.duration() {
            fields.insert("mpris:length", ((seconds * 1_000_000.) as i64).to_variant());
        }
    }
    fields.to_variant()
}

fn property(r: &Radio, key: &str) -> Variant {
    match key {
        "CanQuit" | "CanRaise" | "CanPlay" | "CanPause" | "CanControl" => true.to_variant(),
        "HasTrackList" | "CanSeek" => false.to_variant(),
        "CanGoNext" => r.current.is_some().to_variant(),
        "CanGoPrevious" => (r.profile.history.len() > 1).to_variant(),
        "Identity" => "Endless Radio".to_variant(),
        "DesktopEntry" => "endless-radio".to_variant(),
        "SupportedUriSchemes" | "SupportedMimeTypes" => Vec::<String>::new().to_variant(),
        "Rate" | "MinimumRate" | "MaximumRate" => 1.0f64.to_variant(),
        "Volume" => (r.profile.volume as f64 / 100.).to_variant(),
        "PlaybackStatus" => (if r.playing() {
            "Playing"
        } else if r.paused() {
            "Paused"
        } else {
            "Stopped"
        })
        .to_variant(),
        "Position" => r
            .current
            .as_ref()
            .map_or(0i64, |c| (c.position() * 1_000_000.) as i64)
            .to_variant(),
        "Metadata" => metadata(r),
        _ => unreachable!("unregistered property"),
    }
}

fn transport(r: &mut Radio, method: &str) -> bool {
    match method {
        "PlayPause" => r.toggle(),
        "Play" if !r.playing() => r.toggle(),
        "Pause" if r.playing() => r.toggle(),
        "Play" | "Pause" => (),
        "Next" => r.skip(),
        "Previous" => {
            if let Some(t) = r.profile.history.get(1).cloned() {
                return r.replay_track(t).is_ok();
            }
        }
        "Stop" => r.stop(),
        _ => return false,
    }
    if !r.playing() {
        r.meter.reset();
    }
    true
}

fn set(r: &mut Radio, key: &str, value: &Variant) -> bool {
    let Some(v) = value.get::<f64>().filter(|v| v.is_finite()) else {
        return false;
    };
    if key == "Rate" {
        return v == 1.;
    }
    if key != "Volume" {
        return false;
    }
    r.profile.volume = (v.clamp(0., 1.) * 100.).round() as u8;
    if r.profile.volume == 0 {
        r.meter.reset();
    }
    r.dirty = true;
    true
}

fn register(
    bus: gio::DBusConnection,
    app: tauri::AppHandle,
    state: Shared,
) -> Result<(), glib::Error> {
    let node = gio::DBusNodeInfo::for_xml(XML)?;
    for name in [ROOT, PLAYER] {
        let info = node.lookup_interface(name).unwrap();
        let app = app.clone();
        let read = state.clone();
        let write = state.clone();
        let handle = state.clone();
        bus.register_object(PATH, &info)
            .property(move |_, _, _, _, key| property(&read.lock().unwrap(), key))
            .set_property(move |_, _, _, _, key, v| set(&mut write.lock().unwrap(), key, &v))
            .method_call(move |_, _, _, _, method, _, invocation| {
                match method {
                    "Raise" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "Quit" => {
                        invocation.return_value(None);
                        app.exit(0);
                        return;
                    }
                    _ if transport(&mut handle.lock().unwrap(), method) => (),
                    _ => {
                        invocation.return_dbus_error(
                            "org.freedesktop.DBus.Error.NotSupported",
                            "Unsupported radio operation",
                        );
                        return;
                    }
                }
                invocation.return_value(None);
            })
            .build()?;
    }
    let mut previous = BTreeMap::new();
    glib::timeout_add_local(Duration::from_millis(250), move || {
        let mut changes = BTreeMap::new();
        {
            let r = state.lock().unwrap();
            if r.closing || bus.is_closed() {
                return glib::ControlFlow::Break;
            }
            for key in [
                "PlaybackStatus",
                "Metadata",
                "Volume",
                "CanGoPrevious",
                "CanGoNext",
            ] {
                let value = property(&r, key);
                if previous.get(key) != Some(&value) {
                    previous.insert(key, value.clone());
                    changes.insert(key, value);
                }
            }
        }
        if !changes.is_empty() {
            let args = (PLAYER, changes, Vec::<String>::new()).to_variant();
            let _ = bus.emit_signal(
                None,
                PATH,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                Some(&args),
            );
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}

pub fn start(app: tauri::AppHandle, state: Shared) {
    let server = state.clone();
    let acquired = state.clone();
    gio::bus_own_name(
        gio::BusType::Session,
        NAME,
        gio::BusNameOwnerFlags::DO_NOT_QUEUE,
        move |bus, _| {
            if let Err(e) = register(bus, app.clone(), server.clone()) {
                eprintln!("MPRIS: {e}");
            }
        },
        move |_, _| acquired.lock().unwrap().mpris = true,
        move |_, _| state.lock().unwrap().mpris = false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_are_idempotent_and_metadata_has_dbus_types() {
        let node = gio::DBusNodeInfo::for_xml(XML).unwrap();
        assert!(node.lookup_interface(PLAYER).is_some());
        let mut r = Radio::default();
        for method in ["Play", "Play", "Pause", "Pause"] {
            assert!(transport(&mut r, method));
        }
        assert!(r.paused());
        assert!(set(&mut r, "Volume", &0.42f64.to_variant()));
        assert_eq!(r.profile.volume, 42);
        assert!(!set(&mut r, "Volume", &f64::NAN.to_variant()));
        let mut t = r.profile.generate(&mut rand::rng());
        t.id = "a".repeat(32);
        r.current = Some(crate::player::Clip::new(t));
        let meta = metadata(&r);
        assert_eq!(meta.type_().as_str(), "a{sv}");
        let values = meta.get::<BTreeMap<String, Variant>>().unwrap();
        assert_eq!(values["mpris:trackid"].type_().as_str(), "o");
        assert_eq!(values["xesam:artist"].type_().as_str(), "as");
        assert!(transport(&mut r, "Stop"));
        assert!(!r.wants_track() && r.current.is_none());
    }
}
