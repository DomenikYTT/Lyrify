//! Overlay-Konfiguration und Funktionsfenster.

use crate::config::{hex_rgb, rgb_hex, save_config, Config};
use crate::render;
use crate::Shared;
use crate::navbar::{accent_alpha, category_window, item_bases, liquid_indicator, Category};
use eframe::egui::{self, Color32, Key, RichText, Stroke};
use std::ops::RangeInclusive;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const BG: Color32 = Color32::from_rgb(0x0D, 0x10, 0x15);
const SIDEBAR: Color32 = Color32::from_rgb(0x11, 0x15, 0x1C);
const CARD: Color32 = Color32::from_rgb(0x18, 0x1D, 0x26);
const ELEV: Color32 = Color32::from_rgb(0x23, 0x2A, 0x36);
const BORDER: Color32 = Color32::from_rgb(0x2B, 0x33, 0x41);
/// Sichtbare Slider-Schiene (hebt sich von CARD ab).
const TRACK: Color32 = Color32::from_rgb(0x34, 0x3C, 0x4B);
const MUTED: Color32 = Color32::from_rgb(0xA0, 0xA9, 0xB8);
const GREEN: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
const AMBER: Color32 = Color32::from_rgb(0xF5, 0xC4, 0x51);
const RED: Color32 = Color32::from_rgb(0xFF, 0x7A, 0x88);

#[derive(PartialEq, Clone, Copy)]
enum Feature { Overlay, Equalizer, Settings }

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

// Appearance card order: smaller numbers appear first.
const APPEARANCE_ORDER: &[(&str, i32)] = &[
    ("glow", 1),
    ("pulse", 2),
    ("outline", 3),
    ("gradient", 4),
    ("transparency", 5),
    ("background", 6),
];

/// Kontext, den die Kategorie-Seiten einer Funktion bekommen.
struct PageCtx<'a> {
    app: &'a mut SettingsApp,
    cfg: &'a mut Config,
}

pub struct SettingsApp {
    shared: Arc<Shared>,
    feature: Feature,
    families: Vec<String>,
    capturing: Option<&'static str>,
    eq: crate::equalizer::EqualizerPage,
}

fn accent_color(cfg: &Config) -> Color32 {
    let [r, g, b] = hex_rgb(&cfg.ui_accent_color);
    Color32::from_rgb(r, g, b)
}

/// Mischt eine dunkle Grundfläche mit der gewählten Akzentfarbe.
fn tint(base: Color32, accent: Color32, amount: f32) -> Color32 {
    egui::Color32::from(egui::lerp(
        egui::Rgba::from(base)..=egui::Rgba::from(accent),
        amount.clamp(0.0, 1.0),
    ))
}

impl SettingsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, shared: Arc<Shared>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.extreme_bg_color = ELEV;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        let default_accent = Color32::from_rgb(0xE0, 0x52, 0x5B);
        v.selection.bg_fill = default_accent;
        v.hyperlink_color = default_accent;
        cc.egui_ctx.set_visuals(v);
        load_windows_fonts(&cc.egui_ctx);
        Self { shared, feature: Feature::Overlay, families: render::system_families(), capturing: None, eq: crate::equalizer::EqualizerPage::new() }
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
        .rounding(16.0)
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(16.0));
            if let Some(s) = subtitle {
                ui.label(RichText::new(s).color(MUTED).size(12.0));
            }
            ui.add_space(6.0);
            add(ui);

            // Karten bleiben neutral anthrazit; Akzentfarbe ist Bedienelementen vorbehalten.

        });
    ui.add_space(12.0);
}

fn header(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).strong().size(26.0));
    ui.label(RichText::new(sub).color(MUTED));
    ui.add_space(14.0);
}

/// Eigener Slider: sichtbare Schiene, Akzent-Füllung bis zum Regler,
/// gefüllter Knopf mit Hover-Glow und daneben ein editierbares Wert-Badge.
fn slider_core(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    suffix: &str,
    decimals: usize,
) {
    let accent = ui.visuals().selection.bg_fill;
    let (min, max) = (*range.start(), *range.end());
    ui.label(RichText::new(label).color(MUTED));
    ui.horizontal(|ui| {
        let badge_w = 82.0;
        let w = (ui.available_width() - badge_w - ui.spacing().item_spacing.x - 4.0).max(120.0);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click_and_drag());

        let pad = 10.0;
        let rail = egui::Rect::from_min_max(
            egui::pos2(rect.left() + pad, rect.center().y - 3.0),
            egui::pos2(rect.right() - pad, rect.center().y + 3.0),
        );

        // Klicken oder Ziehen setzt den Wert.
        if resp.dragged() || resp.clicked() {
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
        let active = resp.hovered() || resp.dragged();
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
        painter.circle_filled(knob, r, Color32::WHITE);
        painter.circle_stroke(knob, r, Stroke::new(2.0_f32, accent));

        let speed = if step > 0.0 { step } else { (max - min) / 300.0 };
        ui.add_sized(
            [badge_w, 24.0],
            egui::DragValue::new(value).range(min..=max).speed(speed).suffix(suffix).fixed_decimals(decimals),
        );
    });
    ui.add_space(6.0);
}

fn slider_i(ui: &mut egui::Ui, label: &str, v: &mut i32, range: RangeInclusive<i32>, suffix: &str) {
    let mut f = *v as f64;
    slider_core(ui, label, &mut f, (*range.start() as f64)..=(*range.end() as f64), 1.0, suffix, 0);
    *v = f.round() as i32;
}

fn slider_f(ui: &mut egui::Ui, label: &str, v: &mut f32, range: RangeInclusive<f32>, step: f64, suffix: &str) {
    let mut f = *v as f64;
    let decimals = if step.fract() == 0.0 { 0 } else { 1 };
    slider_core(ui, label, &mut f, (*range.start() as f64)..=(*range.end() as f64), step, suffix, decimals);
    *v = f as f32;
}

/// Auswahl-Button: ausgewählt = getönte Fläche + Akzentrand + weißer Text,
/// sonst dezente Fläche mit gedämpftem Text. Text bleibt immer lesbar.
fn choice_button(ui: &egui::Ui, text: &str, selected: bool) -> egui::Button<'static> {
    let accent = ui.visuals().selection.bg_fill;
    let (fill, stroke, color) = if selected {
        (tint(CARD, accent, 0.30), Stroke::new(1.5_f32, accent), Color32::WHITE)
    } else {
        (ELEV, Stroke::new(1.0_f32, BORDER), MUTED)
    };
    let mut rt = RichText::new(text.to_owned()).color(color);
    if selected {
        rt = rt.strong();
    }
    egui::Button::new(rt).fill(fill).stroke(stroke).rounding(9.0)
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
            let b = choice_button(ui, text, cur == val).min_size(egui::vec2(0.0, 28.0));
            if ui.add(b).clicked() {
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

    fn page_text(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Text & Position", "Where lyrics appear and how they look.");
        card(ui, "Position", None, |ui| {
            ui.label("Screen position");
            egui::Grid::new("anchors").spacing([6.0, 6.0]).show(ui, |ui| {
                for (i, (val, name)) in ANCHORS.iter().enumerate() {
                    let sel = cfg.anchor == *val;
                    let b = choice_button(ui, name, sel);
                    if ui.add_sized([130.0, 32.0], b).clicked() {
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
    }


    fn page_settings(&mut self, ui: &mut egui::Ui, cfg: &mut Config) {
        header(ui, "Settings", "Customize the Lyrify window and its overall appearance.");
        card(ui, "Accent color", Some("This color is used for selected navigation items, toggles, sliders, and other highlights."), |ui| {
            color_row(ui, "Custom accent", &mut cfg.ui_accent_color);
            ui.add_space(8.0);
            ui.label(RichText::new("Presets").strong().size(13.0));
            ui.horizontal_wrapped(|ui| {
                for (name, value) in [
                    ("Lyrify Red", "#E0525B"),
                    ("Crimson", "#C9364B"),
                    ("Coral", "#F07862"),
                    ("Amber", "#D99A36"),
                    ("Ice", "#55B8C8"),
                    ("White", "#E6EAF0"),
                ] {
                    let selected = cfg.ui_accent_color.eq_ignore_ascii_case(value);
                    let [r, g, b] = hex_rgb(value);
                    let swatch = Color32::from_rgb(r, g, b);
                    let response = ui.add(
                        egui::Button::new(RichText::new(name).color(if selected { Color32::WHITE } else { MUTED }))
                            .fill(if selected { ELEV } else { CARD })
                            .stroke(Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, if selected { swatch } else { BORDER }))
                            .rounding(9.0)
                    );
                    if response.clicked() { cfg.ui_accent_color = value.to_string(); }
                }
            });
            ui.add_space(8.0);
            let [r, g, b] = hex_rgb(&cfg.ui_accent_color);
            let accent = Color32::from_rgb(r, g, b);
            egui::Frame::none().fill(ELEV).stroke(Stroke::new(1.0_f32, BORDER)).rounding(10.0)
                .inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Live preview").strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(&cfg.ui_accent_color).color(MUTED));
                            ui.add_space(8.0);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                            ui.painter().circle_filled(rect.center(), 8.0, accent);
                        });
                    });
                    ui.add_space(6.0);
                    ui.add(egui::ProgressBar::new(0.72).fill(accent).desired_height(7.0).show_percentage());
                });
        });
        card(ui, "Window style", Some("The layout stays the same; these options affect the whole settings window."), |ui| {
            ui.label(RichText::new("Lyrify uses a dark graphite surface, soft borders, rounded cards, and your selected accent color.").color(MUTED));
            ui.add_space(6.0);
            ui.label(RichText::new("More window-wide appearance options can be added here later.").size(12.0).color(MUTED));
        });
    }
}


// --------------------------------------------------------------------------- //
// Liquid-Navigation
// --------------------------------------------------------------------------- //

// Liquid-Indikator, Pillen-Tabs und Nav-Bar liegen in navbar.rs.

/// Navigations-Button ohne eigene Füllung: Fläche + Liquid-Indikator werden
/// darunter vom Aufrufer gezeichnet, der Button liefert nur Rand und Text.
fn animated_nav_button(
    ui: &mut egui::Ui,
    id: &'static str,
    label: &str,
    selected: bool,
    accent: Color32,
    width: f32,
    height: f32,
) -> egui::Response {
    let t = ui.ctx().animate_bool_with_time(egui::Id::new(id), selected, 0.22);
    let text_color: Color32 = egui::lerp(egui::Rgba::from(MUTED)..=egui::Rgba::from(Color32::WHITE), t).into();
    let border_color: Color32 = egui::lerp(egui::Rgba::from(BORDER)..=egui::Rgba::from(accent_alpha(accent, 0)), t).into();

    ui.add_sized(
        [width, height],
        egui::Button::new(RichText::new(label).color(text_color).strong())
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0_f32, border_color))
            .rounding(9.0),
    )
}

fn nav_item(ui: &mut egui::Ui, id: &'static str, label: &str, selected: bool, accent: Color32) -> egui::Response {
    let width = ui.available_width();
    animated_nav_button(ui, id, label, selected, accent, width, 38.0)
}

/// Ein Feature-Button mit integriertem An/Aus-Switch (Overlay, Equalizer …).
///
/// Der linke Bereich wählt das Feature aus.
/// Der rechte Bereich schaltet das Feature unabhängig davon ein oder aus.
/// uid=0(root) gid=0(root) groups=0(root) muss pro Feature eindeutig sein (Animationszustand und Klickflächen).
/// Rückgabe: (Feature angeklickt, Button-Rechteck, gehovert)
fn animated_feature_button(
    ui: &mut egui::Ui,
    id: &'static str,
    label: &str,
    value: &mut bool,
    selected: bool,
    accent: Color32,
    width: f32,
    height: f32,
) -> (bool, egui::Rect, bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());

    let track_width = 38.0;
    let track_height = 22.0;
    let track_gap = 7.0;

    let track_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - track_width * 0.5 - 8.0, rect.center().y),
        egui::vec2(track_width, track_height),
    );
    let label_rect = egui::Rect::from_min_max(rect.min, egui::pos2(track_rect.left() - track_gap, rect.bottom()));

    let label_response = ui.interact(label_rect, egui::Id::new((id, "label")), egui::Sense::click());
    let switch_response = ui.interact(track_rect, egui::Id::new((id, "switch")), egui::Sense::click());
    if switch_response.clicked() {
        *value = !*value;
    }

    let selection_t = ui.ctx().animate_bool_with_time(egui::Id::new((id, "selection")), selected, 0.22);
    let text_color: Color32 = egui::lerp(egui::Rgba::from(MUTED)..=egui::Rgba::from(Color32::WHITE), selection_t).into();
    let border_color: Color32 =
        egui::lerp(egui::Rgba::from(BORDER)..=egui::Rgba::from(accent_alpha(accent, 0)), selection_t).into();

    let painter = ui.painter();
    // Keine eigene Füllung – Fläche und Liquid-Indikator liegen darunter.
    painter.rect_stroke(rect, 9.0, Stroke::new(1.0_f32, border_color));

    painter.text(
        egui::pos2(rect.left() + 13.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        text_color,
    );

    // Switch-Hintergrund: immer die Gegenfarbe zum Feature-Button.
    let track_fill: Color32 = egui::lerp(egui::Rgba::from(accent)..=egui::Rgba::from(CARD), selection_t).into();
    painter.rect_filled(track_rect, 11.0, track_fill);
    painter.rect_stroke(
        track_rect,
        11.0,
        Stroke::new(1.0_f32, if selected { BORDER } else { accent_alpha(accent, 180) }),
    );

    // Der weiße Schiebeknopf zeigt den tatsächlichen Ein-/Aus-Zustand des Features.
    let knob_t = ui.ctx().animate_bool(egui::Id::new((id, "knob")), *value);
    let knob_x = egui::lerp((track_rect.left() + 11.0)..=(track_rect.right() - 11.0), knob_t);
    painter.circle_filled(egui::pos2(knob_x, track_rect.center().y), 8.0, Color32::WHITE);

    let hovered = label_response.hovered() || switch_response.hovered();
    (label_response.clicked(), rect, hovered)
}


impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // X beendet Lyrify immer vollständig.
        if ctx.input(|i| i.viewport().close_requested()) {
            save_config(&self.shared.cfg.lock().unwrap());
            std::process::exit(0);
        }

        let orig = self.shared.cfg.lock().unwrap().clone();
        let mut cfg = orig.clone();
        let accent = accent_color(&cfg);
        // Akzentfarbe nur für Buttons und aktive Bedienelemente verwenden.
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.extreme_bg_color = ELEV;
        visuals.faint_bg_color = CARD;
        visuals.widgets.noninteractive.bg_fill = CARD;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        visuals.widgets.inactive.bg_fill = CARD;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        visuals.widgets.hovered.bg_fill = ELEV;
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent_alpha(accent, 125));
        visuals.widgets.active.bg_fill = accent;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, accent);
        // Buttons/DragValues nutzen weak_bg_fill – leicht abgesetzt von der Karte.
        visuals.widgets.inactive.weak_bg_fill = ELEV;
        visuals.widgets.hovered.weak_bg_fill = tint(ELEV, accent, 0.12);
        visuals.widgets.active.weak_bg_fill = tint(ELEV, accent, 0.25);

        // Auswahlfarbe = Akzent; Text auf ausgewählten Elementen weiß,
        // sonst verschwindet er auf der Akzentfläche (z. B. ComboBox-Einträge).
        visuals.selection.bg_fill = accent;
        visuals.selection.stroke = Stroke::new(1.5_f32, Color32::WHITE);

        visuals.hyperlink_color = accent;
        ctx.set_visuals(visuals);

        egui::SidePanel::left("side").exact_width(230.0)
            .frame(egui::Frame::none().fill(SIDEBAR).inner_margin(egui::Margin::same(16.0)))
            .show(ctx, |ui| {
                ui.label(RichText::new("♫  Lyrify").strong().size(18.0));
                ui.add_space(24.0);
                ui.label(RichText::new("FUNCTIONS").size(10.0).strong().color(MUTED));
                ui.add_space(8.0);
                
                let overlay_selected = self.feature == Feature::Overlay;
                let button_width = ui.available_width();

                // Platzhalter: hier landen später Flächen + Liquid-Indikator (unter den Buttons).
                let liquid_slot = ui.painter().add(egui::Shape::Noop);
                let mut items: Vec<(egui::Rect, bool)> = Vec::new();

                let (clicked, rect, hovered) =
                    animated_feature_button(ui, "overlay", crate::FUNCTION_OVERLAY, &mut cfg.visible, overlay_selected, accent, button_width, 42.0);
                items.push((rect, hovered));
                if clicked {
                    self.feature = Feature::Overlay;
                }

                ui.add_space(6.0);

                let (clicked, rect, hovered) = animated_feature_button(
                    ui,
                    "equalizer",
                    crate::FUNCTION_EQUALIZER,
                    &mut cfg.eq_enabled,
                    self.feature == Feature::Equalizer,
                    accent,
                    button_width,
                    42.0,
                );
                items.push((rect, hovered));
                if clicked {
                    self.feature = Feature::Equalizer;
                }
                ui.add_space(6.0);
                let r = nav_item(ui, "feature-settings-selection", "Settings", self.feature == Feature::Settings, accent);
                items.push((r.rect, r.hovered()));
                if r.clicked() {
                    self.feature = Feature::Settings;
                }

                let sel = match self.feature {
                    Feature::Overlay => 0,
                    Feature::Equalizer => 1,
                    Feature::Settings => 2,
                };
                let mut shapes = item_bases(&items);
                shapes.extend(liquid_indicator(ui.ctx(), egui::Id::new("liquid-sidebar"), items[sel].0, accent, 9.0));
                ui.painter().set(liquid_slot, egui::Shape::Vec(shapes));

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    if ui.add_sized([ui.available_width(), 34.0], egui::Button::new(RichText::new("Exit").color(RED))).clicked() {
                        save_config(&self.shared.cfg.lock().unwrap());
                        std::process::exit(0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(egui::Margin { left: 30.0, right: 30.0, top: 22.0, bottom: 20.0 }))
            .show(ctx, |ui| {
                if self.feature == Feature::Settings {
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        self.page_settings(ui, &mut cfg);
                    });
                } else if self.feature == Feature::Equalizer {
                    egui::ScrollArea::vertical().id_salt("equalizer-scroll").auto_shrink([false, false]).show(ui, |ui| {
                        self.eq.ui(ui, &mut cfg);
                    });
                } else {
                    // Overlay-Funktion: Unterkategorien über die gemeinsame Nav-Bibliothek.
                    let names = crate::OVERLAY_CONFIG_CATEGORIES;
                    let categories = [
                        Category::new(1, names[0], |p: &mut PageCtx, ui: &mut egui::Ui| p.app.page_text(ui, p.cfg)),
                        Category::new(2, names[1], |p: &mut PageCtx, ui: &mut egui::Ui| p.app.page_anim(ui, p.cfg)),
                        Category::new(3, names[2], |p: &mut PageCtx, ui: &mut egui::Ui| p.app.page_look(ui, p.cfg)),
                        Category::new(4, names[3], |p: &mut PageCtx, ui: &mut egui::Ui| p.app.page_behavior(ui, p.cfg)),
                    ];
                    let mut page = PageCtx { app: &mut *self, cfg: &mut cfg };
                    category_window(ui, "overlay", accent, &mut page, &categories);
                }
            });

        // Equalizer-Einstellungen an Equalizer APO weitergeben (auch wenn die Seite nicht offen ist).
        self.eq.tick(&cfg);

        if cfg != orig {
            *self.shared.cfg.lock().unwrap() = cfg;
            self.shared.dirty.store(true, Ordering::Relaxed);
        }
        ctx.request_repaint_after(Duration::from_millis(16));
    }
}


// Eigentliche Overlay-Fenster-, Rendering- und Laufzeitlogik.
pub(crate) mod overlay_runtime {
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