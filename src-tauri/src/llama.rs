//! Run the installed llama.cpp CLI once per song. No daemon or network needed.
use std::{
    fs,
    io::{Read, Result as IoResult},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub fn models() -> Vec<(PathBuf, u64)> {
    let Some(dir) = dirs::data_dir().map(|d| d.join("local.endless.ace-radio/models")) else {
        return vec![];
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut files = vec![];
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.ends_with(".gguf") || name.starts_with("mmproj") {
            continue;
        }
        if let Ok(meta) = path.metadata() {
            let mut header = [0; 4];
            if meta.is_file()
                && fs::File::open(&path)
                    .and_then(|mut f| f.read_exact(&mut header))
                    .is_ok()
                && &header == b"GGUF"
            {
                files.push((path, meta.len()));
            }
        }
    }
    files
}

// Keep the sections in song order and constrain each line while decoding.
// Small models otherwise put JSON fragments and escaped newlines in the lyrics.
fn grammar(language: Option<&str>) -> String {
    let structure = r#"
root ::= "{\"verse1\": " section ", \"chorus\": " section ", \"verse2\": " section ", \"bridge\": " section "}"
section ::= "[\n" line (",\n" line){3} "\n]"
line ::= "\"" first rest{1,80} "\""
"#;
    let alphabet = match language {
        Some("Russian") => "А-Яа-яЁё",
        Some("Japanese") => "一-鿿ぁ-ヿ々",
        Some("Mandarin Chinese" | "Chinese" | "Cantonese") => "一-鿿",
        Some("Korean") => "가-힣",
        Some("English" | "Portuguese" | "French" | "Spanish" | "Swedish") => "a-zA-ZÀ-ÖØ-öø-ÿŒœ",
        // New languages in the catalog work without a predefined alphabet.
        _ => {
            return format!(
                r#"{structure}
first ::= [^"\\\x00-\x20\x5b\x5d_<>/#:{{}}]
rest ::= [^"\\\x00-\x1f\x5b\x5d_<>/#:{{}}]
"#
            )
        }
    };
    format!("{structure}\nfirst ::= [{alphabet}]\nrest ::= [{alphabet} 0-9.,?!'’…、。！？ ，—-]\n")
}

pub fn generate(
    model: &std::path::Path,
    prompt: &str,
    language: Option<&str>,
    seed: u32,
    cancelled: impl Fn() -> bool,
) -> Result<String, String> {
    let mut child = Command::new("llama-cli")
        .args([
            "--offline",
            "--single-turn",
            "--no-display-prompt",
            "--simple-io",
            "--color",
            "off",
            "--no-show-timings",
            "--log-disable",
            "--no-warmup",
            "--reasoning",
            "off",
            "--ctx-size",
            "2048",
            "--predict",
            "800",
            "--temp",
            "0.8",
            "--top-k",
            "20",
            "--top-p",
            "0.92",
            "--presence-penalty",
            "0.8",
            "--repeat-penalty",
            "1.1",
            "--dry-multiplier",
            "1.0",
            "--dry-penalty-last-n",
            "256",
            "--seed",
            &seed.to_string(),
            "--grammar",
            &grammar(language),
            "--prompt",
            prompt,
            "--model",
        ])
        .arg(model)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            format!("Не удалось запустить llama-cli. Проверьте установку llama.cpp. {e}")
        })?;
    let mut stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || -> IoResult<Vec<u8>> {
        let mut output = Vec::new();
        stdout.read_to_end(&mut output)?;
        Ok(output)
    });
    let start = Instant::now();
    let outcome = loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break Ok(()),
            Ok(Some(_)) | Err(_) => {
                break Err("Ошибка llama.cpp. Проверьте модель GGUF и версию llama-cli.")
            }
            Ok(None) => {}
        }
        if cancelled() {
            break Err("Запрос отменён");
        }
        if start.elapsed() >= Duration::from_secs(150) {
            break Err("llama.cpp не успела написать текст за 150 секунд.");
        }
        thread::sleep(Duration::from_millis(80));
    };
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let output = reader.join();
    outcome?;
    let output = output
        .ok()
        .and_then(Result::ok)
        .ok_or("Не удалось прочитать ответ llama.cpp")?;
    let output = String::from_utf8_lossy(&output);
    // llama-cli can emit its banner and a footer even in simple IO mode.
    let first = output
        .rfind("{\"verse1\":")
        .ok_or("llama.cpp не вернула текст песни")?;
    let last = output
        .rfind('}')
        .filter(|&n| n > first)
        .ok_or("llama.cpp вернула неполный текст")?;
    Ok(output[first..=last].to_owned())
}
