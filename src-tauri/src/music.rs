use rand::Rng;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Catalog {
    waves: Vec<Wave>,
    moods: Vec<Mood>,
}

#[derive(Deserialize)]
struct Wave {
    id: String,
    bpm: i32,
    sound: String,
    instruments: Vec<String>,
    rhythms: Vec<String>,
    titles: Vec<String>,
}

#[derive(Deserialize)]
struct Mood {
    id: String,
    offset: i32,
    sound: String,
}

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../src/catalog.json")).expect("invalid music catalog")
});

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Tune {
    pub wave: String,
    pub mood: String,
}

impl Tune {
    pub fn valid(&self) -> bool {
        CATALOG.waves.iter().any(|w| w.id == self.wave)
            && CATALOG.moods.iter().any(|m| m.id == self.mood)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Track {
    pub id: String,
    pub tune: Tune,
    pub title: String,
    pub instrument: String,
    pub rhythm: String,
    pub bpm: i32,
    pub seed: u32,
    pub personal: bool,
}

impl Track {
    pub fn caption(&self) -> String {
        let wave = CATALOG
            .waves
            .iter()
            .find(|w| w.id == self.tune.wave)
            .unwrap();
        let mood = CATALOG
            .moods
            .iter()
            .find(|m| m.id == self.tune.mood)
            .unwrap();
        format!(
            "Instrumental, no vocals. {}. {}. Featured {}, {}, {} BPM. Evolving melodic arrangement with a smooth intro and outro.",
            wave.sound, mood.sound, self.instrument, self.rhythm, self.bpm
        )
    }
}

// Only IDs returned by this app's own generation requests enter this list.
#[derive(Serialize, Deserialize, Clone)]
pub struct Owned {
    pub id: String,
    pub workspace: String,
    #[serde(default)]
    pub title: String,
    pub seed: u32,
    pub caption: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Profile {
    pub tune: Tune,
    pub personal: bool,
    pub volume: u8,
    pub animations: Option<bool>,
    pub covers: Option<bool>,
    pub fade: u8,
    pub likes: Vec<Track>,
    pub history: Vec<Track>,
    pub owned: Vec<Owned>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            tune: Tune {
                wave: "city".into(),
                mood: "dream".into(),
            },
            personal: true,
            volume: 65,
            animations: None,
            covers: None,
            fade: 5,
            likes: vec![],
            history: vec![],
            owned: vec![],
        }
    }
}

impl Profile {
    pub fn played(&mut self, track: Track) {
        self.history.retain(|t| t.id != track.id);
        self.history.insert(0, track);
        self.history.truncate(12);
    }

    pub fn find(&self, id: &str) -> Option<&Track> {
        self.history.iter().chain(&self.likes).find(|t| t.id == id)
    }

    pub fn like(&mut self, id: &str) -> Result<(), String> {
        if let Some(i) = self.likes.iter().position(|t| t.id == id) {
            self.likes.remove(i);
        } else {
            let t = self.find(id).ok_or("Трек не найден")?.clone();
            self.likes.insert(0, t);
        }
        Ok(())
    }

    pub fn generate(&self, rng: &mut impl Rng) -> Track {
        let wave = CATALOG
            .waves
            .iter()
            .find(|w| w.id == self.tune.wave)
            .unwrap();
        let mood = CATALOG
            .moods
            .iter()
            .find(|m| m.id == self.tune.mood)
            .unwrap();
        let mut instruments = vec![1.0; wave.instruments.len()];
        let mut rhythms = vec![1.0; wave.rhythms.len()];
        let base = wave.bpm + mood.offset;
        let mut tempo = base as f64 * 2.0;
        let mut total = 2.0;

        // Recency weighting and a nonzero prior keep the station exploratory.
        if self.personal {
            for (i, t) in self.likes.iter().take(80).enumerate() {
                let same_wave = t.tune.wave == self.tune.wave;
                let same_mood = t.tune.mood == self.tune.mood;
                let weight = (if same_wave { 3.0 } else { 0.35 })
                    * (if same_mood { 1.5 } else { 1.0 })
                    * 0.96_f64.powi(i as i32);
                if let Some(n) = wave.instruments.iter().position(|v| v == &t.instrument) {
                    instruments[n] += weight;
                }
                if let Some(n) = wave.rhythms.iter().position(|v| v == &t.rhythm) {
                    rhythms[n] += weight;
                }
                if same_mood || same_wave {
                    tempo += t.bpm.clamp(base - 8, base + 8) as f64 * weight;
                    total += weight;
                }
            }
        }
        let choose = |weights: &[f64], fraction: f64| {
            let mut target = weights.iter().sum::<f64>() * fraction;
            weights
                .iter()
                .position(|w| {
                    target -= w;
                    target < 0.0
                })
                .unwrap_or(0)
        };
        let titles: Vec<_> = wave
            .titles
            .iter()
            .filter(|s| !self.history.iter().take(4).any(|t| &t.title == *s))
            .collect();
        Track {
            id: String::new(),
            tune: self.tune.clone(),
            title: titles[rng.random_range(0..titles.len())].clone(),
            instrument: wave.instruments[choose(&instruments, rng.random())].clone(),
            rhythm: wave.rhythms[choose(&rhythms, rng.random())].clone(),
            bpm: (tempo / total).round() as i32 + rng.random_range(-6..=6),
            seed: rng.random_range(1..=i32::MAX as u32),
            personal: total > 2.0 || instruments.iter().chain(&rhythms).any(|&w| w > 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn likes_reweight_and_unlike_restores_baseline() {
        let mut p = Profile::default();
        let mut rng = StdRng::seed_from_u64(73);
        let mut favourite = p.generate(&mut rng);
        favourite.id = "mine".into();
        p.played(favourite.clone());
        let samples = |p: &Profile| {
            let mut rng = StdRng::seed_from_u64(7);
            (0..500).map(|_| p.generate(&mut rng)).collect::<Vec<_>>()
        };
        let count = |v: &[Track]| {
            v.iter()
                .filter(|t| t.instrument == favourite.instrument)
                .count()
        };
        let orig = samples(&p);
        p.like("mine").unwrap();
        let adapted = samples(&p);
        assert!(count(&adapted) > count(&orig) * 2);
        assert!(count(&adapted) < 490);
        assert!(adapted.iter().all(|v| v.personal));
        p.personal = false;
        assert_eq!(samples(&p), orig);
        p.personal = true;
        p.like("mine").unwrap();
        assert_eq!(samples(&p), orig);
    }

    #[test]
    fn all_station_mood_pairs_affect_the_actual_caption() {
        let mut p = Profile::default();
        for wave in &CATALOG.waves {
            for mood in &CATALOG.moods {
                p.tune = Tune {
                    wave: wave.id.clone(),
                    mood: mood.id.clone(),
                };
                let t = p.generate(&mut rand::rng());
                assert!(t.caption().contains(&wave.sound));
                assert!(t.caption().contains(&mood.sound));
                assert!((t.bpm - wave.bpm - mood.offset).abs() <= 6);
            }
        }
    }
}
