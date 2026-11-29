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
    pub close_action: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            visible: true,
            anchor: "bottom_center".into(),
            margin_x: 40,
            margin_y: 80,
            width_pct: 60,
            font_family: "Segoe UI".into(),
            font_size: 26,
            current_scale: 125,
            bold_current: true,
            lines_before: 1,
            lines_after: 2,
            color_current: "#1DB954".into(),
            color_other: "#FFFFFF".into(),
            opacity: 100,
            outline: false,
            outline_width: 2,
            outline_color: "#000000".into(),
            background: false,
            background_color: "#000000".into(),
            sync_offset_ms: 0,
            hide_when_paused: true,
            show_status: true,
            active_only: false,
            line_transition: "slide_up".into(),
            transition_ms: 350,
            word_animation: "none".into(),
            wave_amount: 8.0,
            wave_speed: 2.5,
            letter_stagger: 120.0,
            animation_phase: 0.65,
            glow: false,
            glow_mode: "smooth".into(),
            glow_color_mode: "letter".into(),
            glow_color: "#7B5CFF".into(),
            glow_size: 100,
            glow_core: 30,
            glow_opacity: 90,
            glow_letter_lighten: 60,
            gradient: false,
            gradient_start: "#00D4FF".into(),
            gradient_end: "#A855F7".into(),
            pulse_on_kick: false,
            pulse_random_color: false,
            pulse_color: "#FFFFFF".into(),
            pulse_strength: 50.0,
            pulse_threshold_db: -18.0,
            pulse_cooldown_ms: 180,
            hotkey_toggle: "f8".into(),
            hotkey_settings: "f9".into(),
            close_action: "minimize".into(),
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
    base_dir().join("lyrics_overlay_config.json")
}

pub fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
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
const UA: &str = "LyricsOverlay/1.0 (personal use)";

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

mod overlay {
//! Overlay-Thread: besitzt das klickdurchlässige Fenster und zeichnet die Lyrics.
//! Ein einziges Layered-Window mit echtem Per-Pixel-Alpha (UpdateLayeredWindow) - Text,
//! Outline, Glow und Hintergrund liegen darin, kein Color-Key und kein zweites Glow-Fenster.

use crate::render::{self, Layout, Renderer, ShownLines};
use crate::Shared;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use windows::core::w;
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteObject, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::GetDpiForSystem;
    use windows::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
    }

    pub struct LayeredWindow {
        hwnd: HWND,
        memdc: HDC,
        dib: Option<HBITMAP>,
        bits: *mut c_void,
        size: (i32, i32),
        pub visible: bool,
    }

    impl LayeredWindow {
        pub fn new() -> windows::core::Result<Self> {
            unsafe {
                let hinst = GetModuleHandleW(None)?;
                let class = w!("LyricsOverlayWindow");
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wnd_proc),
                    hInstance: hinst.into(),
                    lpszClassName: class,
                    ..Default::default()
                };
                RegisterClassW(&wc);
                // LAYERED | TRANSPARENT (Klicks gehen durch) | TOOLWINDOW (nicht in der Taskleiste)
                // | NOACTIVATE (klaut nie den Fokus vom Spiel) | TOPMOST
                let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
                let hwnd = CreateWindowExW(ex, class, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, hinst, None)?;
                let memdc = CreateCompatibleDC(None);
                Ok(Self { hwnd, memdc, dib: None, bits: std::ptr::null_mut(), size: (0, 0), visible: false })
            }
        }

        fn ensure_dib(&mut self, w: i32, h: i32) -> windows::core::Result<()> {
            if self.size == (w, h) && self.dib.is_some() {
                return Ok(());
            }
            unsafe {
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h, // negativ = top-down
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits: *mut c_void = std::ptr::null_mut();
                let hbm = CreateDIBSection(self.memdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
                SelectObject(self.memdc, HGDIOBJ(hbm.0));
                if let Some(old) = self.dib.replace(hbm) {
                    let _ = DeleteObject(HGDIOBJ(old.0));
                }
                self.bits = bits;
                self.size = (w, h);
            }
            Ok(())
        }

        /// `bgra`: vormultipliziert, w*h*4 Bytes. `alpha`: Gesamtdeckkraft 0..255.
        pub fn update(&mut self, bgra: &[u8], x: i32, y: i32, w: i32, h: i32, alpha: u8) -> windows::core::Result<()> {
            self.ensure_dib(w, h)?;
            unsafe {
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), self.bits as *mut u8, (w * h * 4) as usize);
                let pt = POINT { x, y };
                let sz = SIZE { cx: w, cy: h };
                let src = POINT { x: 0, y: 0 };
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                UpdateLayeredWindow(
                    self.hwnd,
                    None,
                    Some(&pt),
                    Some(&sz),
                    self.memdc,
                    Some(&src),
                    COLORREF(0),
                    Some(&blend),
                    ULW_ALPHA,
                )?;
                if !self.visible {
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    self.visible = true;
                }
            }
            Ok(())
        }

        pub fn hide(&mut self) {
            if self.visible {
                unsafe {
                    let _ = ShowWindow(self.hwnd, SW_HIDE);
                }
                self.visible = false;
            }
        }

        /// Im Vordergrund halten, ohne zu aktivieren und ohne andere Fenster anzufassen.
        pub fn keep_topmost(&self) {
            unsafe {
                let _ = SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE);
            }
        }

        pub fn pump(&self) {
            unsafe {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }

    pub fn screen_size() -> (i32, i32) {
        unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }
    }

    pub fn dpi() -> f32 {
        unsafe { GetDpiForSystem() as f32 }
    }
}

#[cfg(not(windows))]
mod win {
    pub struct LayeredWindow {
        pub visible: bool,
    }
    impl LayeredWindow {
        pub fn new() -> Result<Self, String> {
            Ok(Self { visible: false })
        }
        pub fn update(&mut self, _b: &[u8], _x: i32, _y: i32, _w: i32, _h: i32, _a: u8) -> Result<(), String> {
            self.visible = true;
            Ok(())
        }
        pub fn hide(&mut self) {
            self.visible = false;
        }
        pub fn keep_topmost(&self) {}
        pub fn pump(&self) {}
    }
    pub fn screen_size() -> (i32, i32) {
        (1920, 1080)
    }
    pub fn dpi() -> f32 {
        96.0
    }
}

pub fn run(shared: Arc<Shared>) {
    let mut window = match win::LayeredWindow::new() {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Overlay-Fenster konnte nicht erstellt werden: {e:?}");
            return;
        }
    };
    let mut renderer = Renderer::new();
    let start = Instant::now();

    let mut shown = false;
    let mut last_input: Option<(crate::config::Config, ShownLines)> = None;
    let mut layout: Option<Layout> = None;
    let mut last_akey: Option<(Option<String>, isize, Option<String>)> = None;
    let mut transition_start = Instant::now();
    let mut settled = false;
    let mut last_lift = Instant::now();
    // Pulse-Farbe wird aus der Appearance-Einstellung übernommen.

    loop {
        window.pump();
        let cfg = shared.cfg.lock().unwrap().clone();
        let snap = shared.player.snapshot();
        let lines = render::compute(&cfg, &snap);

        // Pulse wird nur durch einen WASAPI-Bass/Kick-Trigger gestartet.
        let audio = shared.audio.lock().unwrap().clone();
        let pulse_color = if cfg.pulse_random_color { audio.pulse_color } else { crate::config::hex_rgb(&cfg.pulse_color) };
        // Zeitliche Hüllkurve; die eigentliche Intensität wird beim Glyph-Rendering
        // angewendet. 100 % Strength entspricht dort bis zu 90 % Deckkraft im Zentrum.
        let pulse_alpha = if cfg.pulse_on_kick {
            audio.last_kick.map(|kick| {
                let age = kick.elapsed().as_secs_f32();
                if age < 0.055 { age / 0.055 }
                else if age < 0.36 { (1.0 - (age - 0.055) / 0.305).powi(2) }
                else { 0.0 }
            }).unwrap_or(0.0)
        } else { 0.0 };

        // Übergangs-Animation nur neu starten, wenn sich die aktive Zeile wirklich ändert.
        let active_text = lines.as_ref().and_then(|l| l.iter().find(|(_, cur)| *cur).map(|(t, _)| t.clone()));
        let akey = (snap.key.clone(), render::active_index(&cfg, &snap).unwrap_or(-1), active_text);
        if last_akey.as_ref() != Some(&akey) {
            last_akey = Some(akey);
            transition_start = Instant::now();
            settled = false;
        }

        let mut animating = false;
        match lines {
            None => {
                if shown {
                    window.hide();
                    shown = false;
                    last_input = None;
                }
            }
            Some(lines) => {
                if !shown {
                    shown = true;
                    last_input = None;
                }
                let dpi = win::dpi();
                let since = transition_start.elapsed().as_secs_f32();
                let tms = cfg.transition_ms.max(50) as f32 / 1000.0;
                let transition_active = cfg.line_transition != "none" && since < tms;
                animating = cfg.word_animation != "none" || transition_active || pulse_alpha > 0.0;

                let changed = match &last_input {
                    Some((c, l)) => *c != cfg || *l != lines,
                    None => true,
                };
                if changed {
                    let (sw, sh) = win::screen_size();
                    layout = render::layout(&mut renderer, &cfg, &lines, sw, sh, dpi);
                    last_input = Some((cfg.clone(), lines));
                    settled = false;
                }
                if animating || !settled {
                    if let Some(lay) = &layout {
                        let frame = render::draw(&mut renderer, &cfg, lay, start.elapsed().as_secs_f32(), since, dpi, pulse_color, pulse_alpha);
                        let alpha = ((cfg.opacity.clamp(10, 100) as f32 / 100.0) * 255.0).round() as u8;
                        let _ = window.update(&frame.bgra, lay.win_x - lay.gm, lay.win_y - lay.gm, frame.w, frame.h, alpha);
                    }
                    settled = !animating;
                }
            }
        }

        if shown && last_lift.elapsed() > Duration::from_secs(5) {
            window.keep_topmost();
            last_lift = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(if animating { 16 } else { 60 }));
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

mod ui {
//! Einstellungsfenster (egui).

use crate::config::{hex_rgb, rgb_hex, save_config, Config};
use crate::render;
use crate::Shared;
use eframe::egui::{self, Color32, Key, RichText, Stroke};
use std::ops::RangeInclusive;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const BG: Color32 = Color32::from_rgb(0x0B, 0x0D, 0x12);
const SIDEBAR: Color32 = Color32::from_rgb(0x0F, 0x12, 0x19);
const CARD: Color32 = Color32::from_rgb(0x15, 0x1A, 0x24);
const ELEV: Color32 = Color32::from_rgb(0x1E, 0x24, 0x33);
const BORDER: Color32 = Color32::from_rgb(0x22, 0x29, 0x39);
const MUTED: Color32 = Color32::from_rgb(0x8C, 0x95, 0xAA);
const ACCENT: Color32 = Color32::from_rgb(0x8B, 0x7B, 0xFF);
const GREEN: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const AMBER: Color32 = Color32::from_rgb(0xF5, 0xC4, 0x51);
const RED: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x88);

const SIDEBAR_ORDER: &[(&str, i32)] = &[
    ("overview", 1),
    ("text", 2),
    ("animations", 3),
    ("appearance", 4),
    ("behavior", 5),
];




const OVERVIEW_ORDER: &[(&str, i32)] = &[
    ("now_playing", 1),
    ("overlay", 2),
    ("quick_access", 3),
];

const TEXT_ORDER: &[(&str, i32)] = &[
    ("position", 1),
    ("font", 2),
    ("colors", 3),
];

const ANIMATIONS_ORDER: &[(&str, i32)] = &[
    ("line_transition", 1),
    ("letter_animation", 2),
];



// Appearance card order: smaller numbers appear first. Equal values keep source order.
const APPEARANCE_ORDER: &[(&str, i32)] = &[
    ("glow", 1),
    ("pulse", 2),
    ("outline", 3),
    ("gradient", 4),
    ("transparency", 5),
    ("background", 6),
    
];


const BEHAVIOR_ORDER: &[(&str, i32)] = &[
    ("hotkeys", 1),
    ("playback", 2),
    ("window", 3),
];



#[derive(PartialEq, Clone, Copy)]
enum Page {
    Overview,
    Text,
    Anim,
    Look,
    Behavior,
}

const PAGES: &[(Page, &str)] = &[
    (Page::Overview, "Overview"),
    (Page::Text, "Text & Position"),
    (Page::Anim, "Animations"),
    (Page::Look, "Appearance"),
    (Page::Behavior, "Behavior"),
];

const ANCHORS: &[(&str, &str)] = &[
    ("top_left", "Top left"),
    ("top_center", "Top center"),
    ("top_right", "Top right"),
    ("middle_left", "Middle left"),
    ("center", "Screen center"),
    ("middle_right", "Middle right"),
    ("bottom_left", "Bottom left"),
    ("bottom_center", "Bottom center"),
    ("bottom_right", "Bottom right"),
];

pub struct SettingsApp {
    shared: Arc<Shared>,
    page: Page,
    families: Vec<String>,
    capturing: Option<&'static str>,
}

impl SettingsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Arc<Shared>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = ELEV;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        v.selection.bg_fill = ACCENT;
        v.hyperlink_color = ACCENT;
        cc.egui_ctx.set_visuals(v);
        load_windows_fonts(&cc.egui_ctx);
        Self { shared, page: Page::Overview, families: render::system_families(), capturing: None }
    }
}

/// Segoe UI + Symbol-Font zusätzlich in egui laden (Umlaute, ♫, Pfeile ...).
fn load_windows_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, file) in [("segoeui", "segoeui.ttf"), ("seguisym", "seguisym.ttf")] {
        let path = std::path::Path::new(r"C:\Windows\Fonts").join(file);
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                let list = fonts.families.entry(fam).or_default();
                if name == "segoeui" {
                    list.insert(0, name.into());
                } else {
                    list.push(name.into());
                }
            }
        }
    }
    ctx.set_fonts(fonts);
}

// --------------------------------------------------------------------------- //
// Widgets
// --------------------------------------------------------------------------- //
fn card(ui: &mut egui::Ui, title: &str, subtitle: Option<&str>, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(12.0)
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(16.0));
            if let Some(s) = subtitle {
                ui.label(RichText::new(s).color(MUTED).size(12.0));
            }
            ui.add_space(6.0);
            add(ui);
        });
    ui.add_space(12.0);
}

fn header(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).strong().size(26.0));
    ui.label(RichText::new(sub).color(MUTED));
    ui.add_space(14.0);
}

fn slider_i(ui: &mut egui::Ui, label: &str, v: &mut i32, range: RangeInclusive<i32>, suffix: &str) {
    ui.label(label);
    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(120.0);
    ui.add(egui::Slider::new(v, range).suffix(suffix));
    ui.add_space(4.0);
}

fn slider_f(ui: &mut egui::Ui, label: &str, v: &mut f32, range: RangeInclusive<f32>, step: f64, suffix: &str) {
    ui.label(label);
    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).max(120.0);
    ui.add(egui::Slider::new(v, range).step_by(step).suffix(suffix));
    ui.add_space(4.0);
}

fn color_row(ui: &mut egui::Ui, label: &str, hex: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut rgb = hex_rgb(hex);
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *hex = rgb_hex(rgb);
            }
            ui.label(RichText::new(hex.to_uppercase()).color(MUTED));
        });
    });
}

fn chips(ui: &mut egui::Ui, label: &str, cur: &mut String, options: &[(&str, &str)]) {
    ui.label(label);
    ui.horizontal_wrapped(|ui| {
        for (text, val) in options {
            if ui.selectable_label(cur == val, *text).clicked() {
                *cur = val.to_string();
            }
        }
    });
    ui.add_space(4.0);
}

fn switch(ui: &mut egui::Ui, label: &str, v: &mut bool, desc: Option<&str>) {
    ui.checkbox(v, label);
    if let Some(d) = desc {
        ui.label(RichText::new(d).color(MUTED).size(12.0));
    }
}

fn pretty_hotkey(v: &str) -> String {
    let parts: Vec<String> = v
        .split('+')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| {
            if p.len() <= 3 && (p.starts_with('f') || p.len() == 1) {
                p.to_uppercase()
            } else {
                let mut c = p.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect();
    if parts.is_empty() { "—".into() } else { parts.join(" + ") }
}

/// egui-Taste -> Name im Config-Format der Python-Version ("f8", "page up", "a" ...)
fn key_name(k: Key) -> String {
    let d = format!("{k:?}");
    match d.as_str() {
        "ArrowLeft" => "left".into(),
        "ArrowRight" => "right".into(),
        "ArrowUp" => "up".into(),
        "ArrowDown" => "down".into(),
        "PageUp" => "page up".into(),
        "PageDown" => "page down".into(),
        _ if d.starts_with("Num") && d.len() == 4 => d[3..].to_string(),
        _ => d.to_lowercase(),
    }
}

fn fmt_time(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl SettingsApp {
    fn hotkey_row(&mut self, ui: &mut egui::Ui, label: &str, which: &'static str, value: &mut String) {
        let capturing = self.capturing == Some(which);
        ui.horizontal(|ui| {
            ui.label(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = if capturing { "Taste drücken …  (Esc = Abbruch)".to_string() } else { pretty_hotkey(value) };
                if ui.button(text).clicked() {
                    self.capturing = Some(which);
                }
            });
        });
        if capturing {
            let mut result: Option<Option<String>> = None;
            ui.ctx().input(|i| {
                for e in &i.events {
                    if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                        if *key == Key::Escape {
                            result = Some(None);
                        } else {
                            let mut parts = Vec::new();
                            if modifiers.ctrl {
                                parts.push("ctrl".to_string());
                            }
                            if modifiers.alt {
                                parts.push("alt".to_string());
                            }
                            if modifiers.shift {
                                parts.push("shift".to_string());
                            }
                            parts.push(key_name(*key));
                            result = Some(Some(parts.join("+")));
                        }
                    }
                }
            });
            if let Some(r) = result {
                self.capturing = None;
                if let Some(combo) = r {
                    *value = combo;
                }
            }
        }
    }

    fn page_overview(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Overview", "Your lyrics overlay — everything at a glance.");
        let s = self.shared.player.snapshot();
        let has_song = s.key.is_some();
        card(ui, "Now playing", None, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    if has_song {
                        ui.label(RichText::new(&s.title).strong().size(20.0));
                        ui.label(RichText::new(&s.artist).color(MUTED));
                    } else {
                        ui.label(RichText::new("Kein Song erkannt").strong().size(20.0));
                        ui.label(RichText::new(&s.status).color(MUTED));
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (t, c) = if s.playing {
                        ("●  Playback", GREEN)
                    } else if has_song {
                        ("❚❚  Pausiert", AMBER)
                    } else {
                        ("○  Kein Player", MUTED)
                    };
                    ui.label(RichText::new(t).color(c).strong());
                });
            });
            ui.add_space(10.0);
            let frac = if s.dur_ms > 0.0 { (s.pos_ms / s.dur_ms).clamp(0.0, 1.0) as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(frac).fill(ACCENT).desired_height(8.0));
            ui.horizontal(|ui| {
                ui.label(RichText::new(fmt_time(s.pos_ms.min(s.dur_ms.max(0.0)))).color(MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(fmt_time(s.dur_ms)).color(MUTED));
                });
            });
            ui.add_space(8.0);
            egui::Frame::none().fill(ELEV).rounding(10.0).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("AKTUELLE ZEILE").size(10.0).color(MUTED).strong());
                let line = match (&s.lines, render::active_index(cfg, &s)) {
                    (Some(l), Some(i)) if i >= 0 && (i as usize) < l.len() => {
                        let t = &l[i as usize].1;
                        if t.is_empty() { "♫".to_string() } else { t.clone() }
                    }
                    (Some(_), _) => "♫".to_string(),
                    _ => "–".to_string(),
                };
                ui.label(RichText::new(line).size(17.0).strong().color(if s.lines.is_some() { ACCENT } else { MUTED }));
            });
        });
        card(ui, "Overlay", Some("Turns lyrics overlay on or off."), |ui| {
            switch(ui, "Show overlay", &mut cfg.visible, None);
            switch(ui, "Show active line only", &mut cfg.active_only, Some("Hides the lines before and after the current one."));
        });
        card(ui, "Quick access", None, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Adjust position").clicked() {
                    self.page = Page::Text;
                }
                if ui.button("Animations").clicked() {
                    self.page = Page::Anim;
                }
                if ui.button("Change hotkeys").clicked() {
                    self.page = Page::Behavior;
                }
            });
        });
        card(ui, "Good to know", None, |ui| {
            ui.label(
                RichText::new(
                    "Das Spiel muss im Fenster- oder Rahmenlos-Modus laufen – im „Exklusiven Vollbild“ kann \
                     kein Overlay darübergelegt werden. Die Settings werden automatisch gespeichert.",
                )
                .color(MUTED),
            );
        });
    }

    fn page_text(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Text & Position", "Where lyrics appear and how they look.");
        card(ui, "Position", None, |ui| {
            ui.label("Screen position");
            egui::Grid::new("anchors").spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, (val, name)) in ANCHORS.iter().enumerate() {
                    let sel = cfg.anchor == *val;
                    if ui.add_sized([110.0, 28.0], egui::SelectableLabel::new(sel, *name)).clicked() {
                        cfg.anchor = val.to_string();
                    }
                    if i % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            slider_i(ui, "Horizontal offset", &mut cfg.margin_x, 0..=800, " px");
            slider_i(ui, "Vertical offset", &mut cfg.margin_y, 0..=800, " px");
            slider_i(ui, "Overlay width", &mut cfg.width_pct, 20..=100, " %");
        });
        card(ui, "Font", None, |ui| {
            ui.horizontal(|ui| {
                ui.label("Fontart");
                egui::ComboBox::from_id_salt("font_family").width(280.0).selected_text(cfg.font_family.clone()).show_ui(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for f in &self.families {
                            ui.selectable_value(&mut cfg.font_family, f.clone(), f);
                        }
                    });
                });
            });
            ui.add_space(4.0);
            slider_i(ui, "Font size", &mut cfg.font_size, 10..=80, " pt");
            slider_i(ui, "Enlarge current line", &mut cfg.current_scale, 100..=200, " %");
            switch(ui, "Bold current line", &mut cfg.bold_current, None);
            slider_i(ui, "Lines before", &mut cfg.lines_before, 0..=5, "");
            slider_i(ui, "Lines after", &mut cfg.lines_after, 0..=5, "");
        });
        card(ui, "Colors", None, |ui| {
            color_row(ui, "Current line", &mut cfg.color_current);
            color_row(ui, "Other lines", &mut cfg.color_other);
        });
    }

    fn page_anim(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Animations", "Movement, timing, and effects for your lyrics.");
        card(ui, "Line transition", Some("How a line appears when the next line starts."), |ui| {
            chips(
                ui,
                "Transition",
                &mut cfg.line_transition,
                &[("None", "none"), ("Slide up", "slide_up"), ("Slide down", "slide_down"), ("Fade in", "fade")],
            );
            slider_i(ui, "Duration", &mut cfg.transition_ms, 50..=1500, " ms");
        });
        card(ui, "Letter animation", Some("Effects applied to individual letters."), |ui| {
            chips(
                ui,
                "Effect",
                &mut cfg.word_animation,
                &[
                    ("Off", "none"),
                    ("Wave", "wave"),
                    ("Bounce", "bounce"),
                    ("Pulse", "pulse"),
                    ("Fade", "fade"),
                    ("Slide", "slide"),
                    ("Typewriter", "typewriter"),
                    ("Sway", "sway"),
                    ("Lift", "lift"),
                ],
            );
            slider_f(ui, "Movement intensity", &mut cfg.wave_amount, 0.0..=30.0, 1.0, " px");
            slider_f(ui, "Speed", &mut cfg.wave_speed, 0.5..=10.0, 0.5, " ×");
            slider_f(ui, "Letter stagger", &mut cfg.letter_stagger, 0.0..=400.0, 5.0, " ms");
        });
    }

    fn page_look(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Appearance", "Fine-tune readability and background.");
        let mut ordered: Vec<(&str, i32)> = APPEARANCE_ORDER.to_vec();
        ordered.sort_by_key(|(_, order)| *order);
        for (key, _) in ordered {
            match key {
                "transparency" => card(ui, "Transparency", None, |ui| {
                    slider_i(ui, "Overlay opacity", &mut cfg.opacity, 20..=100, " %");
                }),
                "glow" => card(ui, "Glow", Some("Hinter jedem Buchstaben liegt ein weicher Kreis, der nach außen ausblendet. Er folgt dem Buchstaben bei Animationen."), |ui| {
                    switch(ui, "Enable glow", &mut cfg.glow, None);
                    chips(ui, "Glow color", &mut cfg.glow_color_mode, &[("Color of the letter", "letter"), ("Fixed color", "fixed")]);
                    color_row(ui, "Fixed glow color", &mut cfg.glow_color);
                    slider_i(ui, "Glow radius", &mut cfg.glow_size, 50..=200, " %");
                    slider_i(ui, "Solid core", &mut cfg.glow_core, 0..=80, " %");
                    slider_i(ui, "Center opacity", &mut cfg.glow_opacity, 10..=100, " %");
                    slider_i(ui, "Brighten letters", &mut cfg.glow_letter_lighten, 0..=100, " %");
                    ui.label(RichText::new("✓ Smooth glow is always active (echtes Per-Pixel-Alpha).").color(GREEN).size(12.0));
                }),
                "outline" => card(ui, "Outline", Some("Helps keep text readable on bright backgrounds."), |ui| {
                    switch(ui, "Text-Outline aktivieren", &mut cfg.outline, None);
                    slider_i(ui, "Thickness", &mut cfg.outline_width, 1..=5, " px");
                    color_row(ui, "Color", &mut cfg.outline_color);
                }),
                "background" => card(ui, "Background", None, |ui| {
                    switch(ui, "Backgroundbox hinter dem Text", &mut cfg.background, None);
                    color_row(ui, "Color", &mut cfg.background_color);
                }),
                "gradient" => card(ui, "Gradient", None, |ui| {
                    switch(ui, "Gradient across text", &mut cfg.gradient, Some("Adds a gradient without replacing other effects."));
                    color_row(ui, "Start color", &mut cfg.gradient_start);
                    color_row(ui, "End color", &mut cfg.gradient_end);
                }),
                "pulse" => card(ui, "Bass / Kick Pulse", Some("Live system-audio loopback, bass peaks, and adjustable trigger threshold."), |ui| {
                    switch(ui, "Pulse on bass/kick", &mut cfg.pulse_on_kick, None);
                    slider_f(ui, "Pulse strength", &mut cfg.pulse_strength, 0.0..=300.0, 1.0, " %");
                    slider_f(ui, "Bass threshold", &mut cfg.pulse_threshold_db, -45.0..=0.0, 1.0, " dB");
                    slider_i(ui, "Trigger cooldown", &mut cfg.pulse_cooldown_ms, 80..=800, " ms");
                    ui.label(RichText::new("Lower threshold = more sensitive. Higher threshold = fewer triggers.").color(MUTED).size(12.0));
                    switch(ui, "Random Pulse Color", &mut cfg.pulse_random_color, Some("Use random pulse colors instead of the fixed color."));
                    if !cfg.pulse_random_color { color_row(ui, "Pulse flash color", &mut cfg.pulse_color); }
                    ui.separator();
                    let audio = self.shared.audio.lock().unwrap().clone();
                    let status_color = if audio.status.starts_with("Connected") { MUTED } else { AMBER };
                    ui.label(RichText::new(format!("{} | Level: {:.1} dB | Bass: {:.1} dB", audio.status, audio.level_db, audio.bass_db)).color(status_color).size(12.0));
                    let (wave_rect, wave_response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 88.0), egui::Sense::click_and_drag());
                    if wave_response.dragged() {
                        if let Some(pointer) = wave_response.interact_pointer_pos() {
                            let amp = ((wave_rect.bottom() - pointer.y) / wave_rect.height()).clamp(10.0_f32.powf(-45.0 / 20.0), 1.0);
                            cfg.pulse_threshold_db = (20.0 * amp.log10()).clamp(-45.0, 0.0);
                        }
                    }
                    let painter = ui.painter_at(wave_rect);
                    painter.rect_filled(wave_rect, 5.0, egui::Color32::from_rgb(18, 20, 28));
                    for i in 0..5 { let y = wave_rect.top() + wave_rect.height() * i as f32 / 4.0; painter.line_segment([egui::pos2(wave_rect.left(), y), egui::pos2(wave_rect.right(), y)], egui::Stroke::new(1.0_f32, egui::Color32::from_gray(38))); }
                    let threshold_amp = 10.0_f32.powf(cfg.pulse_threshold_db / 20.0).clamp(0.0, 1.0);
                    let threshold_y = wave_rect.bottom() - threshold_amp * wave_rect.height();
                    painter.line_segment([egui::pos2(wave_rect.left(), threshold_y), egui::pos2(wave_rect.right(), threshold_y)], egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(255, 180, 60)));
                    let bar_w = wave_rect.width() / audio.waveform.len() as f32;
                    for (i, value) in audio.waveform.iter().enumerate() { let h = value.clamp(0.0, 1.0) * wave_rect.height(); let x = wave_rect.left() + i as f32 * bar_w; let rect = egui::Rect::from_min_max(egui::pos2(x + 1.0, wave_rect.bottom() - h), egui::pos2(x + (bar_w - 1.0).max(1.0), wave_rect.bottom())); painter.rect_filled(rect, 1.0, egui::Color32::from_rgb(90, 210, 230)); }
                    ui.label(RichText::new("Drag the orange line to set the trigger level. Lower = more sensitive.").color(MUTED).size(11.0));
                }),
                _ => {},
            }
        }
    }


    fn page_behavior(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Behavior", "Sync, hotkeys, and window behavior.");
        card(ui, "Playback", None, |ui| {
            slider_i(ui, "Sync offset", &mut cfg.sync_offset_ms, -3000..=3000, " ms");
            ui.label(RichText::new("Positive: lyrics appear earlier. Negative: later.").color(MUTED).size(12.0));
            if ui.button("Reset to 0 ms").clicked() {
                cfg.sync_offset_ms = 0;
            }
            ui.add_space(6.0);
            switch(ui, "Hide when paused", &mut cfg.hide_when_paused, None);
            switch(ui, "Show status messages", &mut cfg.show_status, Some("e.g. “Loading lyrics…” or “No lyrics found.”"));
        });
        card(ui, "Hotkeys", Some("Klicke auf ein Feld und drücke dann die gewünschte Tastenkombination."), |ui| {
            let mut t = cfg.hotkey_toggle.clone();
            let mut s = cfg.hotkey_settings.clone();
            self.hotkey_row(ui, "Toggle overlay", "toggle", &mut t);
            self.hotkey_row(ui, "Open settings", "settings", &mut s);
            cfg.hotkey_toggle = t;
            cfg.hotkey_settings = s;
            let err = self.shared.hotkey_error.lock().unwrap().clone();
            if !err.is_empty() {
                ui.label(RichText::new(err).color(AMBER));
            }
        });
        card(ui, "Fenster", Some("The overlay runs only while the app is open."), |ui| {
            chips(
                ui,
                "Beim Close (X)",
                &mut cfg.close_action,
                &[("In die Taskleiste minimieren", "minimize"), ("Programm beenden", "quit")],
            );
        });
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            let quit = self.shared.cfg.lock().unwrap().close_action == "quit";
            if quit {
                save_config(&self.shared.cfg.lock().unwrap());
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }

        let orig = self.shared.cfg.lock().unwrap().clone();
        let mut cfg = orig.clone();

        egui::SidePanel::left("side").exact_width(230.0).frame(egui::Frame::none().fill(SIDEBAR).inner_margin(egui::Margin::same(16.0))).show(ctx, |ui| {
            ui.label(RichText::new("♫  Lyrify").strong().size(18.0));
            ui.label(RichText::new("Settings").color(MUTED));
            ui.add_space(18.0);
            let mut ordered_pages: Vec<(Page, &str, i32)> = PAGES.iter().map(|(page, name)| {
                let key = match page {
                    Page::Overview => "overview",
                    Page::Text => "text",
                    Page::Anim => "animations",
                    Page::Look => "appearance",
                    Page::Behavior => "behavior",
                };
                let order = SIDEBAR_ORDER.iter().find(|(k, _)| *k == key).map(|(_, n)| *n).unwrap_or(i32::MAX);
                (*page, *name, order)
            }).collect();
            ordered_pages.sort_by_key(|(_, _, order)| *order);
            for (page, name, _) in ordered_pages {
                let sel = self.page == page;
                let text = RichText::new(name).size(15.0);
                if ui.add_sized([ui.available_width(), 34.0], egui::SelectableLabel::new(sel, text)).clicked() {
                    self.page = page;
                }
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if ui.add_sized([ui.available_width(), 34.0], egui::Button::new(RichText::new("Exit").color(RED))).clicked() {
                    save_config(&self.shared.cfg.lock().unwrap());
                    std::process::exit(0);
                }
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{}  Toggle overlay\n{}  Open settings",
                        pretty_hotkey(&cfg.hotkey_toggle),
                        pretty_hotkey(&cfg.hotkey_settings)
                    ))
                    .color(MUTED)
                    .size(12.0),
                );
                ui.add_space(8.0);
                ui.checkbox(&mut cfg.visible, "Overlay visible");
            });
        });

        egui::CentralPanel::default().frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 30.0, right: 22.0, top: 24.0, bottom: 16.0 })).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.page {
                Page::Overview => self.page_overview(ui, &mut cfg),
                Page::Text => self.page_text(ui, &mut cfg),
                Page::Anim => self.page_anim(ui, &mut cfg),
                Page::Look => self.page_look(ui, &mut cfg),
                Page::Behavior => self.page_behavior(ui, &mut cfg),
            });
        });

        if cfg != orig {
            *self.shared.cfg.lock().unwrap() = cfg;
            self.shared.dirty.store(true, Ordering::Relaxed);
        }
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

}

// Kein Konsolenfenster (wie pythonw.exe)


use config::Config;
use player::Player;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
    let path = config::base_dir().join("lyrics_overlay_icon.png");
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
        std::thread::spawn(move || overlay::run(s));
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
        Box::new(move |cc| Ok(Box::new(ui::SettingsApp::new(cc, shared.clone())))),
    );
    result
}
