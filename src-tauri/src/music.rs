use crate::Language;
use rand::{prelude::IndexedRandom, Rng};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Catalog {
    waves: Vec<Wave>,
    moods: Vec<Mood>,
}

#[derive(Deserialize)]
struct Tone {
    #[serde(default, rename = "atmosphere")]
    ru: String,
    #[serde(default, rename = "atmosphereEn")]
    en: String,
}

impl Tone {
    fn description(&self, language: Option<&str>) -> &str {
        if language == Some("Russian") || self.en.trim().is_empty() {
            self.ru.trim()
        } else {
            self.en.trim()
        }
    }
}

#[derive(Deserialize)]
struct Wave {
    id: String,
    #[serde(rename = "nameEn")]
    name_en: String,
    name: String,
    #[serde(flatten)]
    tone: Tone,
    bpm: i32,
    sound: String,
    instruments: Vec<String>,
    rhythms: Vec<String>,
    titles: Vec<String>,
    #[serde(default, rename = "titlesEn")]
    titles_en: Vec<String>,
    #[serde(default)]
    languages: Vec<String>,
}

#[derive(Deserialize)]
struct Mood {
    id: String,
    name: String,
    #[serde(flatten)]
    tone: Tone,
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
    pub fn station_name(&self, language: Language) -> &str {
        CATALOG
            .waves
            .iter()
            .find(|w| w.id == self.tune.wave)
            .map_or("Endless Radio", |w| {
                if language == Language::En {
                    &w.name_en
                } else {
                    &w.name
                }
            })
    }

    pub fn display_title(&self, language: Language) -> &str {
        if language == Language::Ru || self.vocal.is_some() {
            return &self.title;
        }
        // Older profiles can refer to tracks that have left the catalog.
        CATALOG
            .waves
            .iter()
            .find(|w| w.id == self.tune.wave)
            .and_then(|w| {
                let index = w.titles.iter().position(|title| title == &self.title)?;
                w.titles_en.get(index)
            })
            .unwrap_or(&self.title)
    }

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

    pub fn lyric_setting(&self, language: Option<&str>) -> String {
        let (wave, mood) = self.station();
        let feeling = match mood.tone.description(language) {
            "" => mood.sound.split(',').next().unwrap_or_default(),
            tone => tone,
        };
        [feeling, wave.tone.description(language)]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn mood_terms(&self, language: Option<&str>) -> [&str; 2] {
        let (_, mood) = self.station();
        [&mood.name, mood.tone.description(language)]
    }

    fn voice(&self) -> String {
        match &self.vocal {
            None => "Instrumental, no vocals".to_owned(),
            Some(v) => match &v.language {
                Some(language) => format!("Vocals sung in {language}"),
                None => "Lead vocals".to_owned(),
            },
        }
    }

    fn sound(&self) -> String {
        let (wave, _) = self.station();
        if self.vocal.is_some() {
            wave.sound.replace("instrumental ensemble", "ensemble")
        } else {
            wave.sound.clone()
        }
    }

    // Keep the station's opening style tag, language and tempo even when the
    // model focuses entirely on a particular instrument or production detail.
    pub fn caption(&self, arrangement: &str) -> String {
        let sound = self.sound();
        let style = sound.split(',').next().unwrap_or_default().trim();
        let mut caption = arrangement.trim_end_matches(['.', ',', ' ']).to_owned();
        if !caption.to_lowercase().contains(&style.to_lowercase()) {
            caption.push_str(". ");
            caption.push_str(style);
        }
        if !caption.to_ascii_lowercase().contains("bpm") {
            caption.push_str(&format!(". {} BPM", self.bpm));
        }
        format!("{caption}. {}.", self.voice())
    }

    pub fn fallback_caption(&self) -> String {
        let (_, mood) = self.station();
        self.caption(&format!(
            "{}. {}. Featured {}, {}",
            self.sound(),
            mood.sound,
            self.instrument,
            self.rhythm
        ))
    }

    pub fn music_prompt(&self, context: &str) -> String {
        let (_, mood) = self.station();
        let voice = if self.vocal.is_some() {
            "Give the singer a distinctive timbre and phrasing that fit this track."
        } else {
            "Describe instruments only. Leave out voices, singing and choirs."
        };
        format!(
            "Write one original English music production caption for an audio generator.\n\
             Station sound: {}\nMood: {}\nFeature {} with {}. {}. {} BPM.\n{}\
             Open with a distinctive musical detail. Keep the genre and mood clear. Invent a new hook, \
             describe how the parts interact and how the arrangement changes. {voice} \
             Use 45 to 75 words of concrete musical description. No lyrics, titles, artist names, \
             headings, instructions, durations, language names or BPM. Return JSON with one string field caption.",
            self.sound(), mood.sound, self.instrument, self.rhythm, self.voice(), self.bpm, context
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
    pub vocals: Vocals,
    pub personal: bool,
    pub volume: u8,
    pub animations: Option<bool>,
    pub covers: Option<bool>,
    pub fade: u8,
    pub queue_depth: u8,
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
            queue_depth: 1,
            likes: vec![],
            history: vec![],
            owned: vec![],
        }
    }
}

impl Profile {
    // Use the actual caption sent to ACE without the app's language and tempo tags.
    fn arrangement(&self, track: &Track) -> Option<&str> {
        let music = self
            .owned
            .iter()
            .find(|song| !track.id.is_empty() && song.id == track.id)?
            .caption
            .strip_suffix(&format!(" {}.", track.voice()))?;
        Some(
            music
                .strip_suffix(&format!(" {} BPM.", track.bpm))
                .unwrap_or(music),
        )
    }

    pub fn music_context<'a>(
        &'a self,
        track: &Track,
        upcoming: impl Iterator<Item = &'a Track>,
    ) -> (String, bool) {
        let mut context = self.music_preferences(track);
        let personal = !context.is_empty();
        if let Some(last) = upcoming
            .chain(&self.history)
            .filter(|t| {
                t.tune.wave == track.tune.wave && t.vocal.is_some() == track.vocal.is_some()
            })
            .find_map(|t| self.arrangement(t))
        {
            context.push_str("For contrast, change the opening, hook, phrasing and timbre from this previous arrangement: ");
            context.extend(last.chars().take(480));
            context.push('\n');
        }
        (context, personal)
    }

    // Keep examples short and local. A favourite from another station can
    // suggest a groove, but should not transplant that station's whole sound.
    fn music_preferences(&self, track: &Track) -> String {
        if !self.personal || self.likes.is_empty() {
            return String::new();
        }
        let mut likes: Vec<_> = self.likes.iter().take(80).collect();
        // Stable sort keeps recent favourites first within each group.
        likes.sort_by_key(|t| {
            (
                t.tune.wave != track.tune.wave,
                t.tune.mood != track.tune.mood,
            )
        });
        let mut hints = String::from(
            "Listener favourites, strongest first. Borrow a compatible detail without copying. \
             The station and mood above take priority.\n",
        );
        for liked in likes.into_iter().take(3) {
            hints.push_str(&format!(
                "- {}, {}, {} BPM",
                liked.instrument, liked.rhythm, liked.bpm
            ));
            if liked.tune.wave == track.tune.wave && liked.vocal.is_some() == track.vocal.is_some()
            {
                if let Some(description) = self.arrangement(liked) {
                    hints.push_str(". ");
                    hints.extend(description.trim().chars().take(200));
                }
            }
            hints.push('\n');
        }
        hints
    }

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
            let t = self.find(id).ok_or("@trackMissing")?.clone();
            self.likes.insert(0, t);
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn generate(&self, rng: &mut impl Rng) -> Track {
        self.generate_next(rng, std::iter::empty())
    }

    pub fn generate_next<'a>(
        &'a self,
        rng: &mut impl Rng,
        upcoming: impl Iterator<Item = &'a Track>,
    ) -> Track {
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
        let recent: Vec<_> = upcoming
            .chain(&self.history)
            .take(4)
            .map(|t| &t.title)
            .collect();
        let titles: Vec<_> = wave.titles.iter().filter(|s| !recent.contains(s)).collect();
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
    fn localize_catalog_titles_without_renaming_recordings_or_songs() {
        let mut track = Profile::default().generate(&mut rand::rng());
        track.tune.wave = "china".into();
        track.title = "Журавли над Янцзы".into();
        assert_eq!(track.display_title(Language::En), "Cranes over the Yangtze");
        assert_eq!(track.display_title(Language::Ru), "Журавли над Янцзы");
        track.vocal = Some(Vocal { language: None });
        assert_eq!(track.display_title(Language::En), "Журавли над Янцзы");
        track.vocal = None;
        track.tune.wave = "removed".into();
        assert_eq!(track.display_title(Language::En), track.title);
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
        assert!(p
            .generate(&mut rng)
            .fallback_caption()
            .contains("Instrumental, no vocals"));
        p.vocals.mode = VocalMode::Always;
        let song = p.generate(&mut rng);
        assert!(song.fallback_caption().contains("Vocals sung in"));
        assert!(!song.music_prompt("").contains("instrumental ensemble"));
        for wave in &CATALOG.waves {
            p.tune.wave.clone_from(&wave.id);
            for _ in 0..32 {
                let t = p.generate(&mut rng);
                match &t.vocal.as_ref().unwrap().language {
                    Some(lang) => {
                        assert!(wave.languages.contains(lang));
                        assert!(t.fallback_caption().contains(&format!("sung in {lang}")));
                        assert!(t.music_prompt("").contains(&format!("sung in {lang}")));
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
    fn music_context_ranks_likes_and_separates_them_from_recent_contrast() {
        let mut p = Profile::default();
        let mut rng = StdRng::seed_from_u64(44);
        let t = p.generate(&mut rng);
        assert_eq!(
            p.music_context(&t, std::iter::empty()),
            (String::new(), false)
        );
        for (id, wave, mood) in [
            ("other", "sea", "bright"),
            ("same mood", "road", "dream"),
            ("same wave", "city", "calm"),
            ("exact", "city", "dream"),
        ] {
            let mut liked = t.clone();
            liked.id = id.into();
            liked.instrument = format!("sound-{id}");
            liked.title = "Never share the title".into();
            liked.tune = Tune {
                wave: wave.into(),
                mood: mood.into(),
            };
            p.likes.push(liked);
        }
        let liked = p.likes.last().unwrap().clone();
        p.owned.push(Owned {
            id: liked.id.clone(),
            title: liked.title.clone(),
            workspace: "test".into(),
            seed: liked.seed,
            caption: liked.caption("Staccato chords over brushed drums"),
        });
        let (context, personal) = p.music_context(&t, std::iter::empty());
        assert!(personal);
        assert!(context.find("sound-exact").unwrap() < context.find("sound-same wave").unwrap());
        assert!(
            context.find("sound-same wave").unwrap() < context.find("sound-same mood").unwrap()
        );
        assert!(context.contains("Staccato chords"));
        assert!(!context.contains("sound-other") && !context.contains("Never share"));
        p.personal = false;
        assert_eq!(
            p.music_context(&t, std::iter::empty()),
            (String::new(), false)
        );
        p.personal = true;
        p.likes.clear();
        p.played(liked);
        let (contrast, personal) = p.music_context(&t, std::iter::empty());
        assert!(!personal);
        assert!(contrast.contains("Staccato chords") && !contrast.contains("BPM"));
    }

    #[test]
    fn all_station_mood_pairs_guide_the_model_and_the_fallback() {
        let mut p = Profile::default();
        for wave in &CATALOG.waves {
            for mood in &CATALOG.moods {
                p.tune = Tune {
                    wave: wave.id.clone(),
                    mood: mood.id.clone(),
                };
                let t = p.generate(&mut rand::rng());
                for language in [Some("Russian"), Some("French"), None] {
                    let setting = t.lyric_setting(language);
                    assert!(setting.contains(wave.tone.description(language)));
                    assert!(setting.contains(mood.tone.description(language)));
                    assert!(!setting.to_lowercase().contains(&mood.name.to_lowercase()));
                    if language != Some("Russian")
                        && !wave.tone.en.is_empty()
                        && !mood.tone.en.is_empty()
                    {
                        assert!(
                            !setting.contains(|c: char| matches!(c, 'А'..='я' | 'Ё' | 'ё')),
                            "{setting}"
                        );
                    }
                }
                for input in [t.music_prompt(""), t.fallback_caption()] {
                    assert!(input.contains(&wave.sound));
                    assert!(input.contains(&mood.sound));
                    assert!(input.contains(&t.instrument));
                    assert!(input.contains(&t.rhythm));
                    assert!(input.contains(&format!("{} BPM", t.bpm)));
                }
                assert!((t.bpm - wave.bpm - mood.offset).abs() <= 6);
            }
        }
    }
}
