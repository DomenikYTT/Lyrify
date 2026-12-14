#![cfg_attr(windows, windows_subsystem = "windows")]

mod config {
//! Konfiguration - gleiche Schlüssel wie lyrify_config.json der Python-Version,
//! eine vorhandene Config-Datei funktioniert also weiter.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Config {
    pub visible: bool,
    pub anchor: String,
    pub margin_x: i32,
    pub margin_y: i32,
    pub width_pct: i32,
    pub font_family: String,
    pub font_size: i32,
    pub current_scale: i32,
    pub bold_current: bool,
    pub lines_before: i32,
    pub lines_after: i32,
    pub color_current: String,
    pub color_other: String,
    pub opacity: i32,
    pub outline: bool,
    pub outline_width: i32,
    pub outline_color: String,
    pub background: bool,
    pub background_color: String,
    pub sync_offset_ms: i32,
    pub hide_when_paused: bool,
    pub show_status: bool,
    pub active_only: bool,
    pub line_transition: String,
    pub transition_ms: i32,
    pub word_animation: String,
    pub wave_amount: f32,
    pub wave_speed: f32,
    pub letter_stagger: f32,
    pub animation_phase: f32,
    pub glow: bool,
    pub glow_mode: String,
    pub glow_color_mode: String,
    pub glow_color: String,
    pub glow_size: i32,
    pub glow_core: i32,
    pub glow_opacity: i32,
    pub glow_letter_lighten: i32,
    pub gradient: bool,
    pub gradient_start: String,
    pub gradient_end: String,
    pub pulse_on_kick: bool,
    pub pulse_random_color: bool,
    pub pulse_color: String,
    pub pulse_strength: f32,
    pub pulse_threshold_db: f32,
    pub pulse_cooldown_ms: i32,
    pub hotkey_toggle: String,
    pub hotkey_settings: String,
    /// Akzentfarbe fuer die gesamte Lyrify-Oberflaeche (Hex, z. B. #E0525B).
    pub ui_accent_color: String,
    /// Equalizer: an/aus, 16 Band-Gains (dB), Bass Boost (0-100), Volume (dB), Virtualizer (0-100).
    pub eq_enabled: bool,
    pub eq_bands: [f32; 16],
    pub eq_bass_boost: i32,
    pub eq_volume_db: f32,
    pub eq_virtualizer: i32,
    pub eq_8d_enabled: bool,
    pub eq_8d_speed: f32,
    pub eq_echo: i32,
    pub eq_reverb: i32,
    pub eq_preset: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            visible: true,
            anchor: "top_center".into(),
            margin_x: 40,
            margin_y: 80,
            width_pct: 80,
            font_family: "Segoe Print".into(),
            font_size: 20,
            current_scale: 100,
            bold_current: true,
            lines_before: 1,
            lines_after: 2,
            color_current: "#1DB954".into(),
            color_other: "#FFFFFF".into(),
            opacity: 100,
            outline: true,
            outline_width: 5,
            outline_color: "#000000".into(),
            background: false,
            background_color: "#000000".into(),
            sync_offset_ms: 0,
            hide_when_paused: true,
            show_status: true,
            active_only: true,
            line_transition: "fade".into(),
            transition_ms: 1500,
            word_animation: "wave".into(),
            wave_amount: 10.0,
            wave_speed: 4.0,
            letter_stagger: 400.0,
            animation_phase: 0.65,
            glow: true,
            glow_mode: "smooth".into(),
            glow_color_mode: "letter".into(),
            glow_color: "#7B5CFF".into(),
            glow_size: 100,
            glow_core: 30,
            glow_opacity: 90,
            glow_letter_lighten: 50,
            gradient: true,
            gradient_start: "#FF0000".into(),
            gradient_end: "#C000FF".into(),
            pulse_on_kick: true,
            pulse_random_color: true,
            pulse_color: "#FFFFFF".into(),
            pulse_strength: 60.0,
            pulse_threshold_db: -15.0,
            pulse_cooldown_ms: 200,
            hotkey_toggle: "f8".into(),
            hotkey_settings: "f9".into(),
            ui_accent_color: "#E0525B".into(),
            eq_enabled: true,
            eq_bands: [0.0; 16],
            eq_bass_boost: 0,
            eq_volume_db: 0.0,
            eq_virtualizer: 0,
            eq_8d_enabled: false,
            eq_8d_speed: 0.35,
            eq_echo: 0,
            eq_reverb: 0,
            eq_preset: "Flat".into(),
        }
    }
}

/// Ordner der .exe (wie BASE in der Python-Version).
pub fn base_dir() -> PathBuf {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    })
    .clone()
}

pub fn config_path() -> PathBuf {
    base_dir().join("lyrify_config.json")
}

/// Lädt die Config und gleicht sie mit den internen Standardwerten ab:
/// - fehlende Settings (neu im Code) werden mit ihrem Standardwert ergänzt,
/// - Settings, die es im Code nicht mehr gibt, werden entfernt,
/// - Settings mit kaputtem/falschem Typ fallen auf den Standardwert zurück,
/// - alle übrigen Werte des Nutzers bleiben unverändert erhalten.
/// Hat sich dabei etwas geändert, wird die bereinigte Datei sofort zurückgeschrieben
/// (die alte Version landet als lyrify_config.json.bak daneben).
pub fn load_config() -> Config {
    use serde_json::{Map, Value};

    let path = config_path();
    let defaults = Config::default();
    let Ok(Value::Object(default_map)) = serde_json::to_value(&defaults) else {
        return defaults;
    };

    // Keine Datei -> Standardwerte anlegen.
    let Ok(text) = std::fs::read_to_string(&path) else {
        save_config(&defaults);
        return defaults;
    };

    // Datei ist kein gültiges JSON-Objekt -> sichern und neu anlegen.
    let user_map: Map<String, Value> = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(Value::Object(m)) => m,
        _ => {
            backup_config(&path);
            save_config(&defaults);
            return defaults;
        }
    };

    let mut merged = default_map.clone();
    let mut changed = false;

    for (key, default_value) in &default_map {
        match user_map.get(key) {
            Some(user_value) => {
                // Wert nur übernehmen, wenn er zum Typ des Feldes passt.
                let mut probe = merged.clone();
                probe.insert(key.clone(), user_value.clone());
                if serde_json::from_value::<Config>(Value::Object(probe)).is_ok() {
                    merged.insert(key.clone(), user_value.clone());
                } else {
                    merged.insert(key.clone(), default_value.clone());
                    changed = true; // ungültiger Wert -> Standard
                }
            }
            None => changed = true, // neue Setting -> Standard ist schon drin
        }
    }
    if user_map.keys().any(|k| !default_map.contains_key(k)) {
        changed = true; // veraltete Setting -> fällt weg
    }

    let cfg = serde_json::from_value::<Config>(Value::Object(merged)).unwrap_or(defaults);
    if changed {
        backup_config(&path);
        save_config(&cfg);
    }
    cfg
}

/// Kopiert die aktuelle Config nach lyrify_config.json.bak, bevor sie umgeschrieben wird.
fn backup_config(path: &std::path::Path) {
    let _ = std::fs::copy(path, path.with_extension("json.bak"));
}

/// Erst in Temp-Datei schreiben, dann ersetzen - nie halb geschriebene Dateien.
pub fn save_config(cfg: &Config) {
    let path = config_path();
    let tmp = path.with_extension("json.tmp");
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        if std::fs::write(&tmp, text).is_ok() {
            for _ in 0..8 {
                if std::fs::rename(&tmp, &path).is_ok() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
}

// ---- Farb-Helfer -------------------------------------------------------------
pub fn hex_rgb(s: &str) -> [u8; 3] {
    let s = s.trim().trim_start_matches('#');
    if s.len() >= 6 {
        let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(255);
        [p(0), p(2), p(4)]
    } else {
        [255, 255, 255]
    }
}

pub fn rgb_hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

pub fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round().clamp(0.0, 255.0) as u8;
    [m(0), m(1), m(2)]
}

}

/// Bass/Kick-Peak-Detektor: verarbeitet PCM-Samples, sobald eine Audioquelle sie liefert.
/// Die eigentliche WASAPI-Loopback-Aufnahme ist separat anzubinden.
mod audio_detect {
    use std::time::{Duration, Instant};

    #[derive(Debug, Clone, Copy)]
    pub struct AudioFrame {
        pub level_db: f32,
        pub bass_db: f32,
        pub kick: bool,
    }

    pub struct BassKickDetector {
        lowpass: f32,
        prev_lowpass: f32,
        sample_rate: f32,
        threshold_db: f32,
        cooldown: Duration,
        last_kick: Instant,
        baseline_db: f32,
        baseline_initialized: bool,
    }

    impl BassKickDetector {
        pub fn new(sample_rate: f32, threshold_db: f32, cooldown_ms: u32) -> Self {
            Self {
                lowpass: 0.0,
                prev_lowpass: 0.0,
                sample_rate: sample_rate.max(8000.0),
                threshold_db,
                cooldown: Duration::from_millis(cooldown_ms as u64),
                last_kick: Instant::now() - Duration::from_secs(2),
                baseline_db: -60.0,
                baseline_initialized: false,
            }
        }

        pub fn set_threshold(&mut self, threshold_db: f32) { self.threshold_db = threshold_db.clamp(-60.0, 0.0); }
        pub fn set_cooldown(&mut self, ms: u32) { self.cooldown = Duration::from_millis(ms as u64); }

        /// samples: mono/stereo bereits auf Mono gemischt. Bassbereich wird per Tiefpass angenähert.
        pub fn process(&mut self, samples: &[f32]) -> AudioFrame {
            if samples.is_empty() { return AudioFrame { level_db: -60.0, bass_db: -60.0, kick: false }; }
            // Ein 150-Hz-Tiefpass lässt tiefe Impulse durch und dämpft Vocals/Hi-Hats.
            let cutoff = 150.0_f32;
            let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff);
            let dt = 1.0 / self.sample_rate;
            let alpha = dt / (rc + dt);
            let mut total_sq = 0.0_f64;
            let mut bass_sq = 0.0_f64;
            for &sample in samples {
                let x = sample.clamp(-1.0, 1.0);
                self.lowpass += alpha * (x - self.lowpass);
                self.prev_lowpass = self.lowpass;
                total_sq += (x as f64) * (x as f64);
                bass_sq += (self.lowpass as f64) * (self.lowpass as f64);
            }
            let rms = (total_sq / samples.len() as f64).sqrt() as f32;
            let bass_rms = (bass_sq / samples.len() as f64).sqrt() as f32;
            let to_db = |v: f32| (20.0 * v.max(1e-6).log10()).clamp(-60.0, 0.0);
            let level_db = to_db(rms);
            let bass_db = to_db(bass_rms);
            // Baseline beim Start auf das aktuelle Signal setzen, damit es keine Start-Feuerwerk-Trigger gibt.
            if !self.baseline_initialized {
                self.baseline_db = bass_db;
                self.baseline_initialized = true;
            }
            // Baseline asymmetrisch: bei plötzlichen Bassanstiegen langsam folgen,
            // bei abfallendem Bass schneller nach unten. So werden Kicks nicht nach
            // wenigen Treffern durch eine zu schnell steigende Baseline unterdrückt.
            let baseline_rate = if bass_db > self.baseline_db { 0.002 } else { 0.035 };
            self.baseline_db += (bass_db - self.baseline_db) * baseline_rate;
            let peak_over_baseline = bass_db - self.baseline_db;
            let kick = bass_db >= self.threshold_db && peak_over_baseline >= 2.8 && self.last_kick.elapsed() >= self.cooldown;
            if kick { self.last_kick = Instant::now(); }
            AudioFrame { level_db, bass_db, kick }
        }
    }

    #[derive(Clone)]
    pub struct AudioState {
        pub waveform: [f32; 64],
        pub level_db: f32,
        pub bass_db: f32,
        pub last_kick: Option<Instant>,
        pub pulse_color: [u8; 3],
        pub status: String,
    }
    impl Default for AudioState {
        fn default() -> Self {
            Self { waveform: [0.0; 64], level_db: -60.0, bass_db: -60.0,
                last_kick: None, pulse_color: [255, 255, 255], status: "Starting Windows audio loopback…".into() }
        }
    }

    pub fn start_loopback(shared: std::sync::Arc<crate::Shared>) {
        let worker_shared = shared.clone();
        let _ = std::thread::Builder::new().name("Lyrify WASAPI loopback".into()).spawn(move || {
            if let Err(e) = capture_loop(worker_shared.clone()) {
                worker_shared.audio.lock().unwrap().status = format!("Loopback error: {e}");
            }
        });
    }

    #[cfg(windows)]
    fn capture_loop(shared: std::sync::Arc<crate::Shared>) -> Result<(), Box<dyn std::error::Error>> {
        use std::collections::VecDeque;
        use wasapi::*;
        initialize_mta().ok().map_err(|e| std::io::Error::other(format!("COM initialization failed: {e:?}")))?;
        let enumerator = DeviceEnumerator::new()?;
        let render_device = enumerator.get_default_device(Direction::Render)?;
        let mut client = render_device.get_iaudioclient()?;
        let fmt = WaveFormat::new(32, 32, SampleType::Float, 44100, 2, None);
        let (_default_period, min_period) = client.get_device_period()?;
        let stream_mode = StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: min_period };
        // Render endpoint opened as capture direction is WASAPI system loopback.
        client.initialize_client(&fmt, Direction::Capture, stream_mode, None)?;
        let capture = client.get_audiocaptureclient()?;
        client.start_stream()?;
        shared.audio.lock().unwrap().status = "Connected — capturing system output".into();

        let mut bytes = VecDeque::<u8>::with_capacity(64 * 1024);
        let frame_count = 512usize;
        let chunk_bytes = frame_count * 2 * 4;
        let mut detector = BassKickDetector::new(44100.0, -18.0, 180);
        let colors: [[u8; 3]; 6] = [[0,235,255],[255,40,210],[80,255,100],[255,150,25],[70,120,255],[255,60,80]];
        let mut color_idx = 0usize;
        loop {
            capture.read_from_device_to_deque(&mut bytes)?;
            while bytes.len() >= chunk_bytes {
                let mut mono = Vec::with_capacity(frame_count);
                for _ in 0..frame_count {
                    let mut l = [0u8; 4]; let mut r = [0u8; 4];
                    for b in &mut l { *b = bytes.pop_front().unwrap_or(0); }
                    for b in &mut r { *b = bytes.pop_front().unwrap_or(0); }
                    let left = f32::from_le_bytes(l); let right = f32::from_le_bytes(r);
                    mono.push(((left + right) * 0.5).clamp(-1.0, 1.0));
                }
                let cfg = shared.cfg.lock().unwrap().clone();
                detector.set_threshold(cfg.pulse_threshold_db);
                detector.set_cooldown(cfg.pulse_cooldown_ms.max(0) as u32);
                let result = detector.process(&mono);
                let mut waveform = [0.0f32; 64];
                for i in 0..64 {
                    let start = i * mono.len() / 64; let end = ((i+1) * mono.len() / 64).max(start+1);
                    let chunk = &mono[start..end.min(mono.len())];
                    waveform[i] = (chunk.iter().map(|x| (x*x) as f64).sum::<f64>() / chunk.len() as f64).sqrt() as f32;
                }
                let mut state = shared.audio.lock().unwrap();
                state.waveform = waveform; state.level_db = result.level_db; state.bass_db = result.bass_db;
                if result.kick {
                    state.last_kick = Some(Instant::now());
                    if cfg.pulse_random_color { color_idx = (color_idx + 1) % colors.len(); state.pulse_color = colors[color_idx]; }
                    else { state.pulse_color = crate::config::hex_rgb(&cfg.pulse_color); }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    }

    #[cfg(not(windows))]
    fn capture_loop(_shared: std::sync::Arc<crate::Shared>) -> Result<(), Box<dyn std::error::Error>> {
        Err("System loopback capture is only supported on Windows".into())
    }
}


mod hotkeys {
//! Globale Hotkeys über RegisterHotKey (kein Tastatur-Hook nötig).

use crate::Shared;
use std::sync::Arc;

/// "ctrl+shift+f8" -> (Modifier, Virtual-Key)
pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let (mut mods, mut vk) = (0u32, None);
    for part in s.split('+').map(|p| p.trim().to_lowercase()) {
        match part.as_str() {
            "" => {}
            "alt" => mods |= 0x1,
            "ctrl" | "control" => mods |= 0x2,
            "shift" => mods |= 0x4,
            "win" | "windows" | "super" => mods |= 0x8,
            k => vk = key_to_vk(k),
        }
    }
    vk.map(|v| (mods, v))
}

fn key_to_vk(k: &str) -> Option<u32> {
    if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x6F + n);
        }
    }
    let mut ch = k.chars();
    if let (Some(c), None) = (ch.next(), ch.next()) {
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    Some(match k {
        "enter" => 0x0D,
        "space" => 0x20,
        "tab" => 0x09,
        "backspace" => 0x08,
        "delete" => 0x2E,
        "insert" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "page up" => 0x21,
        "page down" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "pause" => 0x13,
        "scroll lock" => 0x91,
        "print screen" => 0x2C,
        _ => return None,
    })
}

#[cfg(windows)]
pub fn run(shared: Arc<Shared>) {
    use std::sync::atomic::Ordering;
    use std::time::Duration;
    use windows::core::w;
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS};
    use windows::Win32::UI::WindowsAndMessaging::*;

    const ID_TOGGLE: i32 = 1;
    const ID_SETTINGS: i32 = 2;
    let mut registered: (String, String) = (String::new(), String::new());

    loop {
        // Config-Änderungen übernehmen (Hotkeys im UI umgestellt)
        let (t, s) = {
            let c = shared.cfg.lock().unwrap();
            (c.hotkey_toggle.clone(), c.hotkey_settings.clone())
        };
        if (t.clone(), s.clone()) != registered {
            let mut errors = Vec::new();
            unsafe {
                let _ = UnregisterHotKey(None, ID_TOGGLE);
                let _ = UnregisterHotKey(None, ID_SETTINGS);
                for (id, name) in [(ID_TOGGLE, &t), (ID_SETTINGS, &s)] {
                    match parse_hotkey(name) {
                        Some((m, vk)) => {
                            // 0x4000 = MOD_NOREPEAT
                            if let Err(e) = RegisterHotKey(None, id, HOT_KEY_MODIFIERS(m | 0x4000), vk) {
                                errors.push(format!("Hotkey '{name}' konnte nicht gesetzt werden: {e}"));
                            }
                        }
                        None => errors.push(format!("Hotkey '{name}' ist ungültig")),
                    }
                }
            }
            *shared.hotkey_error.lock().unwrap() = errors.join("\n");
            registered = (t, s);
        }

        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_HOTKEY {
                    match msg.wParam.0 as i32 {
                        ID_TOGGLE => {
                            let mut c = shared.cfg.lock().unwrap();
                            c.visible = !c.visible;
                            shared.dirty.store(true, Ordering::Relaxed);
                        }
                        ID_SETTINGS => {
                            if let Ok(h) = FindWindowW(None, w!("Lyrify")) {
                                let _ = ShowWindow(h, SW_RESTORE);
                                let _ = SetForegroundWindow(h);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(not(windows))]
pub fn run(_shared: Arc<Shared>) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        assert_eq!(parse_hotkey("f8"), Some((0, 0x77)));
        assert_eq!(parse_hotkey("ctrl+shift+a"), Some((6, 0x41)));
        assert_eq!(parse_hotkey("alt+page up"), Some((1, 0x21)));
        assert_eq!(parse_hotkey("ctrl"), None);
    }
}

}

mod lyrics {
//! Lyrics von LRCLIB (kostenlos, ohne API-Key).

use regex::Regex;
use std::sync::OnceLock;
use std::time::Duration;

const LRCLIB: &str = "https://lrclib.net/api";
const UA: &str = "Lyrify/1.0 (personal use)";

pub type Lines = Vec<(i64, String)>;

fn ts_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[(\d+):(\d+(?:[.:]\d+)?)\]").unwrap())
}

pub fn parse_lrc(text: &str) -> Lines {
    let re = ts_regex();
    let mut out: Lines = Vec::new();
    for raw in text.lines() {
        let stamps: Vec<_> = re.captures_iter(raw).collect();
        if stamps.is_empty() {
            continue;
        }
        let content = re.replace_all(raw, "").trim().to_string();
        for c in stamps {
            let m: f64 = c[1].parse().unwrap_or(0.0);
            let s: f64 = c[2].replace(':', ".").parse().unwrap_or(0.0);
            out.push((((m * 60.0 + s) * 1000.0) as i64, content.clone()));
        }
    }
    out.sort_by_key(|x| x.0); // stabil
    out
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent(UA)
        .build()
}

fn synced_of(v: &serde_json::Value) -> Option<Lines> {
    let s = v.get("syncedLyrics")?.as_str()?;
    let lines = parse_lrc(s);
    if lines.is_empty() { None } else { Some(lines) }
}

pub fn fetch_synced_lyrics(title: &str, artist: &str, album: &str, duration_s: f64) -> Option<Lines> {
    let agent = agent();
    let clean_title = title
        .split(" - ")
        .next()
        .unwrap_or(title)
        .split(" (")
        .next()
        .unwrap_or(title)
        .split(" [")
        .next()
        .unwrap_or(title)
        .trim()
        .to_string();

    // 1) exakter Treffer
    let mut req = agent
        .get(&format!("{LRCLIB}/get"))
        .query("track_name", title)
        .query("artist_name", artist);
    if !album.is_empty() {
        req = req.query("album_name", album);
    }
    if duration_s > 0.0 {
        req = req.query("duration", &(duration_s as i64).to_string());
    }
    if let Ok(resp) = req.call() {
        if let Ok(v) = resp.into_json::<serde_json::Value>() {
            if let Some(l) = synced_of(&v) {
                return Some(l);
            }
        }
    }

    // 2) Suche (Titel, danach bereinigter Titel), nächstliegende Dauer zuerst
    let mut names = vec![title.to_string()];
    if clean_title != title {
        names.push(clean_title);
    }
    for tname in names {
        let resp = agent
            .get(&format!("{LRCLIB}/search"))
            .query("track_name", &tname)
            .query("artist_name", artist)
            .call();
        if let Ok(resp) = resp {
            if let Ok(serde_json::Value::Array(items)) = resp.into_json::<serde_json::Value>() {
                let mut items: Vec<_> = items.into_iter().filter(|x| synced_of(x).is_some()).collect();
                items.sort_by(|a, b| {
                    let da = (a.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0) - duration_s).abs();
                    let db = (b.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0) - duration_s).abs();
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                });
                if let Some(first) = items.first() {
                    return synced_of(first);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc() {
        let l = parse_lrc("[00:01.50] Hallo\n[00:03.00][00:10.25]Welt\nohne stamp\n[01:00:50]x");
        assert_eq!(l[0], (1500, "Hallo".to_string()));
        assert_eq!(l[1], (3000, "Welt".to_string()));
        assert_eq!(l[2], (10250, "Welt".to_string()));
        assert_eq!(l[3], (60500, "x".to_string()));
    }
}

}

mod player {
//! Player-Status: liest den laufenden Song über die Windows-Mediensteuerung (SMTC)
//! und lädt die passenden Lyrics im Hintergrund.

use crate::lyrics::{self, Lines};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct Snapshot {
    pub key: Option<String>,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub pos_ms: f64,
    pub dur_ms: f64,
    pub lines: Option<Arc<Lines>>,
    pub status: String,
}

struct State {
    key: Option<String>,
    title: String,
    artist: String,
    playing: bool,
    progress_ms: f64,
    stamp: Instant,
    dur_ms: f64,
    lines: Option<Arc<Lines>>,
    status: String,
}

pub struct MediaInfo {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub pos_s: f64,
    pub dur_s: f64,
}

pub struct Player {
    state: Mutex<State>,
    cache: Mutex<HashMap<String, Option<Arc<Lines>>>>,
    pub running: AtomicBool,
}

impl Player {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State {
                key: None,
                title: String::new(),
                artist: String::new(),
                playing: false,
                progress_ms: 0.0,
                stamp: Instant::now(),
                dur_ms: 0.0,
                lines: None,
                status: "Waiting for Spotify ...".into(),
            }),
            cache: Mutex::new(HashMap::new()),
            running: AtomicBool::new(true),
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        let s = self.state.lock().unwrap();
        let pos = s.progress_ms + if s.playing { s.stamp.elapsed().as_secs_f64() * 1000.0 } else { 0.0 };
        Snapshot {
            key: s.key.clone(),
            title: s.title.clone(),
            artist: s.artist.clone(),
            playing: s.playing,
            pos_ms: pos,
            dur_ms: s.dur_ms,
            lines: s.lines.clone(),
            status: s.status.clone(),
        }
    }

    pub fn set_status(&self, text: &str) {
        self.state.lock().unwrap().status = text.to_string();
    }

    /// Startet den Thread, der die Mediensteuerung abfragt.
    pub fn spawn(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || me.run());
    }

    #[cfg(windows)]
    fn run(self: Arc<Self>) {
        smtc::run_loop(&self);
    }

    #[cfg(not(windows))]
    fn run(self: Arc<Self>) {
        self.set_status("Media access needs Windows");
    }

    pub fn apply(self: &Arc<Self>, info: Option<MediaInfo>) {
        let Some(d) = info.filter(|d| !d.title.is_empty()) else {
            let mut s = self.state.lock().unwrap();
            s.playing = false;
            s.key = None;
            s.lines = None;
            s.status = "Es wird gerade kein Song abgespielt".into();
            return;
        };
        let key = format!("{}|{}", d.title, d.artist);
        let changed;
        {
            let mut s = self.state.lock().unwrap();
            changed = s.key.as_deref() != Some(key.as_str());
            s.playing = d.playing;
            s.progress_ms = d.pos_s * 1000.0;
            s.stamp = Instant::now();
            s.dur_ms = d.dur_s * 1000.0;
            if changed {
                s.key = Some(key.clone());
                s.title = d.title.clone();
                s.artist = d.artist.clone();
                s.lines = None;
                s.status = "Loading lyrics...".into();
            }
        }
        if changed {
            let first_artist = d.artist.split(',').next().unwrap_or("").trim().to_string();
            let me = self.clone();
            std::thread::spawn(move || me.load_lyrics(key, d.title, first_artist, d.album, d.dur_s));
        }
    }

    fn load_lyrics(&self, key: String, title: String, artist: String, album: String, dur_s: f64) {
        let cached = self.cache.lock().unwrap().get(&key).cloned();
        let lines = match cached {
            Some(l) => l,
            None => {
                let l = lyrics::fetch_synced_lyrics(&title, &artist, &album, dur_s).map(Arc::new);
                self.cache.lock().unwrap().insert(key.clone(), l.clone());
                l
            }
        };
        let mut s = self.state.lock().unwrap();
        if s.key.as_deref() != Some(key.as_str()) {
            return; // Song hat inzwischen gewechselt
        }
        match lines {
            Some(l) => {
                s.lines = Some(l);
                s.status.clear();
            }
            None => {
                s.lines = None;
                s.status = "Keine synchronisierten Lyrics gefunden".into();
            }
        }
    }
}

#[cfg(windows)]
mod smtc {
    use super::*;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    };
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    /// 100-ns-Ticks zwischen 1601-01-01 (Windows) und 1970-01-01 (Unix).
    const EPOCH_DIFF_100NS: i64 = 116_444_736_000_000_000;

    pub fn run_loop(p: &Arc<Player>) {
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let manager = match Manager::RequestAsync().and_then(|op| op.get()) {
            Ok(m) => m,
            Err(e) => {
                p.set_status(&format!("Media access failed: {e}"));
                return;
            }
        };
        while p.running.load(Ordering::Relaxed) {
            match read_session(&manager) {
                Ok(info) => p.apply(info),
                Err(_) => p.set_status("Cannot read media status"),
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn pick_session(m: &Manager) -> Option<Session> {
        if let Ok(list) = m.GetSessions() {
            for s in &list {
                if let Ok(id) = s.SourceAppUserModelId() {
                    if id.to_string_lossy().to_lowercase().contains("spotify") {
                        return Some(s);
                    }
                }
            }
        }
        m.GetCurrentSession().ok() // z.B. Spotify im Browser
    }

    fn read_session(m: &Manager) -> windows::core::Result<Option<MediaInfo>> {
        let Some(sess) = pick_session(m) else { return Ok(None) };
        let props = sess.TryGetMediaPropertiesAsync()?.get()?;
        let tl = sess.GetTimelineProperties()?;
        let playing = sess.GetPlaybackInfo()?.PlaybackStatus()? == PlaybackStatus::Playing;

        let mut pos = tl.Position()?.Duration as f64 / 1e7;
        if playing {
            if let Ok(lu) = tl.LastUpdatedTime() {
                let now_100ns = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| (d.as_nanos() / 100) as i64)
                    .unwrap_or(0)
                    + EPOCH_DIFF_100NS;
                pos += ((now_100ns - lu.UniversalTime) as f64 / 1e7).max(0.0);
            }
        }
        let dur = (tl.EndTime()?.Duration - tl.StartTime()?.Duration) as f64 / 1e7;
        Ok(Some(MediaInfo {
            title: props.Title()?.to_string_lossy(),
            artist: props.Artist()?.to_string_lossy(),
            album: props.AlbumTitle()?.to_string_lossy(),
            playing,
            pos_s: pos,
            dur_s: dur,
        }))
    }
}

}

mod render {
//! Software-Renderer für das Overlay: Layout + Zeichnen in einen vormultiplizierten
//! BGRA-Puffer (genau das, was UpdateLayeredWindow erwartet). Plattformunabhängig.
//!
//! Gegenüber der Tk-Version gibt es keine Canvas-Items und keinen Color-Key mehr:
//! Text, Outline, Glow und Hintergrund werden in einem Durchgang mit echtem
//! Per-Pixel-Alpha gezeichnet.

use crate::config::{blend, hex_rgb, Config};
use crate::player::Snapshot;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::OnceLock;

// --------------------------------------------------------------------------- //
// Systemfonts
// --------------------------------------------------------------------------- //
pub fn fontdb() -> &'static fontdb::Database {
    static DB: OnceLock<fontdb::Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        db
    })
}

pub fn system_families() -> Vec<String> {
    let mut v: Vec<String> = fontdb()
        .faces()
        .flat_map(|f| f.families.iter().map(|(n, _)| n.clone()))
        .filter(|n| !n.starts_with('@'))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Fonts, die einspringen, wenn der gewählte Font ein Zeichen nicht kennt (♫, CJK, ...).
const FALLBACKS: &[&str] = &[
    "Segoe UI Symbol",
    "Yu Gothic UI",
    "Malgun Gothic",
    "Microsoft YaHei UI",
    "Microsoft JhengHei UI",
    "Nirmala UI",
    "Arial Unicode MS",
    "Segoe UI Historic",
    "DejaVu Sans",
];

pub struct Raster {
    pub w: usize,
    pub h: usize,
    pub xmin: f32,
    pub ymin: f32, // Unterkante relativ zur Grundlinie (y nach oben)
    pub adv: f32,
    pub data: Vec<u8>,
}

#[inline]
fn q(size: f32) -> u16 {
    (size * 4.0).round().clamp(4.0, 60000.0) as u16
}

pub struct Renderer {
    fonts: Vec<fontdue::Font>,
    by_key: HashMap<(String, bool), Option<usize>>,
    rast: HashMap<(usize, char, u16), Raster>,
    outl: HashMap<(usize, char, u16, u8), Raster>,
    glow_masks: HashMap<(usize, u8), Vec<u8>>,
}

impl Renderer {
    pub fn new() -> Self {
        Self {
            fonts: Vec::new(),
            by_key: HashMap::new(),
            rast: HashMap::new(),
            outl: HashMap::new(),
            glow_masks: HashMap::new(),
        }
    }

    fn load_face(&mut self, family: &str, bold: bool) -> Option<usize> {
        let key = (family.to_string(), bold);
        if let Some(v) = self.by_key.get(&key) {
            return *v;
        }
        let db = fontdb();
        let query = fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: if bold { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        let font = db.query(&query).and_then(|id| {
            db.with_face_data(id, |data, index| {
                fontdue::Font::from_bytes(
                    data,
                    fontdue::FontSettings { collection_index: index, ..Default::default() },
                )
                .ok()
            })
            .flatten()
        });
        let res = font.map(|f| {
            self.fonts.push(f);
            self.fonts.len() - 1
        });
        self.by_key.insert(key, res);
        res
    }

    pub fn primary(&mut self, family: &str, bold: bool) -> Option<usize> {
        self.load_face(family, bold)
            .or_else(|| self.load_face("Segoe UI", bold))
            .or_else(|| self.load_face("Arial", bold))
            .or_else(|| self.load_face("DejaVu Sans", bold))
    }

    fn pick(&mut self, primary: usize, ch: char) -> usize {
        if ch == ' ' || self.fonts[primary].lookup_glyph_index(ch) != 0 {
            return primary;
        }
        for fam in FALLBACKS {
            if let Some(id) = self.load_face(fam, false) {
                if self.fonts[id].lookup_glyph_index(ch) != 0 {
                    return id;
                }
            }
        }
        primary
    }

    fn raster(&mut self, font: usize, ch: char, size: f32) -> &Raster {
        let key = (font, ch, q(size));
        if self.rast.len() > 6000 {
            self.rast.clear();
        }
        let fonts = &self.fonts;
        self.rast.entry(key).or_insert_with(|| {
            let (m, data) = fonts[font].rasterize(ch, key.2 as f32 / 4.0);
            Raster { w: m.width, h: m.height, xmin: m.xmin as f32, ymin: m.ymin as f32, adv: m.advance_width, data }
        })
    }

    /// (ascent, descent (positiv), Zeilenhöhe)
    fn vmetrics(&self, font: usize, size: f32) -> (f32, f32, f32) {
        match self.fonts[font].horizontal_line_metrics(size) {
            Some(m) => (m.ascent, -m.descent, m.new_line_size.max(m.ascent - m.descent)),
            None => (size * 0.9, size * 0.25, size * 1.2),
        }
    }

    fn outline_raster(&mut self, font: usize, ch: char, size: f32, ow: u8, offsets: &[(i32, i32)]) -> &Raster {
        let key = (font, ch, q(size), ow);
        if self.outl.len() > 6000 {
            self.outl.clear();
        }
        if !self.outl.contains_key(&key) {
            let base = self.raster(font, ch, size);
            let r = offsets.iter().map(|(x, y)| x.abs().max(y.abs())).max().unwrap_or(0) as usize;
            let (nw, nh) = (base.w + 2 * r, base.h + 2 * r);
            let mut data = vec![0u8; nw * nh];
            for &(ox, oy) in offsets {
                for j in 0..base.h {
                    for i in 0..base.w {
                        let v = base.data[j * base.w + i];
                        if v == 0 {
                            continue;
                        }
                        let dx = (i + r) as i32 + ox;
                        let dy = (j + r) as i32 + oy;
                        let idx = dy as usize * nw + dx as usize;
                        if v > data[idx] {
                            data[idx] = v;
                        }
                    }
                }
            }
            let out = Raster { w: nw, h: nh, xmin: base.xmin - r as f32, ymin: base.ymin - r as f32, adv: base.adv, data };
            self.outl.insert(key, out);
        }
        &self.outl[&key]
    }

    fn glow_mask(&mut self, d: usize, core_pct: u8) -> &Vec<u8> {
        if self.glow_masks.len() > 300 {
            self.glow_masks.clear();
        }
        self.glow_masks.entry((d, core_pct)).or_insert_with(|| {
            let core = core_pct as f32 / 100.0;
            let r = d as f32 / 2.0;
            let mut m = Vec::with_capacity(d * d);
            for yy in 0..d {
                let dy = (yy as f32 + 0.5 - r) / r;
                for xx in 0..d {
                    let dx = (xx as f32 + 0.5 - r) / r;
                    m.push((255.0 * glow_profile((dx * dx + dy * dy).sqrt(), core) + 0.5) as u8);
                }
            }
            m
        })
    }
}

/// Deckkraft 0..1 bei normierter Entfernung d: innen (bis `core`) voll, danach glatt bis 0.
pub fn glow_profile(d: f32, core: f32) -> f32 {
    if d >= 1.0 {
        0.0
    } else if d <= core {
        1.0
    } else {
        let t = (d - core) / (1.0 - core);
        0.5 * (1.0 + (PI * t).cos())
    }
}

// --------------------------------------------------------------------------- //
// Welche Zeilen werden angezeigt? (1:1 aus Overlay.compute)
// --------------------------------------------------------------------------- //
pub type ShownLines = Vec<(String, bool)>;

pub fn active_index(cfg: &Config, s: &Snapshot) -> Option<isize> {
    let lines = s.lines.as_ref()?;
    let pos = s.pos_ms + cfg.sync_offset_ms as f64;
    Some(lines.partition_point(|(t, _)| (*t as f64) <= pos) as isize - 1)
}

pub fn compute(cfg: &Config, s: &Snapshot) -> Option<ShownLines> {
    if !cfg.visible {
        return None;
    }
    let status_only = || {
        if cfg.show_status && !s.status.is_empty() {
            Some(vec![(s.status.clone(), false)])
        } else {
            None
        }
    };
    if s.key.is_none() {
        return status_only();
    }
    if !s.playing && cfg.hide_when_paused {
        return None;
    }
    let Some(lines) = s.lines.as_ref().filter(|l| !l.is_empty()) else { return status_only() };
    let idx = active_index(cfg, s).unwrap_or(-1);
    let text = |i: isize| {
        let t = &lines[i as usize].1;
        if t.is_empty() { "♫".to_string() } else { t.clone() }
    };
    if cfg.active_only {
        return if idx >= 0 && (idx as usize) < lines.len() { Some(vec![(text(idx), true)]) } else { status_only() };
    }
    let mut shown = Vec::new();
    for i in (idx - cfg.lines_before as isize)..=(idx + cfg.lines_after as isize) {
        if i == idx && idx >= 0 {
            shown.push((text(i), true));
        } else if i >= 0 && (i as usize) < lines.len() {
            shown.push((text(i), false));
        } else if i == idx && idx == -1 {
            shown.push(("♫".to_string(), true));
        }
    }
    if shown.is_empty() { None } else { Some(shown) }
}

// --------------------------------------------------------------------------- //
// Layout
// --------------------------------------------------------------------------- //
pub struct Glyph {
    pub ch: char,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub font: usize,
    pub color: [u8; 3],
    pub phase: usize,
    pub current: bool,
    pub adv: f32,
    pub glow_r: f32,
}

pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// Zusatzrand für den Glow (das Fenster ist um 2*gm größer als der Textbereich)
    pub gm: i32,
    pub win_x: i32,
    pub win_y: i32,
    pub glyphs: Vec<Glyph>,
    pub bbox: Option<[f32; 4]>,
}

fn split_anchor(a: &str) -> (&str, &str) {
    if a == "center" {
        return ("middle", "center");
    }
    a.split_once('_').unwrap_or(("bottom", "center"))
}

pub fn layout(r: &mut Renderer, cfg: &Config, lines: &[(String, bool)], sw: i32, sh: i32, dpi: f32) -> Option<Layout> {
    let pt2px = dpi / 72.0;
    let base = cfg.font_size as f32 * pt2px;
    let big = base.max((base * cfg.current_scale as f32 / 100.0).floor());
    let width = ((sw as f32 * cfg.width_pct as f32 / 100.0) as i32).max(200);
    let pad = 14.0f32;
    let (v, h) = split_anchor(&cfg.anchor);

    // Platz rund um den Text für Animationen, Outline und Slide-Transition
    let anim = cfg.word_animation.as_str();
    let trans = cfg.line_transition.as_str();
    let amount = cfg.wave_amount.max(0.0);
    let ow = if cfg.outline { cfg.outline_width.clamp(1, 8) } else { 0 };
    let mut vext = ow as f32 + 4.0;
    if trans == "slide_up" || trans == "slide_down" {
        vext += 18.0 * dpi / 96.0;
    }
    if matches!(anim, "wave" | "bounce" | "slide" | "lift") {
        vext += amount;
    }
    if anim == "pulse" {
        vext += big * 0.3;
    }
    let vext = vext.ceil();
    let hext = (ow as f32 + 2.0 + if anim == "sway" { amount * 0.45 } else { 0.0 }).ceil();
    let pad_x = pad + hext;

    let (tx, _) = match h {
        "left" => (pad_x, ()),
        "right" => (width as f32 - pad_x, ()),
        _ => (width as f32 / 2.0, ()),
    };

    struct LineData {
        chars: Vec<Vec<(char, usize, f32)>>, // pro Wort: (Zeichen, Font, Breite)
        widths: Vec<f32>,
        space_w: f32,
        line_w: f32,
        size: f32,
        current: bool,
        lh: f32,
        pitch: f32,
        color: [u8; 3],
    }
    let mut data: Vec<LineData> = Vec::new();
    let mut total_chars = 0usize;
    for (text, current) in lines {
        let text = if text.is_empty() { "♫" } else { text.as_str() };
        let size = if *current { big } else { base };
        let bold = *current && cfg.bold_current;
        let primary = r.primary(&cfg.font_family, bold)?;
        let words: Vec<&str> = {
            let w: Vec<&str> = text.split_whitespace().collect();
            if w.is_empty() { vec![text] } else { w }
        };
        let mut chars = Vec::new();
        let mut widths = Vec::new();
        for w in &words {
            let mut cv = Vec::new();
            let mut sum = 0.0;
            for ch in w.chars() {
                let f = r.pick(primary, ch);
                let adv = r.raster(f, ch, size).adv.max(1.0);
                sum += adv;
                cv.push((ch, f, adv));
                total_chars += 1;
            }
            widths.push(sum.max(1.0));
            chars.push(cv);
        }
        let space_w = r.raster(primary, ' ', size).adv;
        let line_w = widths.iter().sum::<f32>() + space_w * (words.len().saturating_sub(1)) as f32;
        let (asc, desc, nl) = r.vmetrics(primary, size);
        let pitch = (size * 1.25 + 6.0).max(nl + 4.0);
        let color = hex_rgb(if *current { &cfg.color_current } else { &cfg.color_other });
        data.push(LineData { chars, widths, space_w, line_w, size, current: *current, lh: asc + desc, pitch, color });
    }

    let mut total_height: f32 = data.iter().map(|l| l.pitch).sum::<f32>() + pad * 2.0 + vext * 2.0;
    let mut y = pad + vext;
    let mut glyphs = Vec::new();
    let mut global_char = 0usize;
    let mut wrapped_total = 0.0;
    let glow_size = cfg.glow_size.clamp(50, 200) as f32;
    let grad = (hex_rgb(&cfg.gradient_start), hex_rgb(&cfg.gradient_end));

    for l in &data {
        let line_width = width as f32 - 2.0 * pad_x;
        let line_start_x = match h {
            "left" => tx,
            "right" => tx - l.line_w.min(line_width),
            _ => tx - l.line_w.min(line_width) / 2.0,
        };
        let (wrap_left, wrap_right) = (pad_x, width as f32 - pad_x);
        let mut x = line_start_x;
        let mut line_y = y;
        let mut wrap_extra = 0.0;
        let mut local = 0usize;
        for (wi, word) in l.chars.iter().enumerate() {
            if x != line_start_x && x + l.widths[wi] > wrap_right {
                x = wrap_left;
                line_y += l.pitch;
                wrap_extra += l.pitch;
            }
            for &(ch, font, adv) in word {
                let color = if cfg.gradient {
                    blend(grad.0, grad.1, global_char as f32 / (total_chars.max(2) - 1) as f32)
                } else {
                    l.color
                };
                if x + adv > wrap_right && x > wrap_left {
                    x = wrap_left;
                    line_y += l.pitch;
                    wrap_extra += l.pitch;
                }
                let glow_r = if cfg.glow { (adv.max(l.lh) * 0.62 * glow_size / 100.0).max(10.0) } else { 0.0 };
                glyphs.push(Glyph { ch, x, y: line_y, size: l.size, font, color, phase: local, current: l.current, adv, glow_r });
                x += adv;
                global_char += 1;
                local += 1;
            }
            x += l.space_w;
            local += 1;
        }
        y += l.pitch + wrap_extra;
        wrapped_total += wrap_extra;
    }
    total_height += wrapped_total;
    let height = total_height.max(40.0) as i32;

    let mut bbox: Option<[f32; 4]> = None;
    for (g, _) in glyphs.iter().zip(0..) {
        let lh = r.vmetrics(g.font, g.size);
        let b = [g.x, g.y, g.x + g.adv, g.y + lh.0 + lh.1];
        bbox = Some(match bbox {
            None => b,
            Some(o) => [o[0].min(b[0]), o[1].min(b[1]), o[2].max(b[2]), o[3].max(b[3])],
        });
    }

    let max_r = glyphs.iter().map(|g| g.glow_r).fold(0.0f32, f32::max);
    let gm = if cfg.glow { (max_r * 1.15 + amount + 8.0).ceil() as i32 } else { 0 };

    let (mx, my) = (cfg.margin_x, cfg.margin_y);
    let win_x = match h {
        "left" => mx,
        "right" => sw - width - mx,
        _ => (sw - width) / 2,
    };
    let win_y = match v {
        "top" => my - vext as i32,
        "middle" => (sh - height) / 2,
        _ => sh - height - my + vext as i32,
    };
    Some(Layout { width, height, gm, win_x, win_y, glyphs, bbox })
}

// --------------------------------------------------------------------------- //
// Zeichnen
// --------------------------------------------------------------------------- //
pub struct Frame {
    pub w: i32,
    pub h: i32,
    pub bgra: Vec<u8>,
}

#[inline]
fn put(buf: &mut [u8], idx: usize, c: [u8; 3], a: u32) {
    if a == 0 {
        return;
    }
    let ia = 255 - a;
    buf[idx] = ((c[2] as u32 * a + buf[idx] as u32 * ia + 127) / 255) as u8;
    buf[idx + 1] = ((c[1] as u32 * a + buf[idx + 1] as u32 * ia + 127) / 255) as u8;
    buf[idx + 2] = ((c[0] as u32 * a + buf[idx + 2] as u32 * ia + 127) / 255) as u8;
    buf[idx + 3] = (a + (buf[idx + 3] as u32 * ia + 127) / 255) as u8;
}

/// Maske mit Sub-Pixel-Position (bilinear) einblenden -> weiche Bewegung bei Animationen.
fn blit_mask(buf: &mut [u8], bw: i32, bh: i32, data: &[u8], mw: i32, mh: i32, x: f32, y: f32, color: [u8; 3], alpha: f32) {
    let (xf, yf) = (x.floor(), y.floor());
    let (fx, fy) = (x - xf, y - yf);
    let (x0, y0) = (xf as i32, yf as i32);
    let s = |i: i32, j: i32| -> f32 {
        if i < 0 || j < 0 || i >= mw || j >= mh { 0.0 } else { data[(j * mw + i) as usize] as f32 }
    };
    for j in 0..=mh {
        let py = y0 + j;
        if py < 0 || py >= bh {
            continue;
        }
        for i in 0..=mw {
            let px = x0 + i;
            if px < 0 || px >= bw {
                continue;
            }
            let v = (1.0 - fx) * (1.0 - fy) * s(i, j)
                + fx * (1.0 - fy) * s(i - 1, j)
                + (1.0 - fx) * fy * s(i, j - 1)
                + fx * fy * s(i - 1, j - 1);
            let a = (v * alpha + 0.5) as u32;
            if a > 0 {
                put(buf, ((py * bw + px) * 4) as usize, color, a.min(255));
            }
        }
    }
}

fn outline_offsets(ow: i32) -> Vec<(i32, i32)> {
    let mut offs: Vec<(i32, i32)> = Vec::new();
    let mut rings = vec![(ow, if ow <= 2 { 8 } else { 12 })];
    if ow >= 3 {
        rings.push(((ow / 2).max(1), 8));
    }
    for (rad, n) in rings {
        for i in 0..n {
            let ang = 2.0 * PI * i as f32 / n as f32;
            let o = ((ang.cos() * rad as f32).round() as i32, (ang.sin() * rad as f32).round() as i32);
            if !offs.contains(&o) {
                offs.push(o);
            }
        }
    }
    offs
}

struct Gs {
    x: f32,
    y: f32,
    size: f32,
    color: [u8; 3],
    alpha: f32,
    scale: f32,
}

/// `clock`: laufende Zeit in s (für Wellen usw.), `since_transition`: s seit Zeilenwechsel.
pub fn draw(r: &mut Renderer, cfg: &Config, lay: &Layout, clock: f32, since_transition: f32, dpi: f32, pulse_color: [u8; 3], pulse_alpha: f32) -> Frame {
    let gm = lay.gm;
    let (fw, fh) = (lay.width + 2 * gm, lay.height + 2 * gm);
    let mut buf = vec![0u8; (fw * fh * 4) as usize];
    let off = gm as f32;

    let anim = cfg.word_animation.as_str();
    let speed = cfg.wave_speed.max(0.1);
    let amount = cfg.wave_amount;
    let stagger = cfg.letter_stagger.max(0.0) / 1000.0;
    let tms = cfg.transition_ms.max(50) as f32 / 1000.0;
    let t = (since_transition / tms).clamp(0.0, 1.0);
    let ease = 1.0 - (1.0 - t).powi(3);
    let slide = 18.0 * dpi / 96.0;
    let transition_y = match cfg.line_transition.as_str() {
        "slide_up" => (1.0 - ease) * slide,
        "slide_down" => -(1.0 - ease) * slide,
        _ => 0.0,
    };
    let lighten = if cfg.glow { cfg.glow_letter_lighten.clamp(0, 100) as f32 / 100.0 } else { 0.0 };

    // Hintergrundbox
    if cfg.background {
        if let Some(b) = lay.bbox {
            let c = hex_rgb(&cfg.background_color);
            let (x0, y0) = ((b[0] - 12.0 + off).floor().max(0.0) as i32, (b[1] - 8.0 + off).floor().max(0.0) as i32);
            let (x1, y1) = (((b[2] + 12.0 + off).ceil() as i32).min(fw), ((b[3] + 8.0 + off).ceil() as i32).min(fh));
            for py in y0..y1 {
                for px in x0..x1 {
                    put(&mut buf, ((py * fw + px) * 4) as usize, c, 255);
                }
            }
        }
    }

    // Zustand jedes Zeichens (Animation)
    let mut states: Vec<Option<Gs>> = Vec::with_capacity(lay.glyphs.len());
    for g in &lay.glyphs {
        let phase = clock * speed + g.phase as f32 * stagger;
        let (mut dx, mut dy, mut scale, mut color, mut alpha) = (0.0f32, 0.0f32, 1.0f32, g.color, 1.0f32);
        match anim {
            "wave" => dy = phase.sin() * amount,
            "bounce" => dy = -phase.sin().abs() * amount,
            "pulse" => scale = 1.0 + (phase.sin() + 1.0) * 0.07,
            "fade" => color = blend([8, 8, 16], g.color, (phase.sin() + 1.0) * 0.5),
            "slide" => dy = (1.0 - (phase.sin() + 1.0) * 0.5) * amount,
            "sway" => dx = phase.sin() * (amount * 0.45).max(1.0),
            "lift" => dy = -((phase.sin() + 1.0) * 0.5) * amount,
            "typewriter" => {
                let cps = (speed * 8.0).max(2.0);
                let reveal = (since_transition * cps) as i64 + 1 - g.phase as i64;
                if reveal <= 0 {
                    states.push(None);
                    continue;
                }
            }
            _ => {}
        }
        if cfg.line_transition == "fade" && g.current {
            alpha = ease;
        }
        if lighten > 0.0 {
            color = blend(color, [255, 255, 255], lighten);
        }
        // Pulse wird separat nach dem kompletten Text-/Glow-Rendering überlagert.
        states.push(Some(Gs { x: g.x + dx + off, y: g.y + dy + transition_y + off, size: g.size * scale, color, alpha, scale }));
    }

    // 1) Glow (hinter allem)
    if cfg.glow {
        let peak = (cfg.glow_opacity.clamp(10, 100) as f32 / 100.0).clamp(0.1, 1.0);
        let core = cfg.glow_core.clamp(0, 80) as u8;
        let fixed = hex_rgb(&cfg.glow_color);
        for (g, st) in lay.glyphs.iter().zip(&states) {
            let Some(st) = st else { continue };
            if g.glow_r <= 0.0 {
                continue;
            }
            let (asc, desc, _) = r.vmetrics(g.font, st.size);
            let adv = r.raster(g.font, g.ch, st.size).adv;
            let (cx, cy) = (st.x + adv / 2.0, st.y + (asc + desc) / 2.0);
            let rad = (g.glow_r * st.scale).max(10.0);
            let d = (rad * 2.0).round().max(2.0) as usize;
            let col = if cfg.glow_color_mode == "fixed" {
                fixed
            } else if anim == "fade" {
                st.color // Fade-Farbe folgt dem Buchstaben, aber ohne Aufhellung
            } else {
                g.color
            };
            let mask = r.glow_mask(d, core).clone();
            let (px0, py0) = ((cx - d as f32 / 2.0).round() as i32, (cy - d as f32 / 2.0).round() as i32);
            for j in 0..d as i32 {
                let py = py0 + j;
                if py < 0 || py >= fh {
                    continue;
                }
                for i in 0..d as i32 {
                    let px = px0 + i;
                    if px < 0 || px >= fw {
                        continue;
                    }
                    let a = (mask[j as usize * d + i as usize] as f32 * peak * st.alpha + 0.5) as u32;
                    put(&mut buf, ((py * fw + px) * 4) as usize, col, a);
                }
            }
        }
    }

    // 2) Outline
    if cfg.outline {
        let ow = cfg.outline_width.clamp(1, 8);
        let offs = outline_offsets(ow);
        let oc = hex_rgb(&cfg.outline_color);
        for (g, st) in lay.glyphs.iter().zip(&states) {
            let Some(st) = st else { continue };
            let (asc, _, _) = r.vmetrics(g.font, st.size);
            let ras = r.outline_raster(g.font, g.ch, st.size, ow as u8, &offs);
            let x = st.x + ras.xmin;
            let y = st.y + asc - (ras.ymin + ras.h as f32);
            blit_mask(&mut buf, fw, fh, &ras.data, ras.w as i32, ras.h as i32, x, y, oc, 255.0 * st.alpha);
        }
    }

    // 3) Text
    for (g, st) in lay.glyphs.iter().zip(&states) {
        let Some(st) = st else { continue };
        let (asc, _, _) = r.vmetrics(g.font, st.size);
        let ras = r.raster(g.font, g.ch, st.size);
        if ras.w == 0 || ras.h == 0 {
            continue;
        }
        let x = st.x + ras.xmin;
        let y = st.y + asc - (ras.ymin + ras.h as f32);
        blit_mask(&mut buf, fw, fh, &ras.data, ras.w as i32, ras.h as i32, x, y, st.color, 255.0 * st.alpha);
    }

    // 4) Pulse: exakt dieselbe Center-/Radius-/Mask-Logik wie der normale Glow,
    // aber mit eigener Farbe/Strength und einem etwas größeren Radius.
    if pulse_alpha > 0.0 {
        let strength = cfg.pulse_strength.clamp(0.0, 300.0) / 100.0;
        let peak = (0.90 * pulse_alpha.clamp(0.0, 1.0) * strength).clamp(0.0, 1.0);
        if peak > 0.0 {
            let core = cfg.glow_core.clamp(0, 80) as u8;
            for (g, st) in lay.glyphs.iter().zip(&states) {
                let Some(st) = st else { continue; };
                // 1:1 vom normalen Glow übernommen: Center anhand advance + vmetrics.
                let (asc, desc, _) = r.vmetrics(g.font, st.size);
                let adv = r.raster(g.font, g.ch, st.size).adv;
                let (cx, cy) = (st.x + adv / 2.0, st.y + (asc + desc) / 2.0);
                // Falls Glow deaktiviert ist, Radius analog zu dessen Layout-Berechnung.
                let base_rad = if g.glow_r > 0.0 { g.glow_r * st.scale }
                    else {
                        (g.adv.max(g.size) * 0.62 * cfg.glow_size.clamp(50, 200) as f32 / 100.0)
                        .max(10.0) * st.scale
                    };
                // Pulse immer etwas größer als der normale Glow.
                let pulse_rad = (base_rad * 1.12).max(10.0);
                let d = (pulse_rad * 2.0).round().max(2.0) as usize;
                let mask = r.glow_mask(d, core).clone();
                let (px0, py0) = ((cx - d as f32 / 2.0).round() as i32, (cy - d as f32 / 2.0).round() as i32);
                for j in 0..d as i32 {
                    let py = py0 + j;
                    if py < 0 || py >= fh { continue; }
                    for i in 0..d as i32 {
                        let px = px0 + i;
                        if px < 0 || px >= fw { continue; }
                        let a = (mask[j as usize * d + i as usize] as f32 * peak * st.alpha + 0.5) as u32;
                        if a > 0 { put(&mut buf, ((py * fw + px) * 4) as usize, pulse_color, a); }
                    }
                }
            }
        }
    }

    Frame { w: fw, h: fh, bgra: buf }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dump(name: &str, cfg: &Config, clock: f32, since: f32) {
        let mut r = Renderer::new();
        let lines: ShownLines = vec![
            ("This is the previous line".into(), false),
            ("Hello wonderful world ♫ of lyrics".into(), true),
            ("And the next line follows here".into(), false),
        ];
        let lay = layout(&mut r, cfg, &lines, 1600, 900, 96.0).expect("layout");
        let f = draw(&mut r, cfg, &lay, clock, since, 96.0, [255, 255, 255], 0.0);
        let mut raw = Vec::new();
        raw.extend_from_slice(&(f.w as u32).to_le_bytes());
        raw.extend_from_slice(&(f.h as u32).to_le_bytes());
        raw.extend_from_slice(&f.bgra);
        std::fs::write(format!("/tmp/{name}.raw"), raw).unwrap();
    }

    #[test]
    fn render_variants() {
        let mut c = Config::default();
        c.font_family = "DejaVu Sans".into();
        c.width_pct = 50;
        dump("plain", &c, 0.0, 10.0);
        let mut g = c.clone();
        g.glow = true;
        g.outline = true;
        g.outline_width = 3;
        g.gradient = true;
        g.background = true;
        g.background_color = "#202030".into();
        dump("glow", &g, 0.0, 10.0);
        let mut w = c.clone();
        w.word_animation = "wave".into();
        w.glow = true;
        dump("wave", &w, 0.7, 10.0);
        let mut left = c.clone();
        left.anchor = "top_left".into();
        left.width_pct = 20;
        dump("wrap_left", &left, 0.0, 10.0);
    }
}

}

#[path = "Overlay.rs"]
#[allow(non_snake_case)]
mod Overlay;
mod navbar;
mod equalizer;

// Kein Konsolenfenster (wie pythonw.exe)


use config::Config;
use player::Player;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Zentrale Registrierung der Funktionsbereiche und ihrer Config-Kategorien.
/// Neue unabhängige Funktionen können hier ergänzt und anschließend als eigenes Modul
/// mit eigener Config-Oberfläche eingebunden werden.
pub const FUNCTION_OVERLAY: &str = "Overlay";
pub const FUNCTION_EQUALIZER: &str = "Equalizer";
pub const OVERLAY_CONFIG_CATEGORIES: &[&str] = &[
    "Text & Position",
    "Animations",
    "Appearance",
    "Behavior",
];

/// Von allen Threads geteilter Zustand (ersetzt die State-/Config-Dateien der Python-Version,
/// weil App und Overlay jetzt im selben Prozess laufen).
pub struct Shared {
    pub cfg: Mutex<Config>,
    pub player: Arc<Player>,
    /// Config wurde geändert und muss gespeichert werden
    pub dirty: AtomicBool,
    pub hotkey_error: Mutex<String>,
    pub audio: Mutex<audio_detect::AudioState>,
}

#[cfg(windows)]
fn set_dpi_awareness() {
    use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
#[cfg(not(windows))]
fn set_dpi_awareness() {}

fn load_app_icon() -> Option<eframe::egui::IconData> {
    let path = config::base_dir().join("lyrify_icon.png");
    let image = image::open(path).ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    Some(eframe::egui::IconData { rgba: image.into_raw(), width, height })
}

fn main() -> eframe::Result {
    set_dpi_awareness();

    let player = Player::new();
    player.spawn();
    let shared = Arc::new(Shared {
        cfg: Mutex::new(config::load_config()),
        player,
        dirty: AtomicBool::new(false),
        hotkey_error: Mutex::new(String::new()),
        audio: Mutex::new(audio_detect::AudioState::default()),
    });

    audio_detect::start_loopback(shared.clone());
    {
        let s = shared.clone();
        std::thread::spawn(move || Overlay::overlay_runtime::run(s));
    }
    {
        let s = shared.clone();
        std::thread::spawn(move || hotkeys::run(s));
    }
    {
        // Config entprellt speichern
        let s = shared.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(150));
            if s.dirty.swap(false, Ordering::Relaxed) {
                let cfg = s.cfg.lock().unwrap().clone();
                config::save_config(&cfg);
            }
        });
    }

    let icon = load_app_icon();
    let mut viewport = eframe::egui::ViewportBuilder::default()
            .with_title("Lyrify")
            .with_inner_size([1120.0, 790.0])
            .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = icon { viewport = viewport.with_icon(icon); }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let result = eframe::run_native(
        "Lyrify",
        options,
        Box::new(move |cc| Ok(Box::new(Overlay::SettingsApp::new(cc, shared.clone())))),
    );
    result
}