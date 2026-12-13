use crate::meter::Meter;
use crate::music::{Profile, Track, Tune, Vocals};
use rodio::{OutputStreamBuilder, Source};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

pub const RATE: usize = 48000;
pub const CHANNELS: usize = 2;
const HZ: usize = RATE * CHANNELS;
pub type Shared = Arc<Mutex<Radio>>;

pub struct Clip {
    pub track: Track,
    pub pcm: Vec<f32>,
    pub done: bool,
    planned_seconds: Option<f32>,
    pos: usize,
}

impl Clip {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            pcm: Vec::new(),
            done: false,
            planned_seconds: None,
            pos: 0,
        }
    }

    pub fn set_plan(&mut self, seconds: f32) {
        if seconds > 0. && seconds <= 600. {
            self.planned_seconds = Some(seconds);
            if self.pcm.is_empty() {
                self.pcm.reserve((seconds.ceil() as usize + 2) * HZ);
            }
        }
    }

    pub fn duration(&self) -> Option<f32> {
        if self.done {
            Some(self.buffered())
        } else {
            self.planned_seconds
                .map(|seconds| seconds.max(self.buffered()))
        }
    }

    pub fn ready(&self) -> bool {
        self.pcm.len() >= HZ * 8 || self.done && !self.pcm.is_empty()
    }

    pub fn position(&self) -> f32 {
        self.pos as f32 / HZ as f32
    }

    pub fn buffered(&self) -> f32 {
        self.pcm.len() as f32 / HZ as f32
    }

    fn left(&self) -> usize {
        self.pcm.len().saturating_sub(self.pos)
    }
}

struct Fade {
    outgoing: Clip,
    length: usize,
    offset: usize,
}

// Idle is a cold launch. Paused still owns one slot for a prepared track.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Playback {
    #[default]
    Idle,
    Playing,
    Paused,
}

#[derive(Default)]
pub struct Radio {
    pub profile: Profile,
    pub meter: Meter,
    pub current: Option<Clip>,
    pub next: Option<Clip>,
    pub replay: Option<Track>,
    pub saving: HashSet<String>,
    playback: Playback,
    pub change: bool,
    pub epoch: u64,
    pub online: bool,
    pub phase: &'static str,
    pub error: String,
    pub audio_error: String,
    pub storage_error: bool,
    pub dirty: bool,
    pub closing: bool,
    fade: Option<Fade>,
    looping: bool,
    level: f32,
}

impl Radio {
    pub fn playing(&self) -> bool {
        self.playback == Playback::Playing
    }

    pub fn paused(&self) -> bool {
        self.playback == Playback::Paused
    }

    pub fn wants_track(&self) -> bool {
        self.playback != Playback::Idle && self.next.is_none() && !self.closing
    }

    pub fn can_prepare(&self, epoch: u64) -> bool {
        self.epoch == epoch && self.wants_track()
    }

    fn play(&mut self) {
        self.playback = Playback::Playing;
        self.audio_error.clear();
    }

    pub fn toggle(&mut self) {
        if self.playing() {
            self.playback = Playback::Paused;
            if self.change {
                self.clear_outgoing();
            }
        } else {
            self.play();
        }
    }

    // A silent station change has no outgoing audio to resume or crossfade.
    fn clear_outgoing(&mut self) {
        self.current = None;
        self.fade = None;
        self.looping = false;
        self.level = 0.;
    }

    pub fn select(&mut self, tune: Tune, start_if_idle: bool) -> Result<(), String> {
        if self.profile.tune != tune {
            self.tune(tune, None)?;
        }
        if start_if_idle && self.playback == Playback::Idle {
            self.play();
        }
        Ok(())
    }

    pub fn replay_track(&mut self, track: Track) -> Result<(), String> {
        self.tune(track.tune.clone(), Some(track))?;
        self.play();
        Ok(())
    }

    pub fn set_vocals(&mut self, vocals: Vocals) {
        if self.profile.vocals == vocals {
            return;
        }
        // Preserve the stream on air and explicit replays. Only discard an
        // incompatible auto-generated successor or an unfinished model request.
        if self.replay.is_none()
            && (matches!(self.phase, "lyrics" | "arranging" | "request" | "retry")
                && self.next.is_none()
                || self
                    .next
                    .as_ref()
                    .is_some_and(|c| !vocals.accepts(&c.track)))
        {
            self.next = None;
            self.epoch += 1;
            self.phase = "waiting";
            self.error.clear();
        }
        self.profile.vocals = vocals;
    }

    fn tune(&mut self, tune: Tune, replay: Option<Track>) -> Result<(), String> {
        if !tune.valid() {
            return Err("Неизвестная волна или настроение".into());
        }
        if self.paused() {
            self.clear_outgoing();
        }
        self.profile.tune = tune;
        self.dirty = true;
        self.epoch += 1;
        self.replay = replay;
        self.next = None;
        self.change = true;
        self.error.clear();
        self.phase = "waiting";
        Ok(())
    }

    pub fn skip(&mut self) {
        if self.current.is_none() {
            return;
        }
        if self.paused() {
            self.clear_outgoing();
        }
        self.change = true;
        self.play();
        if self.next.is_none() && self.replay.is_some() {
            self.epoch += 1;
            self.replay = None;
        }
    }

    pub fn clip_mut(&mut self, id: &str) -> Option<&mut Clip> {
        self.current
            .iter_mut()
            .chain(&mut self.next)
            .find(|c| c.track.id == id)
    }

    pub fn keep(&self, id: &str) -> bool {
        self.profile.find(id).is_some()
            || self.saving.contains(id)
            || self.next.as_ref().is_some_and(|t| t.track.id == id)
            || self.replay.as_ref().is_some_and(|t| t.id == id)
    }

    fn promote(&mut self, fade: usize) {
        let new = self.next.take().unwrap();
        self.profile.played(new.track.clone());
        self.dirty = true;
        self.change = false;
        self.looping = false;
        self.fade = self.current.replace(new).and_then(|old| {
            let length = fade.min(old.left());
            (length > 0).then_some(Fade {
                outgoing: old,
                length,
                offset: 0,
            })
        });
    }

    // Called in 10 ms stereo blocks by rodio, independent of the webview's frame rate.
    fn render(&mut self, block: &mut [f32]) {
        block.fill(0.0);
        if !self.playing() {
            self.meter.reset();
            return;
        }
        let fade = self.profile.fade as usize * HZ;
        let ready = self.next.as_ref().is_some_and(Clip::ready);
        let ending = self
            .current
            .as_ref()
            .is_some_and(|c| c.done && c.left() <= fade);
        if ready && (self.current.is_none() || self.change || ending || self.looping) {
            let n = if self.change { fade.min(HZ * 2) } else { fade };
            self.promote(n.min(self.next.as_ref().unwrap().pcm.len() / 4));
        }
        let Some(c) = self.current.as_mut() else {
            return;
        };
        let gain = (self.profile.volume as f32 / 100.0).powi(2);
        let overlap = (HZ * 2).min(c.pcm.len() / 4) / 2 * 2;
        for frame in block.as_chunks_mut::<2>().0 {
            // An unusually slow generation or an outage should never leave a gap.
            if c.left() < 2 {
                c.pos = overlap;
                self.looping = true;
            }
            let mut pair = [c.pcm[c.pos], c.pcm[c.pos + 1]];
            if let Some(f) = &mut self.fade {
                let x = f.offset as f32 / f.length as f32;
                for (ch, s) in pair.iter_mut().enumerate() {
                    *s = *s * x.sqrt() + f.outgoing.pcm[f.outgoing.pos + ch] * (1.0 - x).sqrt();
                }
                f.offset += 2;
                f.outgoing.pos += 2;
                if f.offset >= f.length {
                    self.fade = None;
                }
            } else if c.left() <= overlap && !ready {
                let offset = overlap - c.left();
                let x = offset as f32 / overlap as f32;
                for (ch, s) in pair.iter_mut().enumerate() {
                    *s = *s * (1.0 - x).sqrt() + c.pcm[offset + ch] * x.sqrt();
                }
            }
            *frame = pair;
            c.pos += 2;
        }
        // Analyze after crossfading and before the user's volume control.
        self.meter.process(block);
        for frame in block.as_chunks_mut::<2>().0 {
            self.level += (gain - self.level) * 0.005;
            for sample in frame {
                *sample = (*sample * self.level).clamp(-1., 1.);
            }
        }
    }
}

struct Stream {
    state: Shared,
    block: [f32; HZ / 100],
    index: usize,
}

impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.index == self.block.len() {
            self.state.lock().unwrap().render(&mut self.block);
            self.index = 0;
        }
        let v = self.block[self.index];
        self.index += 1;
        Some(v)
    }
}
impl Source for Stream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        CHANNELS as u16
    }
    fn sample_rate(&self) -> u32 {
        RATE as u32
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub fn audio_thread(state: Shared) {
    let mut output = None;
    loop {
        let (playing, closing) = {
            let r = state.lock().unwrap();
            (r.playing(), r.closing)
        };
        if closing {
            break;
        }
        if playing && output.is_none() {
            match OutputStreamBuilder::open_default_stream() {
                Ok(mut device) => {
                    device.log_on_drop(false);
                    device.mixer().add(Stream {
                        state: state.clone(),
                        block: [0.; HZ / 100],
                        index: HZ / 100,
                    });
                    output = Some(device);
                }
                Err(e) => {
                    let mut r = state.lock().unwrap();
                    r.audio_error = format!(
                        "Не удалось открыть аудиовыход. Проверьте устройство и нажмите Play. ({e})"
                    );
                    r.playback = Playback::Paused;
                }
            }
        } else if !playing {
            output = None;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip(id: &str, value: f32) -> Clip {
        let mut track = Profile::default().generate(&mut rand::rng());
        track.id = id.into();
        let mut clip = Clip::new(track);
        clip.pcm = vec![value; HZ * 5];
        clip.done = true;
        clip
    }

    #[test]
    fn changing_the_model_cancels_an_unsubmitted_arrangement() {
        let mut radio = Radio {
            current: Some(clip("on air", 0.5)),
            phase: "arranging",
            playback: Playback::Playing,
            ..Default::default()
        };
        radio.set_vocals(Vocals {
            model: "new model".into(),
            ..Default::default()
        });
        assert_eq!(radio.epoch, 1);
        assert_eq!(radio.phase, "waiting");
        assert!(radio.playing());
        assert_eq!(radio.current.unwrap().track.id, "on air");
    }

    #[test]
    fn vocal_change_preserves_current_and_requested_replays() {
        let mut radio = Radio {
            current: Some(clip("playing", 0.5)),
            next: Some(clip("queued", 0.3)),
            playback: Playback::Playing,
            ..Default::default()
        };
        let always = Vocals {
            mode: crate::music::VocalMode::Always,
            ..Default::default()
        };
        radio.set_vocals(always.clone());
        assert_eq!(radio.current.as_ref().unwrap().track.id, "playing");
        assert!(radio.playing() && radio.next.is_none());
        assert_eq!(radio.epoch, 1);
        radio.phase = "lyrics";
        radio.set_vocals(Vocals::default());
        assert_eq!(radio.epoch, 2);
        let replay = clip("saved", 0.1);
        radio.replay = Some(replay.track.clone());
        radio.next = Some(replay);
        radio.set_vocals(always);
        assert_eq!(radio.next.unwrap().track.id, "saved");
        assert_eq!(radio.epoch, 2);
    }

    #[test]
    fn duration_uses_the_plan_until_the_audio_is_complete() {
        let mut c = Clip::new(Profile::default().generate(&mut rand::rng()));
        assert_eq!(c.duration(), None);
        c.set_plan(0.);
        assert_eq!(c.duration(), None);
        c.set_plan(196.5);
        assert_eq!(c.duration(), Some(196.5));
        c.pcm.extend([0.; HZ / 10]);
        c.done = true;
        assert_eq!(c.duration(), Some(0.1));
    }

    #[test]
    fn pause_keeps_one_preparation_slot_even_before_the_first_audio() {
        let mut r = Radio::default();
        let mut tune = r.profile.tune.clone();
        tune.mood = "focus".into();
        r.select(tune.clone(), false).unwrap();
        assert!(!r.wants_track());
        r.select(tune.clone(), true).unwrap();
        let epoch = r.epoch;
        assert!(r.playing() && r.can_prepare(epoch));
        r.toggle();
        assert!(r.paused() && r.can_prepare(epoch));
        r.next = Some(clip("first", 0.25));
        r.select(tune, true).unwrap();
        let mut block = [1.; HZ / 100];
        r.render(&mut block);
        assert!(r.paused() && !r.wants_track());
        assert_eq!(r.epoch, epoch);
        assert!(block.iter().all(|&x| x == 0.));
        assert!(r.profile.history.is_empty());
        r.toggle();
        r.render(&mut block);
        assert_eq!(r.current.as_ref().unwrap().track.id, "first");
        r.toggle();
        assert!(r.can_prepare(epoch));
        r.next = Some(clip("second", -0.25));
        assert!(!r.wants_track());
        r.render(&mut block);
        assert_eq!(r.current.as_ref().unwrap().pos, block.len());
        assert_eq!(r.next.as_ref().unwrap().pos, 0);
        assert_eq!(r.profile.history.len(), 1);
    }

    #[test]
    fn silent_retune_never_plays_the_old_station_even_if_resumed_early() {
        for resume_early in [true, false] {
            let mut r = Radio {
                playback: Playback::Playing,
                current: Some(clip("old", 0.8)),
                next: Some(clip("stale", 0.4)),
                ..Default::default()
            };
            // Keep the five-second fixture outside the automatic crossfade.
            r.profile.fade = 1;
            let mut block = [0.; HZ / 100];
            r.render(&mut block);
            assert_eq!(r.current.as_ref().unwrap().track.id, "old");
            r.toggle();
            let old_epoch = r.epoch;
            let tune = Tune {
                wave: "edo".into(),
                mood: "dream".into(),
            };
            r.select(tune.clone(), true).unwrap();
            assert!(r.paused() && r.current.is_none() && r.next.is_none());
            assert!(!r.can_prepare(old_epoch) && r.can_prepare(r.epoch));
            if resume_early {
                r.toggle();
                r.render(&mut block);
                assert!(block.iter().all(|&x| x == 0.));
            }
            let mut fresh = clip("new", -0.5);
            fresh.track.tune = tune;
            r.next = Some(fresh);
            if !resume_early {
                r.render(&mut block);
                assert!(block.iter().all(|&x| x == 0.));
                assert!(r.profile.history.is_empty());
                r.toggle();
            }
            r.render(&mut block);
            assert!(block.iter().all(|&x| x < 0.));
            assert_eq!(r.current.as_ref().unwrap().track.id, "new");
            assert!(r.fade.is_none());
        }
    }

    #[test]
    fn pausing_a_live_switch_leaves_the_selected_track_queued() {
        let mut r = Radio {
            playback: Playback::Playing,
            current: Some(clip("old", 0.5)),
            ..Default::default()
        };
        r.select(
            Tune {
                wave: "disco".into(),
                mood: "dream".into(),
            },
            true,
        )
        .unwrap();
        let epoch = r.epoch;
        let mut block = [0.; HZ / 100];
        r.render(&mut block);
        assert!(block.iter().all(|&x| x > 0.));
        r.toggle();
        assert!(r.paused() && r.can_prepare(epoch));
        r.next = Some(clip("disco", -0.25));
        r.render(&mut block);
        assert!(block.iter().all(|&x| x == 0.));
        r.toggle();
        r.render(&mut block);
        assert!(block.iter().all(|&x| x < 0.));
    }

    #[test]
    fn advance_fade_and_pause() {
        let mut r = Radio {
            playback: Playback::Playing,
            next: Some(clip("a", 0.5)),
            ..Default::default()
        };
        r.profile.fade = 1;
        let mut block = [0.; HZ / 100];
        r.render(&mut block);
        r.next = Some(clip("b", -0.5));
        r.toggle();
        r.render(&mut block);
        assert!(block.iter().all(|&x| x == 0.));
        assert_eq!(r.current.as_ref().unwrap().pos, block.len());
        r.toggle();
        for _ in 0..400 {
            r.render(&mut block)
        }
        assert_eq!(r.current.as_ref().unwrap().track.id, "b");
        assert!(block[0] > 0.1);
        for _ in 0..100 {
            r.render(&mut block)
        }
        assert!(block[0] < -0.1);
        assert_eq!(r.profile.history.len(), 2);
    }

    #[test]
    fn no_silence_during_stall_and_tuning_drops_stale_queue() {
        let mut r = Radio {
            playback: Playback::Playing,
            current: Some(clip("a", 0.5)),
            next: Some(clip("b", 0.3)),
            ..Default::default()
        };
        r.tune(
            Tune {
                wave: "sea".into(),
                mood: "focus".into(),
            },
            None,
        )
        .unwrap();
        assert!(r.next.is_none());
        let mut block = [0.; HZ / 100];
        for _ in 0..1500 {
            r.render(&mut block);
            assert!(block.iter().all(|&x| x > 0.));
        }
        r.next = Some(clip("c", 0.4));
        r.render(&mut block);
        assert_eq!(r.current.unwrap().track.id, "c");
    }
}
