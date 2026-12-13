use rand::{prelude::IndexedRandom, Rng};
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
    name: String,
    bpm: i32,
    sound: String,
    instruments: Vec<String>,
    rhythms: Vec<String>,
    titles: Vec<String>,
    #[serde(default)]
    languages: Vec<String>,
}

#[derive(Deserialize)]
struct Mood {
    id: String,
    name: String,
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

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum VocalMode {
    Always,
    #[default]
    Never,
    Sometimes,
}

// A vocal track with no language restriction leaves the choice to the model.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Vocal {
    pub language: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Vocals {
    pub mode: VocalMode,
    // Empty means the smallest installed local text model.
    pub model: String,
}

impl Vocals {
    fn choose(&self, languages: &[String], rng: &mut impl Rng) -> Option<Vocal> {
        let sing = match self.mode {
            VocalMode::Never => false,
            VocalMode::Always => true,
            VocalMode::Sometimes => rng.random_ratio(1, 3),
        };
        sing.then(|| Vocal {
            language: languages.choose(rng).cloned(),
        })
    }

    pub fn accepts(&self, track: &Track) -> bool {
        match track.vocal {
            Some(_) => self.mode != VocalMode::Never,
            None => self.mode != VocalMode::Always,
        }
    }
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
    #[serde(deserialize_with = "read_title")]
    pub title: String,
    pub instrument: String,
    pub rhythm: String,
    pub bpm: i32,
    pub seed: u32,
    pub personal: bool,
    #[serde(default)]
    pub vocal: Option<Vocal>,
}

// Older tracks may have a Markdown title followed by a translation that
// stopped at the old llama.cpp character limit. Keep complete subtitles.
pub fn plain_title(raw: &str) -> String {
    let text = raw
        .replace(['*', '`'], "")
        .replace("__", "")
        .replace("~~", "");
    let mut title = text.trim();
    if title.starts_with('#') && title.trim_start_matches('#').starts_with(' ') {
        title = title.trim_start_matches('#').trim_start();
    }
    for (open, close) in [('(', ')'), ('（', '）')] {
        if let Some((name, suffix)) = title.rsplit_once(open) {
            if !name.trim().is_empty() && !suffix.contains(close) {
                title = name.trim_end();
            }
        }
    }
    title
        .trim_matches(['"', '«', '»', '“', '”', '_'])
        .trim()
        .to_owned()
}

// Only normalize display metadata. Owned.title must match ACE verbatim.
fn read_title<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(plain_title(&String::deserialize(deserializer)?))
}

impl Track {
    fn station(&self) -> (&Wave, &Mood) {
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
        (wave, mood)
    }

    pub fn lyric_setting(&self) -> (&str, &str) {
        let (wave, mood) = self.station();
        (&wave.name, &mood.name)
    }

    pub fn caption(&self) -> String {
        let (wave, mood) = self.station();
        let style = match &self.vocal {
            Some(song) => {
                let sound = wave.sound.replace("instrumental ensemble", "ensemble");
                let vocal = match &song.language {
                    None => "expressive lead vocals".to_owned(),
                    Some(lang) => format!("expressive lead vocals sung in {lang}"),
                };
                format!("Song with {vocal}, clear verses and a memorable chorus. {sound}")
            }
            None => format!("Instrumental, no vocals. {}", wave.sound),
        };
        format!("{style}. {}. Featured {}, {}, {} BPM. Evolving melodic arrangement with a smooth intro and outro.",
            mood.sound, self.instrument, self.rhythm, self.bpm)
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
    pub vocals: Vocals,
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
            vocals: Vocals::default(),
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
            title: titles
                .choose(rng)
                .copied()
                .or_else(|| wave.titles.choose(rng))
                .unwrap_or(&wave.name)
                .clone(),
            instrument: wave.instruments[choose(&instruments, rng.random())].clone(),
            rhythm: wave.rhythms[choose(&rhythms, rng.random())].clone(),
            bpm: (tempo / total).round() as i32 + rng.random_range(-6..=6),
            seed: rng.random_range(1..=i32::MAX as u32),
            vocal: self.vocals.choose(&wave.languages, rng),
            personal: total > 2.0 || instruments.iter().chain(&rhythms).any(|&w| w > 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{rngs::StdRng, SeedableRng};

    #[test]
    fn old_titles_are_cleaned_without_changing_ace_ownership() {
        let raw = "**Орбита Мечтателя** (Orbit of the Enn";
        let mut profile = Profile::default();
        let mut track = profile.generate(&mut rand::rng());
        track.title = raw.into();
        profile.played(track.clone());
        profile.likes.push(track);
        let mut data = serde_json::to_value(profile).unwrap();
        data["owned"] = serde_json::json!([{
            "id":"one","title":raw,"workspace":"radio","seed":1,"caption":"test"
        }]);
        let restored: Profile = serde_json::from_value(data).unwrap();
        assert_eq!(restored.history[0].title, "Орбита Мечтателя");
        assert_eq!(restored.likes[0].title, "Орбита Мечтателя");
        assert_eq!(restored.owned[0].title, raw);
        assert_eq!(plain_title("## __«На орбите»__"), "На орбите");
        assert_eq!(plain_title("`遠い空`（夜）"), "遠い空（夜）");
        assert_eq!(plain_title("**Side_A** (Mix #2)"), "Side_A (Mix #2)");
    }

    #[test]
    fn older_profiles_keep_instrumental_history() {
        let mut profile = Profile::default();
        let track = profile.generate(&mut rand::rng());
        profile.played(track.clone());
        let mut data = serde_json::to_value(profile).unwrap();
        data.as_object_mut().unwrap().remove("vocals");
        data["history"][0].as_object_mut().unwrap().remove("vocal");
        let restored: Profile = serde_json::from_value(data).unwrap();
        assert_eq!(restored.vocals.mode, VocalMode::Never);
        assert_eq!(restored.history[0], track);
    }

    #[test]
    fn singing_respects_modes_and_station() {
        let mut p = Profile::default();
        p.tune.wave = "china".into();
        let mut rng = StdRng::seed_from_u64(33);
        assert!(p.generate(&mut rng).caption().starts_with("Instrumental"));
        p.vocals.mode = VocalMode::Always;
        let song = p.generate(&mut rng);
        assert!(song.caption().contains("lead vocals"));
        assert!(!song.caption().contains("instrumental"));
        for wave in &CATALOG.waves {
            p.tune.wave.clone_from(&wave.id);
            for _ in 0..32 {
                let t = p.generate(&mut rng);
                match &t.vocal.as_ref().unwrap().language {
                    Some(lang) => {
                        assert!(wave.languages.contains(lang));
                        assert!(t.caption().contains(&format!("sung in {lang}")));
                    }
                    None => assert!(wave.languages.is_empty()),
                }
            }
        }
        let languages = ["Japanese".into(), "English".into(), "Italian".into()];
        let picked: std::collections::HashSet<_> = (0..100)
            .map(|_| {
                p.vocals
                    .choose(&languages, &mut rng)
                    .unwrap()
                    .language
                    .unwrap()
            })
            .collect();
        assert_eq!(picked.len(), languages.len());
        assert!(p.vocals.choose(&[], &mut rng).unwrap().language.is_none());
        p.vocals.mode = VocalMode::Sometimes;
        let count = (0..3000)
            .filter(|_| p.vocals.choose(&[], &mut rng).is_some())
            .count();
        assert!((900..1100).contains(&count));
    }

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
