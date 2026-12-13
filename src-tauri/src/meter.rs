//! Meter the actual stereo mix in 10 ms blocks. No allocations or IPC on the audio thread.
use crate::player::RATE;
use serde::Serialize;

const BANDS: usize = 25;

#[derive(Clone, Copy, Default, Serialize)]
pub struct Levels {
    bands: [u8; BANDS],
    beat: u8,
}

// Third-octave bandpass filters. Keep the stereo channels separate so opposite
// phases cannot cancel each other out in the visualizer.
struct Band {
    b: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
    weight: f32,
    envelope: f32,
}

impl Band {
    fn new(index: usize) -> Self {
        let hz = 50. * 2_f32.powf(index as f32 / 3.);
        let omega = std::f32::consts::TAU * hz / RATE as f32;
        let alpha = omega.sin() / (2. * 4.3);
        Self {
            b: alpha / (1. + alpha),
            a1: -2. * omega.cos() / (1. + alpha),
            a2: (1. - alpha) / (1. + alpha),
            z1: [0.; 2],
            z2: [0.; 2],
            weight: 8. * 2_f32.powf(index as f32 / 11.),
            envelope: 0.,
        }
    }

    fn measure(&mut self, stereo: &[f32]) -> f32 {
        let mut power = 0.;
        for &[l, r] in stereo.as_chunks::<2>().0 {
            for (ch, sample) in [l, r].into_iter().enumerate() {
                let x = sample * self.b;
                let y = x + self.z1[ch];
                self.z1[ch] = self.z2[ch] - self.a1 * y;
                self.z2[ch] = -x - self.a2 * y;
                power += y * y;
            }
        }
        let rms = (power / stereo.len() as f32).sqrt() * self.weight;
        let rise = (rms - self.envelope).max(0.);
        self.envelope = rms.max(self.envelope * 0.83);
        rise
    }
}

pub struct Meter {
    filters: [Band; BANDS],
    levels: Levels,
    mean_rise: f32,
    cooldown: u8,
    active_blocks: u8,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            filters: std::array::from_fn(Band::new),
            levels: Levels::default(),
            mean_rise: 0.,
            cooldown: 0,
            active_blocks: 0,
        }
    }
}

impl Meter {
    pub fn read(&mut self) -> Levels {
        // Let analysis expire if the window is hidden or animation is disabled.
        self.active_blocks = 50;
        self.levels
    }

    pub fn reset(&mut self) {
        if self.active_blocks > 0 {
            *self = Self::default();
        }
    }

    pub fn process(&mut self, stereo: &[f32]) {
        if self.active_blocks == 0 {
            return;
        }
        if self.active_blocks == 1 {
            self.reset();
            return;
        }
        self.active_blocks -= 1;
        let mut rise = 0.;
        for (i, filter) in self.filters.iter_mut().enumerate() {
            let change = filter.measure(stereo);
            rise += change * if i < 6 { 1.0 } else { 0.25 };
            self.levels.bands[i] = (filter.envelope.sqrt() * 255.) as u8;
        }

        // Positive spectral changes emphasize drum attacks over sustained notes.
        // Adapt to the local dynamics, leaving a short gap between pulses.
        let threshold = self.mean_rise * 2.8 + 0.065;
        if self.cooldown == 0 && rise > threshold {
            self.levels.beat = (130. + (rise - threshold) * 220.) as u8;
            self.cooldown = 18;
        } else {
            self.cooldown = self.cooldown.saturating_sub(1);
            self.levels.beat = (self.levels.beat as f32 * 0.92) as u8;
        }
        self.mean_rise += 0.035 * (rise - self.mean_rise);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32) -> Vec<f32> {
        (0..RATE / 100)
            .flat_map(|n| {
                let sample = 0.1 * (std::f32::consts::TAU * hz * n as f32 / RATE as f32).sin();
                [sample, -sample]
            })
            .collect()
    }

    #[test]
    fn spectrum_follows_stereo_frequencies() {
        for (hz, index) in [(100., 3), (1600., 15), (6400., 21)] {
            let mut meter = Meter::default();
            let samples = tone(hz);
            for _ in 0..20 {
                meter.read();
                meter.process(&samples);
            }
            let bands = meter.read().bands;
            assert!(bands[index] > 100);
            assert!(bands[index] > bands[(index + 9) % BANDS] * 2);
        }
    }

    #[test]
    fn pulse_on_attacks_but_not_sustained_notes_or_silence() {
        let mut meter = Meter::default();
        let kick = tone(100.);
        let quiet = vec![0.; kick.len()];
        meter.read();
        for _ in 0..3 {
            meter.process(&quiet);
            assert_eq!(meter.read().beat, 0);
            for _ in 0..4 {
                meter.process(&kick);
            }
            assert!(meter.read().beat > 100);
            for _ in 0..40 {
                meter.process(&kick);
                meter.read();
            }
            assert_eq!(meter.read().beat, 0);
            for _ in 0..45 {
                meter.process(&quiet);
                meter.read();
            }
            assert!(meter.read().bands.iter().all(|&v| v < 8));
        }
    }

    #[test]
    fn no_processing_without_a_visible_subscriber() {
        let mut meter = Meter::default();
        let samples = tone(100.);
        meter.process(&samples);
        assert_eq!(meter.read().bands, [0; BANDS]);
        for _ in 0..60 {
            meter.process(&samples);
        }
        assert_eq!(meter.read().bands, [0; BANDS]);
    }
}
