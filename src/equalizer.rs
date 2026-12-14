//! Equalizer-Funktion für Lyrify.
//!
//! Aufbau (wie `Overlay.rs`: eine eigene Datei pro Funktion):
//!
//! - [`EqualizerPage`] – UI: 16-Band-Feld oben, darunter "Bass Boost", "Volume" und "Virtualizer".
//!   Der An/Aus-Schalter sitzt wie beim Overlay in der Seitenleiste (`cfg.eq_enabled`).
//! - DSP-Kette – 16 Peaking-Filter (2/3-Oktav-Raster, 20 Hz … 20 kHz), Low-Shelf für den
//!   Bass Boost, Mid/Side-Verbreiterung für den Virtualizer und eine automatische
//!   Headroom-Absenkung, damit durch Anhebungen nichts clippt.
//! - Backend: **Equalizer APO** – ein Audio Processing Object, das Windows direkt in seinen
//!   Audiopfad lädt (32-Bit-Float, keine zusätzliche Latenz, wirkt systemweit auf die dort
//!   eingerichteten Wiedergabegeräte). Lyrify schreibt die Filterkette als `lyrify_eq.txt` in
//!   dessen config-Ordner und trägt sie einmalig per `Include:` in die `config.txt` ein.
//!   Equalizer APO lädt Änderungen live nach. Lyrify kann den Installer herunterladen und starten.
//!
//! Hinweis: Equalizer APO kennt keine Pro-App-Filter – der EQ wirkt auf alles, was über ein
//! dafür eingerichtetes Wiedergabegerät läuft.
//!
//! Einbindung: `mod equalizer;` in main.rs, `EqualizerPage::ui` im Funktionsbereich und
//! `EqualizerPage::tick` einmal pro Frame.

use crate::config::Config;
use eframe::egui::{self, Color32, RichText, Sense, Stroke};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// --------------------------------------------------------------------------- //
// Design-Werte (identisch zu Overlay.rs)
// --------------------------------------------------------------------------- //
const CARD: Color32 = Color32::from_rgb(0x18, 0x1D, 0x26);
const ELEV: Color32 = Color32::from_rgb(0x23, 0x2A, 0x36);
const BORDER: Color32 = Color32::from_rgb(0x2B, 0x33, 0x41);
const TRACK: Color32 = Color32::from_rgb(0x34, 0x3C, 0x4B);
const MUTED: Color32 = Color32::from_rgb(0xA0, 0xA9, 0xB8);
const GREEN: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const AMBER: Color32 = Color32::from_rgb(0xF5, 0xC4, 0x51);
const RED: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x88);

// --------------------------------------------------------------------------- //
// Konstanten
// --------------------------------------------------------------------------- //
pub const BAND_COUNT: usize = 16;
/// Mittenfrequenzen: 2/3-Oktav-Raster von 20 Hz bis 20 kHz.
const BAND_FREQS: [f64; BAND_COUNT] = [
    20.0, 31.5, 50.0, 80.0, 125.0, 200.0, 315.0, 500.0, 800.0, 1250.0, 2000.0, 3150.0, 5000.0, 8000.0, 12500.0,
    20000.0,
];
const BAND_LABELS: [&str; BAND_COUNT] =
    ["20", "31", "50", "80", "125", "200", "315", "500", "800", "1.2k", "2k", "3.1k", "5k", "8k", "12k", "20k"];
/// Regelbereich je Band in dB (±).
const GAIN_RANGE_DB: f32 = 12.0;
/// Güte der Peaking-Filter (passend zum 2/3-Oktav-Abstand).
const BAND_Q: f64 = 2.0;
/// Bass Boost: Low-Shelf bei dieser Frequenz, 100 % = +BASS_MAX_DB.
const BASS_FC: f64 = 100.0;
const BASS_MAX_DB: f64 = 12.0;
/// Volume: ±dB Ausgangspegel.
const VOLUME_RANGE_DB: f64 = 12.0;
/// Virtualizer: Stereo-Breite 1.0 (aus) … VIRT_MAX_WIDTH (100 %).
const VIRT_MAX_WIDTH: f64 = 2.0;
/// Abtastrate, für die Kurve und Headroom berechnet werden.
const FS: f64 = 48_000.0;

const APO_VERSION: &str = "1.4.2";
const APO_PAGE: &str = "https://sourceforge.net/projects/equalizerapo/";
const APO_INCLUDE: &str = "Include: lyrify_eq.txt";

/// Presets: `(Name, Gains je Band in dB)`.
pub const PRESETS: &[(&str, [f32; BAND_COUNT])] = &[
    ("Flat", [0.0; BAND_COUNT]),
    ("Bass Boost", [6.0, 6.0, 5.5, 5.0, 4.0, 2.5, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Bass Reducer", [-6.0, -6.0, -5.5, -5.0, -4.0, -2.5, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Treble Boost", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.5, 6.0, 6.0]),
    ("Vocal", [-3.0, -3.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 3.5, 3.5, 3.0, 2.0, 0.0, -1.0, -2.0]),
    ("Rock", [5.0, 5.0, 4.5, 3.5, 2.0, -1.0, -2.5, -2.0, 0.0, 2.0, 3.0, 3.5, 4.0, 4.5, 4.5, 4.0]),
    ("Pop", [-1.0, -1.0, 0.0, 1.5, 3.0, 3.5, 3.0, 1.5, 0.0, -0.5, -1.0, 0.5, 1.5, 2.0, 2.0, 2.0]),
    ("Jazz", [3.0, 3.0, 2.5, 2.0, 1.0, 1.5, -1.5, -1.5, 0.0, 1.0, 2.0, 2.5, 3.0, 3.5, 3.5, 3.0]),
    ("Classical", [4.0, 4.0, 3.5, 3.0, 2.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -2.0, -3.0, -3.5]),
    ("Dance", [6.0, 6.0, 5.0, 4.0, 2.0, 0.0, -1.0, -1.0, 0.0, 1.5, 2.5, 3.0, 3.0, 2.0, 1.0, 0.0]),
    ("Electronic", [5.0, 5.0, 4.0, 3.0, 0.0, -1.0, -1.0, 0.0, 0.0, 1.0, 3.0, 4.0, 4.0, 4.5, 5.0, 5.0]),
    ("Hip-Hop", [5.5, 5.5, 5.0, 4.0, 2.5, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0]),
];

/// Name des Presets, dessen Werte exakt den Bändern entsprechen, sonst "Custom".
fn match_preset(bands: &[f32; BAND_COUNT]) -> String {
    PRESETS
        .iter()
        .find(|(_, p)| p.iter().zip(bands).all(|(a, b)| (a - b).abs() < 1e-4))
        .map(|(n, _)| (*n).to_string())
        .unwrap_or_else(|| "Custom".to_string())
}

// --------------------------------------------------------------------------- //
// DSP-Kette
// --------------------------------------------------------------------------- //

/// Alle Werte, die den Klang bestimmen (zum Erkennen von Änderungen).
#[derive(Clone, PartialEq)]
struct EqSettings {
    enabled: bool,
    bands: [f32; BAND_COUNT],
    bass: i32,
    volume_db: f32,
    virt: i32,
    eight_d_enabled: bool,
    eight_d_speed: f32,
    echo: i32,
    reverb: i32,
}

impl EqSettings {
    fn from_cfg(c: &Config) -> Self {
        Self {
            enabled: c.eq_enabled,
            bands: c.eq_bands,
            bass: c.eq_bass_boost,
            volume_db: c.eq_volume_db,
            virt: c.eq_virtualizer,
            eight_d_enabled: c.eq_enabled && c.eq_8d_enabled,
            eight_d_speed: c.eq_8d_speed.clamp(0.1, 1.5),
            echo: if c.eq_enabled { c.eq_echo.clamp(0, 100) } else { 0 },
            reverb: if c.eq_enabled { c.eq_reverb.clamp(0, 100) } else { 0 },
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Peak { q: f64 },
    LowShelf { q: f64 },
}

#[derive(Clone, Copy)]
struct Filter {
    kind: Kind,
    fc: f64,
    gain_db: f64,
}

impl Filter {
    /// Biquad-Koeffizienten (RBJ Audio-EQ-Cookbook), normiert auf a0 = 1: (b0, b1, b2, a1, a2).
    fn coefficients(&self) -> (f64, f64, f64, f64, f64) {
        let a = 10f64.powf(self.gain_db / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * self.fc / FS;
        let (s, c) = w0.sin_cos();
        let (b0, b1, b2, a0, a1, a2) = match self.kind {
            Kind::Peak { q } => {
                let alpha = s / (2.0 * q);
                (1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a)
            }
            Kind::LowShelf { q } => {
                let alpha = s / (2.0 * q);
                let k = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * c + k),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - k),
                    (a + 1.0) + (a - 1.0) * c + k,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - k,
                )
            }
        };
        (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0)
    }

    /// Betragsfrequenzgang in dB bei `f` Hz.
    fn magnitude_db(&self, f: f64) -> f64 {
        let (b0, b1, b2, a1, a2) = self.coefficients();
        let w = 2.0 * std::f64::consts::PI * f / FS;
        let (sw, cw) = w.sin_cos();
        let (s2, c2) = (2.0 * w).sin_cos();
        let (nr, ni) = (b0 + b1 * cw + b2 * c2, -(b1 * sw + b2 * s2));
        let (dr, di) = (1.0 + a1 * cw + a2 * c2, -(a1 * sw + a2 * s2));
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).max(1e-30).log10()
    }
}

/// Gesamter Frequenzgang aller Filter in dB.
fn response_db(filters: &[Filter], f: f64) -> f64 {
    filters.iter().map(|flt| flt.magnitude_db(f)).sum()
}

/// Berechnete Kette (für Anzeige und Ausgabe).
struct Chain {
    /// Nur die wirksamen Filter (für Kurve, Headroom und APO-Datei).
    filters: Vec<Filter>,
    /// Stereo-Breite (1.0 = unverändert).
    width: f64,
    /// Vorverstärkung in dB (Volume minus automatischer Headroom).
    preamp_db: f64,
    /// Automatisch abgezogene Headroom-Reserve in dB (>= 0).
    headroom_db: f64,
}

impl Chain {
    /// `true`, wenn die Kette den Ton nicht verändern würde.
    fn is_flat(&self) -> bool {
        self.filters.is_empty() && (self.width - 1.0).abs() < 1e-3 && self.preamp_db.abs() < 0.05
    }
}

fn build_chain(s: &EqSettings) -> Chain {
    if !s.enabled {
        return Chain { filters: Vec::new(), width: 1.0, preamp_db: 0.0, headroom_db: 0.0 };
    }
    let mut filters = Vec::new();

    let bass_db = BASS_MAX_DB * (s.bass.clamp(0, 100) as f64) / 100.0;
    if bass_db > 0.05 {
        filters.push(Filter { kind: Kind::LowShelf { q: 0.71 }, fc: BASS_FC, gain_db: bass_db });
    }
    for (i, g) in s.bands.iter().enumerate() {
        let g = g.clamp(-GAIN_RANGE_DB, GAIN_RANGE_DB) as f64;
        if g.abs() >= 0.05 {
            filters.push(Filter { kind: Kind::Peak { q: BAND_Q }, fc: BAND_FREQS[i], gain_db: g });
        }
    }

    // Höchste Anhebung im Hörbereich -> so weit wird der Pegel vorab abgesenkt (kein Clipping).
    let mut peak = 0.0_f64;
    for k in 0..=256 {
        let f = 20.0 * 1000f64.powf(k as f64 / 256.0);
        peak = peak.max(response_db(&filters, f));
    }
    let width = 1.0 + (VIRT_MAX_WIDTH - 1.0) * (s.virt.clamp(0, 100) as f64) / 100.0;
    // Die Side-Anhebung kann Spitzen erhöhen; halbe Worst-Case-Reserve ist ein guter Kompromiss.
    let headroom_db = peak + 10.0 * width.log10();
    let volume = (s.volume_db as f64).clamp(-VOLUME_RANGE_DB, VOLUME_RANGE_DB);
    Chain { filters, width, preamp_db: (volume - headroom_db).clamp(-40.0, 20.0), headroom_db }
}

// --------------------------------------------------------------------------- //
// Backend: Equalizer APO
// --------------------------------------------------------------------------- //

/// Konfigurationstext für Equalizer APO.
fn apo_config(chain: &Chain, eight_d_gains_db: Option<(f64, f64)>, echo: i32, reverb: i32) -> String {
    let mut o = String::new();
    o.push_str("# Generated by Lyrify - changes to this file are overwritten.\r\n");
    if chain.is_flat() && eight_d_gains_db.is_none() && echo <= 0 && reverb <= 0 {
        o.push_str("# Equalizer off / flat.\r\n");
        return o;
    }
    o.push_str(&format!("Preamp: {:.2} dB\r\n", chain.preamp_db));
    append_effects_config(&mut o, echo, reverb);
    if let Some((left_db, right_db)) = eight_d_gains_db {
        // Kanalpegel werden von Lyrify zeitlich versetzt aktualisiert (Equalizer APO bleibt DSP-Backend).
        o.push_str(&format!("Channel: L\r\nPreamp: {:.2} dB\r\n", left_db));
        o.push_str(&format!("Channel: R\r\nPreamp: {:.2} dB\r\n", right_db));
        o.push_str("Channel: all\r\n");
    }
    if chain.width > 1.0005 {
        // Mid/Side: L' = (1+w)/2·L + (1-w)/2·R,  R' = (1-w)/2·L + (1+w)/2·R  (Mono bleibt unverändert).
        let a = (1.0 + chain.width) / 2.0;
        let b = (1.0 - chain.width) / 2.0;
        o.push_str(&format!("Copy: L={a:.4}*L+{b:.4}*R R={b:.4}*L+{a:.4}*R\r\n"));
    }
    for f in &chain.filters {
        match f.kind {
            Kind::Peak { q } => {
                o.push_str(&format!("Filter: ON PK Fc {} Hz Gain {:.2} dB Q {:.2}\r\n", f.fc, f.gain_db, q))
            }
            Kind::LowShelf { q } => {
                o.push_str(&format!("Filter: ON LSC Fc {} Hz Gain {:.2} dB Q {:.2}\r\n", f.fc, f.gain_db, q))
            }
        }
    }
    o
}

/// Findet den `config`-Ordner von Equalizer APO.
fn detect_apo() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Some(v) = std::env::var_os(var) {
            roots.push(PathBuf::from(v));
        }
    }
    roots.push(PathBuf::from(r"C:\Program Files"));
    roots.into_iter().map(|r| r.join("EqualizerAPO").join("config")).find(|p| p.join("config.txt").is_file())
}

fn io_message(what: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!("No write access to Equalizer APO's config folder. Start Lyrify once as administrator ({what}).")
    } else {
        format!("{what}: {e}")
    }
}

/// Trägt `Include: lyrify_eq.txt` einmalig in die config.txt ein.
fn ensure_include(dir: &Path) -> Result<(), String> {
    use std::io::Write;
    let cfg = dir.join("config.txt");
    let bytes = std::fs::read(&cfg).map_err(|e| io_message("Cannot read config.txt", &e))?;
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(format!("config.txt is UTF-16 encoded - please add the line \"{APO_INCLUDE}\" manually."));
    }
    let text = String::from_utf8_lossy(&bytes).to_lowercase();
    if text.lines().any(|l| l.trim() == APO_INCLUDE.to_lowercase()) {
        return Ok(());
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&cfg)
        .map_err(|e| io_message("Cannot update config.txt", &e))?;
    f.write_all(format!("\r\n{APO_INCLUDE}\r\n").as_bytes()).map_err(|e| io_message("Cannot update config.txt", &e))
}

/// Sample rates covered by the APO impulse responses.
const IR_SAMPLE_RATES: [u32; 6] = [44100, 48000, 88200, 96000, 176400, 192000];

/// Writes a stereo PCM16 impulse response; both channels use the same mono kernel.
fn write_stereo_wav(path: &Path, sample_rate: u32, mono: &[f32]) -> Result<(), String> {
    use std::io::Write;
    let data_bytes = mono.len().checked_mul(4).ok_or("WAV is too large")? as u32;
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    bytes.extend_from_slice(&4u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    for &sample in mono {
        let s = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&s.to_le_bytes());
        bytes.extend_from_slice(&s.to_le_bytes());
    }
    let tmp = path.with_extension("wav.tmp");
    std::fs::File::create(&tmp).and_then(|mut f| f.write_all(&bytes))
        .map_err(|e| io_message("Cannot write effect impulse response", &e))?;
    std::fs::rename(&tmp, path).or_else(|_| {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path)
    }).map_err(|e| io_message("Cannot replace effect impulse response", &e))
}

/// Creates rate-matched echo and reverb impulse responses for Equalizer APO.
fn write_effect_impulses(dir: &Path, echo: i32, reverb: i32) -> Result<(), String> {
    for rate in IR_SAMPLE_RATES {
        if echo > 0 {
            let len = ((rate as f32 * 1.05) as usize).max(1);
            let mut ir = vec![0.0_f32; len];
            ir[0] = 1.0;
            let wet = (echo as f32 / 100.0) * 0.48;
            for tap in 1..=4 {
                let index = (rate as usize * 220 * tap / 1000).min(len - 1);
                ir[index] += wet * 0.58_f32.powi((tap - 1) as i32);
            }
            write_stereo_wav(&dir.join(format!("lyrify_echo_{rate}.wav")), rate, &ir)?;
        }
        if reverb > 0 {
            let len = ((rate as f32 * 0.85) as usize).max(1);
            let mut ir = vec![0.0_f32; len];
            ir[0] = 1.0;
            let wet = (reverb as f32 / 100.0) * 0.34;
            let mut state = 0x9E37_79B9u32 ^ rate;
            for i in 1..len {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                let noise = (state as i32 as f32) / i32::MAX as f32;
                let t = i as f32 / rate as f32;
                let envelope = (-5.5 * t).exp();
                let previous = if i > 1 { ir[i - 1] } else { 0.0 };
                ir[i] = wet * envelope * (noise * 0.72 + previous * 0.28) * 0.16;
            }
            write_stereo_wav(&dir.join(format!("lyrify_reverb_{rate}.wav")), rate, &ir)?;
        }
    }
    Ok(())
}

/// Adds the impulse responses selected by the current device sample rate.
fn append_effects_config(o: &mut String, echo: i32, reverb: i32) {
    if echo <= 0 && reverb <= 0 { return; }
    for (i, rate) in IR_SAMPLE_RATES.iter().enumerate() {
        if i == 0 { o.push_str(&format!("If: sampleRate == {rate}\r\n")); }
        else { o.push_str(&format!("ElseIf: sampleRate == {rate}\r\n")); }
        if echo > 0 { o.push_str(&format!("    Convolution: lyrify_echo_{rate}.wav\r\n")); }
        if reverb > 0 { o.push_str(&format!("    Convolution: lyrify_reverb_{rate}.wav\r\n")); }
    }
    o.push_str("EndIf:\r\n");
}

/// Schreibt die Kette atomar (Temp-Datei, dann ersetzen). Equalizer APO lädt Änderungen live nach.
fn write_apo(dir: &Path, text: &str) -> Result<(), String> {
    ensure_include(dir)?;
    let target = dir.join("lyrify_eq.txt");
    let tmp = dir.join("lyrify_eq.tmp");
    std::fs::write(&tmp, text).map_err(|e| io_message("Cannot write EQ file", &e))?;
    let mut last = None;
    for _ in 0..8 {
        match std::fs::rename(&tmp, &target) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(io_message("Cannot replace EQ file", &last.unwrap()))
}

/// Öffnet eine Adresse oder startet eine Datei mit Windows' Standardverhalten (inkl. Admin-Abfrage).
fn shell_open(target: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }
}

/// Lädt den offiziellen Installer von SourceForge in den Temp-Ordner.
fn download_installer() -> Result<PathBuf, String> {
    use std::io::Read;
    let arch = if cfg!(target_arch = "aarch64") {
        "ARM64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "x64"
    };
    let url = format!(
        "https://sourceforge.net/projects/equalizerapo/files/{APO_VERSION}/EqualizerAPO-{arch}-{APO_VERSION}.exe/download"
    );
    let agent = ureq::AgentBuilder::new()
        .user_agent("curl/8.5.0")
        .redirects(10)
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build();
    let resp = agent.get(&url).call().map_err(|e| format!("Download failed: {e}"))?;
    let path = std::env::temp_dir().join(format!("EqualizerAPO-{arch}-{APO_VERSION}.exe"));
    let mut file = std::fs::File::create(&path).map_err(|e| format!("Cannot create installer file: {e}"))?;
    let mut reader = resp.into_reader().take(150_000_000);
    let size = std::io::copy(&mut reader, &mut file).map_err(|e| format!("Download failed: {e}"))?;
    drop(file);
    let head = std::fs::read(&path).map(|b| b.iter().take(2).copied().collect::<Vec<u8>>()).unwrap_or_default();
    if size < 3_000_000 || head != b"MZ" {
        let _ = std::fs::remove_file(&path);
        return Err("The download was not the expected installer".into());
    }
    Ok(path)
}

#[derive(Clone)]
enum Setup {
    Idle,
    Downloading,
    /// Installer läuft (Windows fragt nach Administratorrechten).
    Started,
    Failed(String),
}

fn start_setup(state: Arc<Mutex<Setup>>) {
    *state.lock().unwrap() = Setup::Downloading;
    std::thread::spawn(move || match download_installer() {
        Ok(path) => {
            shell_open(&path.to_string_lossy());
            *state.lock().unwrap() = Setup::Started;
        }
        Err(e) => {
            shell_open(APO_PAGE);
            *state.lock().unwrap() = Setup::Failed(e);
        }
    });
}

#[derive(Clone)]
enum Status {
    Active,
    Missing,
    Error(String),
}

// --------------------------------------------------------------------------- //
// UI
// --------------------------------------------------------------------------- //

pub struct EqualizerPage {
    apo_dir: Option<PathBuf>,
    status: Status,
    applied: Option<EqSettings>,
    changed_at: Option<Instant>,
    last_detect: Instant,
    started_at: Instant,
    last_8d_write: Instant,
    effects_applied: Option<(i32, i32)>,
    setup: Arc<Mutex<Setup>>,
}

impl EqualizerPage {
    pub fn new() -> Self {
        let apo_dir = detect_apo();
        let status = if apo_dir.is_some() { Status::Active } else { Status::Missing };
        Self {
            apo_dir,
            status,
            applied: None,
            changed_at: None,
            last_detect: Instant::now(),
            started_at: Instant::now(),
            last_8d_write: Instant::now(),
            effects_applied: None,
            setup: Arc::new(Mutex::new(Setup::Idle)),
        }
    }

    /// Einmal pro Frame aufrufen (auch wenn die Seite nicht sichtbar ist):
    /// schreibt geänderte Einstellungen entprellt und beim Start einmal.
    pub fn tick(&mut self, cfg: &Config) {
        // Solange Equalizer APO fehlt, regelmäßig nachsehen (z. B. nach der Installation).
        if self.apo_dir.is_none() && self.last_detect.elapsed() > Duration::from_secs(2) {
            self.last_detect = Instant::now();
            if self.apo_dir_refresh() {
                self.applied = None;
            }
        }

        let snap = EqSettings::from_cfg(cfg);
        let settings_unchanged = self.applied.as_ref() == Some(&snap);

        // 8D benötigt laufende Kanalpegel-Updates. 80 ms begrenzen das Neuschreiben
        // der APO-Datei auf höchstens 12,5 Aktualisierungen pro Sekunde.
        if settings_unchanged {
            self.changed_at = None;
            if !snap.eight_d_enabled || self.last_8d_write.elapsed() < Duration::from_millis(80) {
                return;
            }
        } else {
            let since = *self.changed_at.get_or_insert_with(Instant::now);
            if since.elapsed() < Duration::from_millis(60) {
                return;
            }
            self.changed_at = None;
        }

        let Some(dir) = self.apo_dir.clone() else {
            self.status = Status::Missing;
            return;
        };
        let gains = if snap.eight_d_enabled {
            let phase = self.started_at.elapsed().as_secs_f64()
                * snap.eight_d_speed as f64
                * std::f64::consts::TAU;
            let angle = (phase.sin() + 1.0) * std::f64::consts::FRAC_PI_4;
            let left = angle.cos().max(0.001);
            let right = angle.sin().max(0.001);
            Some((20.0 * left.log10(), 20.0 * right.log10()))
        } else {
            None
        };
        let effects = (snap.echo, snap.reverb);
        let effects_result = if self.effects_applied != Some(effects) {
            write_effect_impulses(&dir, snap.echo, snap.reverb).map(|_| self.effects_applied = Some(effects))
        } else { Ok(()) };
        self.status = match effects_result.and_then(|_| write_apo(&dir, &apo_config(&build_chain(&snap), gains, snap.echo, snap.reverb))) {
            Ok(()) => Status::Active,
            Err(e) => Status::Error(e),
        };
        self.applied = Some(snap);
        self.last_8d_write = Instant::now();
    }

    /// Sucht Equalizer APO neu. `true`, wenn es jetzt gefunden wurde.
    fn apo_dir_refresh(&mut self) -> bool {
        self.apo_dir = detect_apo();
        if self.apo_dir.is_some() {
            self.effects_applied = None;
            self.status = Status::Active;
            true
        } else {
            self.status = Status::Missing;
            false
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        let accent = ui.visuals().selection.bg_fill;
        ui.label(RichText::new("Equalizer").strong().size(26.0));
        ui.label(RichText::new("System-wide 16-band equalizer with bass boost, volume and virtualizer.").color(MUTED));
        ui.add_space(14.0);

        let chain = build_chain(&EqSettings::from_cfg(cfg));

        // ---- 16-Band-Feld -------------------------------------------------
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("16-Band Equalizer").strong().size(16.0));
                    self.status_line(ui, cfg.eq_enabled);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(RichText::new("Reset").color(MUTED)).fill(ELEV).stroke(Stroke::new(1.0_f32, BORDER)).rounding(9.0))
                        .clicked()
                    {
                        cfg.eq_bands = [0.0; BAND_COUNT];
                        cfg.eq_bass_boost = 0;
                        cfg.eq_volume_db = 0.0;
                        cfg.eq_virtualizer = 0;
                        cfg.eq_8d_enabled = false;
                        cfg.eq_8d_speed = 0.35;
                        cfg.eq_echo = 0;
                        cfg.eq_reverb = 0;
                        cfg.eq_preset = "Flat".into();
                    }
                    ui.add_space(6.0);
                    egui::ComboBox::from_id_salt("eq-preset")
                        .selected_text(cfg.eq_preset.clone())
                        .width(130.0)
                        .show_ui(ui, |ui| {
                            for (name, bands) in PRESETS {
                                if ui.selectable_label(cfg.eq_preset == *name, *name).clicked() {
                                    cfg.eq_preset = (*name).to_string();
                                    cfg.eq_bands = *bands;
                                }
                            }
                        });
                });
            });
            ui.add_space(10.0);
            ui.add_enabled_ui(cfg.eq_enabled, |ui| {
                if band_field(ui, &mut cfg.eq_bands, &chain.filters, accent) {
                    cfg.eq_preset = match_preset(&cfg.eq_bands);
                }
            });
        });

        // ---- Drei kleine Karten -------------------------------------------
        let enabled = cfg.eq_enabled;
        ui.add_enabled_ui(enabled, |ui| {
            ui.columns(3, |cols| {
                small_card(&mut cols[0], "Bass Boost", "Low-shelf at 100 Hz, up to +12 dB", |ui| {
                    let mut v = cfg.eq_bass_boost as f64;
                    ui.label(RichText::new(format!("{}%", cfg.eq_bass_boost)).strong().size(22.0));
                    if compact_slider(ui, &mut v, 0.0, 100.0, 1.0, 0.0) {
                        cfg.eq_bass_boost = v.round() as i32;
                    }
                });
                small_card(&mut cols[1], "Volume", "Output gain, ±12 dB", |ui| {
                    let mut v = cfg.eq_volume_db as f64;
                    let txt = if cfg.eq_volume_db.abs() < 0.05 { "0.0 dB".to_string() } else { format!("{:+.1} dB", cfg.eq_volume_db) };
                    ui.label(RichText::new(txt).strong().size(22.0));
                    if compact_slider(ui, &mut v, -VOLUME_RANGE_DB, VOLUME_RANGE_DB, 0.5, 0.0) {
                        cfg.eq_volume_db = v as f32;
                    }
                    if chain.headroom_db > 0.05 {
                        ui.label(RichText::new(format!("Auto headroom: -{:.1} dB (prevents clipping)", chain.headroom_db)).size(11.0).color(MUTED));
                    }
                });
                small_card(&mut cols[2], "Virtualizer", "Widens the stereo image", |ui| {
                    let mut v = cfg.eq_virtualizer as f64;
                    ui.label(RichText::new(format!("{}%", cfg.eq_virtualizer)).strong().size(22.0));
                    if compact_slider(ui, &mut v, 0.0, 100.0, 1.0, 0.0) {
                        cfg.eq_virtualizer = v.round() as i32;
                    }
                });
            });
        });

        // ---- 8D Audio ----------------------------------------------------
        ui.add_enabled_ui(enabled, |ui| {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("8D Audio").strong().size(16.0));
                        ui.label(RichText::new("Moves the sound between left and right").color(MUTED).size(11.5));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.checkbox(&mut cfg.eq_8d_enabled, "Enable");
                    });
                });
                ui.add_space(8.0);
                ui.add_enabled_ui(cfg.eq_8d_enabled, |ui| {
                    let mut speed = cfg.eq_8d_speed as f64;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{:.2} cycles/s", cfg.eq_8d_speed)).strong());
                        ui.label(RichText::new("Speed").color(MUTED).size(11.0));
                    });
                    if compact_slider(ui, &mut speed, 0.1, 1.5, 0.05, 0.35) {
                        cfg.eq_8d_speed = speed as f32;
                    }
                });
                ui.label(RichText::new("Uses separate left/right channel levels in Equalizer APO.").color(MUTED).size(10.5));
            });
        });

        // ---- Echo & Reverb -----------------------------------------------
        ui.add_enabled_ui(enabled, |ui| {
            ui.columns(2, |cols| {
                small_card(&mut cols[0], "Echo", "Repeating reflections", |ui| {
                    ui.label(RichText::new(format!("{}%", cfg.eq_echo)).strong().size(22.0));
                    let mut value = cfg.eq_echo as f64;
                    if compact_slider(ui, &mut value, 0.0, 100.0, 1.0, 0.0) { cfg.eq_echo = value.round() as i32; }
                });
                small_card(&mut cols[1], "Reverb", "Room-like trailing ambience", |ui| {
                    ui.label(RichText::new(format!("{}%", cfg.eq_reverb)).strong().size(22.0));
                    let mut value = cfg.eq_reverb as f64;
                    if compact_slider(ui, &mut value, 0.0, 100.0, 1.0, 0.0) { cfg.eq_reverb = value.round() as i32; }
                });
            });
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "The equalizer applies to all sound on the playback devices selected in Equalizer APO (including voice chats). \
                 It stays active after you close Lyrify - switch it off in the sidebar to disable it.",
            )
            .size(11.0)
            .color(MUTED),
        );
    }

    fn status_line(&mut self, ui: &mut egui::Ui, enabled: bool) {
        let status = self.status.clone();
        let setup = self.setup.lock().unwrap().clone();
        let (color, text) = match &status {
            Status::Active if !enabled => (MUTED, "Off - original sound".to_string()),
            Status::Active => (GREEN, "Active - applied system-wide through Equalizer APO".to_string()),
            Status::Missing => (AMBER, "Equalizer APO is not installed yet".to_string()),
            Status::Error(e) => (RED, e.clone()),
        };
        ui.horizontal_wrapped(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.0, color);
            ui.label(RichText::new(text).size(12.0).color(MUTED));
            match status {
                Status::Missing => {
                    let busy = matches!(setup, Setup::Downloading);
                    if ui.add_enabled(!busy, egui::Button::new("Install Equalizer APO").small()).clicked() {
                        start_setup(self.setup.clone());
                    }
                    if ui.small_button("Re-check").clicked() {
                        self.apo_dir_refresh();
                        self.applied = None;
                    }
                }
                Status::Error(_) => {
                    if ui.small_button("Retry").clicked() {
                        self.apo_dir_refresh();
                        self.applied = None;
                    }
                }
                Status::Active => {}
            }
        });
        if matches!(self.status, Status::Missing) {
            let hint = match setup {
                Setup::Idle => "Free, open-source audio engine for Windows. Lyrify downloads and starts its installer for you.".to_string(),
                Setup::Downloading => "Downloading the installer...".to_string(),
                Setup::Started => "Installer started: confirm the Windows prompt, select your playback device in the Configurator, \
                                    restart Windows if asked. Lyrify detects it automatically."
                    .to_string(),
                Setup::Failed(e) => format!("{e}. The download page was opened in your browser instead."),
            };
            ui.label(RichText::new(hint).size(11.0).color(MUTED));
        }
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(16.0)
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(12.0);
}

fn small_card(ui: &mut egui::Ui, title: &str, subtitle: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(16.0)
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(112.0);
            ui.label(RichText::new(title).strong().size(15.0));
            ui.label(RichText::new(subtitle).color(MUTED).size(11.5));
            ui.add_space(6.0);
            add(ui);
        });
}

fn accent_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Kompakter Slider im Stil von Overlay.rs (Schiene, Akzentfüllung, Knopf mit Glow).
/// Doppelklick setzt auf `default`. Gibt `true` zurück, wenn sich der Wert geändert hat.
fn compact_slider(ui: &mut egui::Ui, value: &mut f64, min: f64, max: f64, step: f64, default: f64) -> bool {
    let enabled = ui.is_enabled();
    let accent = ui.visuals().selection.bg_fill;
    let accent = if enabled { accent } else { accent.gamma_multiply(0.35) };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), Sense::click_and_drag());
    let pad = 10.0;
    let rail = egui::Rect::from_min_max(
        egui::pos2(rect.left() + pad, rect.center().y - 3.0),
        egui::pos2(rect.right() - pad, rect.center().y + 3.0),
    );

    let old = *value;
    if resp.double_clicked() {
        *value = default;
    } else if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let t = ((p.x - rail.left()) / rail.width()).clamp(0.0, 1.0) as f64;
            let mut nv = min + t * (max - min);
            if step > 0.0 {
                nv = min + ((nv - min) / step).round() * step;
            }
            *value = nv.clamp(min, max);
        }
    }

    let t = if max > min { ((*value - min) / (max - min)).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let knob = egui::pos2(egui::lerp(rail.left()..=rail.right(), t), rail.center().y);
    let active = enabled && (resp.hovered() || resp.dragged());
    let hot = ui.ctx().animate_bool(resp.id.with("hot"), active);
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    painter.rect_filled(rail, 3.0, TRACK);
    painter.rect_filled(egui::Rect::from_min_max(rail.min, egui::pos2(knob.x, rail.max.y)), 3.0, accent);
    let r = 7.0 + 1.5 * hot;
    if hot > 0.01 {
        painter.circle_filled(knob, r + 5.0 * hot, accent_alpha(accent, (45.0 * hot) as u8));
    }
    painter.circle_filled(knob, r, if enabled { Color32::WHITE } else { MUTED });
    painter.circle_stroke(knob, r, Stroke::new(2.0_f32, accent));
    (*value - old).abs() > 1e-9
}

/// Das 16-Band-Feld: vertikale Slider mit dB-Raster, Frequenzbeschriftung und Summenkurve.
/// Gibt `true` zurück, wenn ein Band verändert wurde. Doppelklick auf ein Band setzt es auf 0 dB.
fn band_field(ui: &mut egui::Ui, bands: &mut [f32; BAND_COUNT], filters: &[Filter], accent: Color32) -> bool {
    const GUTTER: f32 = 44.0;
    const TOP: f32 = 20.0;
    const PLOT_H: f32 = 190.0;
    const BOTTOM: f32 = 22.0;
    const KNOB: f32 = 6.5;

    let enabled = ui.is_enabled();
    let accent = if enabled { accent } else { accent.gamma_multiply(0.35) };
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.55) };

    let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), TOP + PLOT_H + BOTTOM), Sense::hover());
    let plot = egui::Rect::from_min_max(
        egui::pos2(area.left() + GUTTER, area.top() + TOP),
        egui::pos2(area.right(), area.top() + TOP + PLOT_H),
    );
    let col_w = plot.width() / BAND_COUNT as f32;
    let rail_top = plot.top() + 10.0;
    let rail_bot = plot.bottom() - 10.0;
    let y_of = |g: f32| rail_bot + (rail_top - rail_bot) * ((g + GAIN_RANGE_DB) / (2.0 * GAIN_RANGE_DB));

    let painter = ui.painter();
    let font = egui::FontId::proportional(10.0);

    // dB-Raster
    for (g, label) in [(12.0_f32, "+12 dB"), (6.0, "+6"), (0.0, "0 dB"), (-6.0, "-6"), (-12.0, "-12 dB")] {
        let y = y_of(g);
        let color = if g == 0.0 { TRACK } else { BORDER.gamma_multiply(0.6) };
        painter.line_segment([egui::pos2(plot.left(), y), egui::pos2(plot.right(), y)], Stroke::new(1.0_f32, color));
        painter.text(egui::pos2(plot.left() - 8.0, y), egui::Align2::RIGHT_CENTER, label, font.clone(), dim(MUTED));
    }

    // Platz für die Summenkurve (liegt unter den Reglern).
    let curve_slot = painter.add(egui::Shape::Noop);

    let mut changed = false;
    for i in 0..BAND_COUNT {
        let cx = plot.left() + (i as f32 + 0.5) * col_w;
        let col = egui::Rect::from_min_max(
            egui::pos2(cx - col_w * 0.5, plot.top()),
            egui::pos2(cx + col_w * 0.5, plot.bottom()),
        );
        let resp = ui.interact(col, egui::Id::new(("lyrify-eq-band", i)), Sense::click_and_drag());
        if resp.double_clicked() {
            if bands[i] != 0.0 {
                bands[i] = 0.0;
                changed = true;
            }
        } else if resp.dragged() || resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let t = ((rail_bot - p.y) / (rail_bot - rail_top)).clamp(0.0, 1.0);
                let g = (-GAIN_RANGE_DB + 2.0 * GAIN_RANGE_DB * t).clamp(-GAIN_RANGE_DB, GAIN_RANGE_DB);
                let g = (g * 2.0).round() / 2.0; // 0,5-dB-Schritte
                if bands[i] != g {
                    bands[i] = g;
                    changed = true;
                }
            }
        }

        let g = bands[i];
        let (y, y0) = (y_of(g), y_of(0.0));
        let active = enabled && (resp.hovered() || resp.dragged());
        let hot = ui.ctx().animate_bool(resp.id.with("hot"), active);
        if active {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }

        let rail = egui::Rect::from_min_max(egui::pos2(cx - 3.0, rail_top), egui::pos2(cx + 3.0, rail_bot));
        painter.rect_filled(rail, 3.0, TRACK);
        // Füllung von der 0-dB-Linie bis zum Knopf.
        painter.rect_filled(
            egui::Rect::from_min_max(egui::pos2(cx - 3.0, y.min(y0)), egui::pos2(cx + 3.0, y.max(y0))),
            2.0,
            accent,
        );
        let knob = egui::pos2(cx, y);
        let r = KNOB + 1.5 * hot;
        if hot > 0.01 {
            painter.circle_filled(knob, r + 5.0 * hot, accent_alpha(accent, (45.0 * hot) as u8));
        }
        painter.circle_filled(knob, r, dim(Color32::WHITE));
        painter.circle_stroke(knob, r, Stroke::new(2.0_f32, accent));

        // Wert oben, Frequenz unten.
        let value_text = if g.abs() < 0.05 { "0".to_string() } else { format!("{g:+.1}") };
        painter.text(
            egui::pos2(cx, area.top() + TOP * 0.5),
            egui::Align2::CENTER_CENTER,
            value_text,
            font.clone(),
            dim(if g.abs() < 0.05 { MUTED } else { Color32::WHITE }),
        );
        painter.text(
            egui::pos2(cx, plot.bottom() + BOTTOM * 0.5),
            egui::Align2::CENTER_CENTER,
            BAND_LABELS[i],
            font.clone(),
            dim(MUTED),
        );
    }

    // Summenkurve (inkl. Bass Boost): x-Position folgt dem log-Raster der Bänder.
    const N: usize = 160;
    let pts: Vec<egui::Pos2> = (0..=N)
        .map(|k| {
            let t = k as f64 / N as f64;
            let f = 20.0 * 1000f64.powf(t);
            let db = response_db(filters, f).clamp(-(GAIN_RANGE_DB as f64), GAIN_RANGE_DB as f64) as f32;
            egui::pos2(plot.left() + (0.5 + (BAND_COUNT - 1) as f32 * t as f32) * col_w, y_of(db))
        })
        .collect();
    painter.set(curve_slot, egui::Shape::line(pts, Stroke::new(2.0_f32, accent_alpha(accent, 190))));

    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> EqSettings {
        EqSettings { enabled: true, bands: [0.0; BAND_COUNT], bass: 0, volume_db: 0.0, virt: 0 }
    }

    #[test]
    fn flat_is_empty_chain() {
        let c = build_chain(&flat());
        assert!(c.filters.is_empty() && c.is_flat());
        assert!(!apo_config(&c).contains("Filter"));
    }

    #[test]
    fn peak_filter_hits_its_gain_at_center() {
        let f = Filter { kind: Kind::Peak { q: BAND_Q }, fc: 1000.0, gain_db: 6.0 };
        assert!((f.magnitude_db(1000.0) - 6.0).abs() < 0.05);
        assert!(f.magnitude_db(20.0).abs() < 0.5);
    }

    #[test]
    fn bass_boost_raises_lows_and_adds_headroom() {
        let mut s = flat();
        s.bass = 100;
        let c = build_chain(&s);
        let lows = response_db(&c.filters, 30.0);
        assert!(lows > 10.0 && lows < 12.5, "lows = {lows}");
        assert!(response_db(&c.filters, 10_000.0).abs() < 0.5);
        assert!(c.headroom_db >= lows - 0.5 && c.preamp_db < -9.0);
        let text = apo_config(&c);
        assert!(text.contains("Filter: ON LSC Fc 100 Hz Gain 12.00 dB Q 0.71") && text.contains("Preamp: -"), "{text}");
    }

    #[test]
    fn band_filter_line() {
        let mut s = flat();
        s.bands[8] = 3.0; // 800 Hz
        let text = apo_config(&build_chain(&s));
        assert!(text.contains("Filter: ON PK Fc 800 Hz Gain 3.00 dB Q 2.00"), "{text}");
    }

    #[test]
    fn virtualizer_matrix_keeps_mono() {
        let mut s = flat();
        s.virt = 100;
        let text = apo_config(&build_chain(&s));
        assert!(text.contains("Copy: L=1.5000*L+-0.5000*R R=-0.5000*L+1.5000*R"), "{text}");
    }

    #[test]
    fn disabled_writes_no_filters() {
        let mut s = flat();
        s.bands[5] = 6.0;
        s.enabled = false;
        let c = build_chain(&s);
        assert!(c.is_flat() && !apo_config(&c).contains("Filter"));
    }

    #[test]
    fn preset_matching() {
        assert_eq!(match_preset(&[0.0; BAND_COUNT]), "Flat");
        let mut b = [0.0; BAND_COUNT];
        b[3] = 1.0;
        assert_eq!(match_preset(&b), "Custom");
    }
}