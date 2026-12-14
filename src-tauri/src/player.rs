use crate::meter::Meter;
use crate::music::{Profile, Track, Tune, Vocals};
use rodio::{OutputStreamBuilder, Source};
use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

pub const MAX_QUEUE: u8 = 3;
pub const RATE: usize = 48000;
pub const CHANNELS: usize = 2;
const HZ: usize = RATE * CHANNELS;
pub type Shared = Arc<Mutex<Radio>>;

pub struct Clip {
    pub track: Track,
    pub pcm: Vec<f32>,
    pub done: bool,
    pub interrupted: bool,
    pub requested: bool,
    planned_seconds: Option<f32>,
    pos: usize,
}

impl Clip {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            pcm: Vec::new(),
            done: false,
            interrupted: false,
            requested: false,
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
        if self.interrupted {
            None
        } else if self.done {
            Some(self.buffered())
        } else {
            self.planned_seconds
                .map(|seconds| seconds.max(self.buffered()))
        }
    }

    pub fn ready(&self) -> bool {
        !self.interrupted && (self.pcm.len() >= HZ * 8 || self.done && !self.pcm.is_empty())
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

// Idle never schedules work. Pausing retains the queue and lets it finish filling.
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
    pub queue: VecDeque<Clip>,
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
    pub storage_notice: &'static str,
    pub read_only: bool,
    pub library_revision: u64,
    pub generation_speed: Option<f32>,
    pub language: crate::Language,
    pub mpris: bool,
    sleep: Option<(Instant, u16)>,
    pub dirty: bool,
    pub closing: bool,
    fade: Option<Fade>,
    looping: bool,
    level: f32,
}

impl Radio {
    pub fn timer(&self) -> (u16, u64) {
        self.sleep.map_or((0, 0), |(end, minutes)| {
            (
                minutes,
                end.saturating_duration_since(Instant::now())
                    .as_millis()
                    .div_ceil(1000) as u64,
            )
        })
    }

    pub fn set_timer(&mut self, minutes: u16) -> Result<(), String> {
        if minutes > 120 {
            return Err("@invalidTimer".into());
        }
        self.sleep = (minutes > 0).then(|| {
            (
                Instant::now() + Duration::from_secs(u64::from(minutes) * 60),
                minutes,
            )
        });
        Ok(())
    }

    fn check_timer(&mut self, now: Instant) {
        if self.sleep.is_some_and(|(end, _)| now >= end) {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        self.sleep = None;
        self.epoch += 1;
        self.playback = Playback::Idle;
        self.clear_outgoing();
        self.queue.clear();
        self.replay = None;
        self.change = false;
        self.phase = "";
        self.error.clear();
        self.audio_error.clear();
        self.meter.reset();
    }

    pub fn playing(&self) -> bool {
        self.playback == Playback::Playing
    }

    pub fn paused(&self) -> bool {
        self.playback == Playback::Paused
    }

    pub fn wants_track(&self) -> bool {
        self.playback != Playback::Idle
            && self.queue.len() < usize::from(self.profile.queue_depth)
            && !self.closing
    }

    pub fn set_queue_depth(&mut self, depth: u8) {
        let depth = depth.clamp(1, MAX_QUEUE);
        let limit = usize::from(depth);
        if depth < self.profile.queue_depth && self.queue.len() >= limit {
            // The single producer may be writing the tail, or still preparing its prompt.
            // A shallower queue must never interrupt the stream already on air.
            let discard_job =
                self.queue.len() > limit && self.queue.back().is_some_and(|c| !c.done);
            let preparing = matches!(self.phase, "lyrics" | "arranging" | "request");
            self.queue.truncate(limit);
            if discard_job || preparing {
                self.epoch += 1;
                self.phase = "ready";
                self.error.clear();
            }
        }
        self.profile.queue_depth = depth;
        self.dirty = true;
    }

    pub fn upcoming(&self) -> impl Iterator<Item = &Track> {
        self.queue.iter().rev().map(|c| &c.track)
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
        // Keep the current clip, explicit replays and compatible prepared tracks.
        if self.replay.is_none() {
            let preparing = matches!(self.phase, "lyrics" | "arranging" | "request" | "retry");
            let mut cancel = preparing;
            self.queue.retain(|c| {
                let keep = c.requested || vocals.accepts(&c.track);
                cancel |= !keep && !c.done;
                keep
            });
            if cancel {
                self.epoch += 1;
                self.phase = "waiting";
                self.error.clear();
            }
        }
        self.profile.vocals = vocals;
    }

    fn tune(&mut self, tune: Tune, replay: Option<Track>) -> Result<(), String> {
        if !tune.valid() {
            return Err("@invalidTune".into());
        }
        if self.paused() {
            self.clear_outgoing();
        }
        self.profile.tune = tune;
        self.dirty = true;
        self.epoch += 1;
        self.replay = replay;
        self.queue.clear();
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
        if self.queue.is_empty() && self.replay.is_some() {
            self.epoch += 1;
            self.replay = None;
        }
    }

    pub fn clip_mut(&mut self, id: &str) -> Option<&mut Clip> {
        self.current
            .iter_mut()
            .chain(&mut self.queue)
            .find(|c| c.track.id == id)
    }

    pub fn finish_stream(&mut self, id: &str, complete: bool) {
        // A clip already on air may keep playing its buffer until a successor arrives.
        if let Some(c) = self.current.as_mut().filter(|c| c.track.id == id) {
            c.done = complete;
            c.interrupted = !complete;
        } else if let Some(index) = self.queue.iter().position(|c| c.track.id == id) {
            if complete && !self.queue[index].pcm.is_empty() {
                self.queue[index].done = true;
            } else {
                self.queue.remove(index);
            }
        }
    }

    pub fn keep(&self, id: &str) -> bool {
        self.profile.find(id).is_some()
            || self.saving.contains(id)
            || self.queue.iter().any(|t| t.track.id == id)
            || self.replay.as_ref().is_some_and(|t| t.id == id)
    }

    fn promote(&mut self, fade: usize) {
        let new = self.queue.pop_front().unwrap();
        self.profile.played(new.track.clone());
        self.library_revision += 1;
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
        let ready = self.queue.front().is_some_and(Clip::ready);
        let ending = self
            .current
            .as_ref()
            .is_some_and(|c| (c.done || c.interrupted) && c.left() <= fade);
        if ready && (self.current.is_none() || self.change || ending || self.looping) {
            let n = if self.change { fade.min(HZ * 2) } else { fade };
            self.promote(n.min(self.queue.front().unwrap().pcm.len() / 4));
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
            let mut r = state.lock().unwrap();
            r.check_timer(Instant::now());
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
                    if r.playing() {
                        r.audio_error = format!("@audioDevice ({e})");
                        r.playback = Playback::Paused;
                    }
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
    fn queue_depth_excludes_the_current_track_and_skip_promotes_in_order() {
        let mut r = Radio::default();
        assert_eq!(r.profile.queue_depth, 1);
        r.set_queue_depth(255);
        assert_eq!(r.profile.queue_depth, MAX_QUEUE);
        assert!(!r.wants_track());
        r.toggle();
        r.profile.fade = 1;
        r.current = Some(clip("on air", 0.1));
        for id in ["b", "c", "d"] {
            assert!(r.can_prepare(r.epoch));
            r.queue.push_back(clip(id, 0.25));
            assert!(r.keep(id));
        }
        assert!(!r.wants_track());
        assert!(r.profile.history.is_empty());
        r.toggle();
        assert!(r.paused() && !r.wants_track());
        r.toggle();
        for id in ["b", "c", "d"] {
            r.skip();
            r.render(&mut [0.; HZ / 100]);
            assert_eq!(r.current.as_ref().unwrap().track.id, id);
            assert_eq!(r.profile.history[0].id, id);
            assert!(r.wants_track());
        }
        assert_eq!(r.library_revision, 3);
        assert!(r.queue.is_empty());
    }

    #[test]
    fn reducing_depth_cancels_only_excess_work_and_tuning_clears_the_queue() {
        let mut r = Radio::default();
        r.set_queue_depth(3);
        r.toggle();
        r.current = Some(clip("live", 0.1));
        r.queue.push_back(clip("first", 0.25));
        r.queue.push_back(clip("second", 0.25));
        let mut partial = clip("in progress", 0.2);
        partial.done = false;
        r.queue.push_back(partial);
        let epoch = r.epoch;
        r.set_queue_depth(2);
        assert_ne!(r.epoch, epoch);
        assert!(!r.can_prepare(epoch));
        assert!(r.clip_mut("in progress").is_none());
        assert!(!r.keep("in progress") && r.keep("second"));
        r.finish_stream("in progress", false);
        assert_eq!(r.queue.len(), 2);
        r.set_queue_depth(0);
        assert_eq!(r.profile.queue_depth, 1);
        assert_eq!(r.queue.front().unwrap().track.id, "first");
        assert!(!r.wants_track());
        r.set_queue_depth(3);
        assert!(r.wants_track());
        r.queue.push_back(clip("new", 0.25));
        r.select(
            Tune {
                wave: "edo".into(),
                mood: "dream".into(),
            },
            true,
        )
        .unwrap();
        assert!(r.queue.is_empty() && r.wants_track());
        assert_eq!(r.current.unwrap().track.id, "live");
    }

    #[test]
    fn queued_titles_guide_generation_without_entering_history() {
        let mut r = Radio::default();
        let mut rng = rand::rng();
        for _ in 0..3 {
            let track = r.profile.generate_next(&mut rng, r.upcoming());
            assert!(r.upcoming().all(|other| other.title != track.title));
            r.queue.push_back(Clip::new(track));
        }
        assert!(r.profile.history.is_empty());
    }

    #[test]
    fn shrinking_queue_cancels_a_prompt_but_keeps_a_partial_first_track() {
        let mut r = Radio::default();
        r.set_queue_depth(3);
        r.toggle();
        r.queue.push_back(clip("first", 0.2));
        r.phase = "arranging";
        let old = r.epoch;
        r.set_queue_depth(1);
        assert_ne!(r.epoch, old);
        assert!(!r.wants_track());
        r.set_queue_depth(3);
        let epoch = r.epoch;
        r.phase = "generating";
        r.queue.front_mut().unwrap().done = false;
        r.set_queue_depth(1);
        assert_eq!(r.epoch, epoch);
        r.finish_stream("first", true);
        assert!(r.queue.front().unwrap().ready());
    }

    #[test]
    fn a_failed_tail_leaves_earlier_tracks_and_replay_intact() {
        let mut r = Radio::default();
        r.set_queue_depth(3);
        r.toggle();
        let mut replay = clip("replay", 0.2);
        replay.requested = true;
        r.queue.push_back(replay);
        r.queue.push_back(clip("second", 0.5));
        r.queue.push_back(clip("third", 0.4));
        r.finish_stream("third", false);
        assert_eq!(r.queue.len(), 2);
        assert!(r.wants_track());
        r.set_vocals(Vocals {
            mode: crate::music::VocalMode::Always,
            ..Default::default()
        });
        assert_eq!(r.queue.len(), 1);
        assert_eq!(r.queue[0].track.id, "replay");
        r.stop();
        assert!(r.queue.is_empty() && !r.wants_track());
    }

    #[test]
    fn sleep_timer_can_be_replaced_cancelled_and_expire_on_pause() {
        let mut r = Radio::default();
        r.toggle();
        assert!(r.set_timer(121).is_err());
        r.set_timer(5).unwrap();
        r.set_timer(0).unwrap();
        r.check_timer(Instant::now() + Duration::from_secs(400));
        assert!(r.playing());
        r.set_timer(15).unwrap();
        r.set_timer(1).unwrap();
        assert_eq!(r.timer().0, 1);
        r.current = Some(clip("now", 0.2));
        r.queue.push_back(clip("queued", 0.2));
        r.toggle();
        let epoch = r.epoch;
        r.check_timer(Instant::now() + Duration::from_secs(61));
        assert!(!r.paused() && !r.playing() && !r.wants_track());
        assert!(r.queue.is_empty() && r.current.is_none() && r.epoch != epoch);
        assert_eq!(r.timer(), (0, 0));
        r.toggle();
        assert!(r.wants_track());
    }

    #[test]
    fn a_failed_buffer_is_never_promoted_as_a_short_recording() {
        let mut r = Radio::default();
        r.toggle();
        let mut partial = clip("failed", 0.4);
        partial.pcm.truncate(HZ);
        partial.done = false;
        r.queue.push_back(partial);
        r.finish_stream("failed", false);
        assert!(r.queue.is_empty() && r.wants_track());
        r.current = Some(clip("live", 0.5));
        r.finish_stream("live", false);
        assert_eq!(r.current.as_ref().unwrap().duration(), None);
        r.queue.push_back(clip("ok", 0.4));
        r.render(&mut [0.; HZ / 100]);
        assert_eq!(r.current.unwrap().track.id, "ok");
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
            queue: VecDeque::from([clip("queued", 0.3)]),
            playback: Playback::Playing,
            ..Default::default()
        };
        let always = Vocals {
            mode: crate::music::VocalMode::Always,
            ..Default::default()
        };
        radio.set_vocals(always.clone());
        assert_eq!(radio.current.as_ref().unwrap().track.id, "playing");
        assert!(radio.playing() && radio.queue.is_empty());
        // The discarded successor was already complete, so nothing needed cancellation.
        assert_eq!(radio.epoch, 0);
        radio.phase = "lyrics";
        radio.set_vocals(Vocals::default());
        assert_eq!(radio.epoch, 1);
        let replay = clip("saved", 0.1);
        radio.replay = Some(replay.track.clone());
        radio.queue.push_back(replay);
        radio.set_vocals(always);
        assert_eq!(radio.queue.front().unwrap().track.id, "saved");
        assert_eq!(radio.epoch, 1);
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
        r.queue.push_back(clip("first", 0.25));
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
        r.queue.push_back(clip("second", -0.25));
        assert!(!r.wants_track());
        r.render(&mut block);
        assert_eq!(r.current.as_ref().unwrap().pos, block.len());
        assert_eq!(r.queue.front().unwrap().pos, 0);
        assert_eq!(r.profile.history.len(), 1);
    }

    #[test]
    fn silent_retune_never_plays_the_old_station_even_if_resumed_early() {
        for resume_early in [true, false] {
            let mut r = Radio {
                playback: Playback::Playing,
                current: Some(clip("old", 0.8)),
                queue: VecDeque::from([clip("stale", 0.4)]),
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
            assert!(r.paused() && r.current.is_none() && r.queue.is_empty());
            assert!(!r.can_prepare(old_epoch) && r.can_prepare(r.epoch));
            if resume_early {
                r.toggle();
                r.render(&mut block);
                assert!(block.iter().all(|&x| x == 0.));
            }
            let mut fresh = clip("new", -0.5);
            fresh.track.tune = tune;
            r.queue.push_back(fresh);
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
        r.queue.push_back(clip("disco", -0.25));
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
            queue: VecDeque::from([clip("a", 0.5)]),
            ..Default::default()
        };
        r.profile.fade = 1;
        let mut block = [0.; HZ / 100];
        r.render(&mut block);
        r.queue.push_back(clip("b", -0.5));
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
            queue: VecDeque::from([clip("b", 0.3)]),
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
        assert!(r.queue.is_empty());
        let mut block = [0.; HZ / 100];
        for _ in 0..1500 {
            r.render(&mut block);
            assert!(block.iter().all(|&x| x > 0.));
        }
        r.queue.push_back(clip("c", 0.4));
        r.render(&mut block);
        assert_eq!(r.current.unwrap().track.id, "c");
    }
}
