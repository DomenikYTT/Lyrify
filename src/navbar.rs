//! Navigations-Bibliothek für Lyrify.
//!
//! Alles, was mit Navigation zu tun hat, liegt hier an einer Stelle, damit jede
//! Funktion (Overlay, künftige Funktionen …) exakt gleich aussieht und animiert:
//!
//! - [`category_window`] – komplette Seite: Pillen-Nav-Bar oben + Inhalt der
//!   gewählten Unterkategorie darunter. Das ist der normale Einstieg.
//! - [`nav_bar`]         – nur die Pillen-Nav-Bar (falls man den Inhalt selbst zeichnen will).
//! - [`liquid_indicator`] / [`item_bases`] – die Liquid-Animation als Bausteine,
//!   z. B. für die Sidebar.
//!
//! # Beispiel: neue Funktion mit eigenen Unterkategorien
//!
//! ```ignore
//! use crate::navbar::{category_window, Category};
//!
//! // Alles, was die Seiten brauchen, kommt in einen Kontext.
//! struct MyCtx<'a> { app: &'a mut SettingsApp, cfg: &'a mut Config }
//!
//! let mut ctx = MyCtx { app: &mut *self, cfg: &mut cfg };
//! let categories = [
//!     Category::new(1, "General",  |c: &mut MyCtx, ui| c.app.my_general(ui, c.cfg)),
//!     Category::new(2, "Sources",  |c: &mut MyCtx, ui| c.app.my_sources(ui, c.cfg)),
//!     Category::new(3, "Advanced", |c: &mut MyCtx, ui| { ui.label("Hallo"); }),
//!     // … beliebig viele, 2, 4, 6 …
//! ];
//! category_window(ui, "my-feature", accent, &mut ctx, &categories);
//! ```
//!
//! Die Auswahl wird pro `id` im egui-Speicher gemerkt – jede Funktion behält also
//! ihre eigene zuletzt gewählte Kategorie, ohne dass man selbst State verwalten muss.

use eframe::egui::{self, Color32, Stroke};

// --------------------------------------------------------------------------- //
// Design-Werte der Navigation
// --------------------------------------------------------------------------- //
pub const NAV_OUTER: Color32 = Color32::from_rgb(0x1B, 0x20, 0x2A);
pub const NAV_INNER: Color32 = Color32::from_rgb(0x12, 0x16, 0x1D);
pub const NAV_BORDER: Color32 = Color32::from_rgb(0x2B, 0x33, 0x41);
pub const NAV_ITEM: Color32 = Color32::from_rgb(0x18, 0x1D, 0x26);
pub const NAV_ITEM_HOVER: Color32 = Color32::from_rgb(0x23, 0x2A, 0x36);
pub const TAB_TEXT: Color32 = Color32::from_rgb(0xC9, 0xCF, 0xD9);
/// Bevorzugte Breite eines Tabs; wird automatisch schmaler, wenn viele Kategorien
/// nicht nebeneinander passen.
pub const TAB_W: f32 = 150.0;
pub const TAB_MIN_W: f32 = 90.0;
pub const TAB_H: f32 = 42.0;
/// Abstand Nav-Bar -> Inhalt.
pub const NAV_GAP: f32 = 20.0;

/// Ring (5) + Spur (5) je Seite + Ränder.
const BAR_PADDING: f32 = 2.0 * (5.0 + 5.0) + 2.0;

pub fn accent_alpha(accent: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha)
}

// --------------------------------------------------------------------------- //
// Kategorien
// --------------------------------------------------------------------------- //

/// Inhalt einer Unterkategorie: bekommt den Kontext der Funktion und das Ui.
pub type Content<'a, T> = Box<dyn Fn(&mut T, &mut egui::Ui) + 'a>;

/// Eine Unterkategorie: `{ index, name, content }`.
///
/// - `index`   bestimmt die Reihenfolge (kleiner = weiter links) und dient als
///             stabile ID für die gemerkte Auswahl.
/// - `name`    Text im Tab.
/// - `content` Funktion, die die komplette Settings-Seite dieser Kategorie zeichnet.
pub struct Category<'a, T> {
    pub index: i32,
    pub name: &'a str,
    pub content: Content<'a, T>,
}

impl<'a, T> Category<'a, T> {
    pub fn new(index: i32, name: &'a str, content: impl Fn(&mut T, &mut egui::Ui) + 'a) -> Self {
        Self { index, name, content: Box::new(content) }
    }
}

/// Komplette Kategorie-Seite: zentrierte Nav-Bar + scrollbarer Inhalt der gewählten Kategorie.
///
/// `id` muss pro Funktion eindeutig sein (z. B. "overlay", "my-feature").
/// Gibt den `index` der aktuell gewählten Kategorie zurück.
pub fn category_window<T>(
    ui: &mut egui::Ui,
    id: &str,
    accent: Color32,
    ctx: &mut T,
    categories: &[Category<'_, T>],
) -> Option<i32> {
    if categories.is_empty() {
        return None;
    }

    // Nach `index` sortieren, ohne die übergebene Liste anzufassen.
    let mut order: Vec<usize> = (0..categories.len()).collect();
    order.sort_by_key(|&i| categories[i].index);

    // Gemerkte Auswahl (als Kategorie-index) laden; unbekannt -> erste Kategorie.
    let mem_id = egui::Id::new(("lyrify-nav-selected", id));
    let stored: Option<i32> = ui.ctx().data(|d| d.get_temp(mem_id));
    let mut selected = order
        .iter()
        .position(|&i| Some(categories[i].index) == stored)
        .unwrap_or(0);

    let names: Vec<&str> = order.iter().map(|&i| categories[i].name).collect();
    nav_bar(ui, id, accent, &names, &mut selected);

    let active = &categories[order[selected]];
    ui.ctx().data_mut(|d| d.insert_temp(mem_id, active.index));

    ui.add_space(NAV_GAP);
    egui::ScrollArea::vertical()
        .id_salt(("lyrify-nav-scroll", id, active.index))
        .auto_shrink([false, false])
        .show(ui, |ui| (active.content)(ctx, ui));

    Some(active.index)
}

/// Nur die Pillen-Nav-Bar. `selected` ist die Position in `names`.
/// Gibt `true` zurück, wenn in diesem Frame umgeschaltet wurde.
pub fn nav_bar(ui: &mut egui::Ui, id: &str, accent: Color32, names: &[&str], selected: &mut usize) -> bool {
    if names.is_empty() {
        return false;
    }
    *selected = (*selected).min(names.len() - 1);
    let mut changed = false;

    // Tab-Breite an verfügbaren Platz anpassen (viele Kategorien -> schmaler).
    let n = names.len() as f32;
    let tab_w = ((ui.available_width() - BAR_PADDING) / n).clamp(TAB_MIN_W, TAB_W);
    let bar_w = n * tab_w + BAR_PADDING;

    ui.horizontal(|ui| {
        ui.add_space(((ui.available_width() - bar_w) * 0.5).max(0.0));
        // Äußere Pille: heller Ring mit feinem Rand.
        egui::Frame::none()
            .fill(NAV_OUTER)
            .stroke(Stroke::new(1.0_f32, NAV_BORDER))
            .rounding(999.0)
            .inner_margin(egui::Margin::same(5.0))
            .show(ui, |ui| {
                // Innere Spur: dunkler, darin gleitet die Liquid-Pille.
                egui::Frame::none()
                    .fill(NAV_INNER)
                    .stroke(Stroke::new(1.0_f32, accent_alpha(Color32::WHITE, 10)))
                    .rounding(999.0)
                    .inner_margin(egui::Margin::same(5.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let slot = ui.painter().add(egui::Shape::Noop);
                            let mut items: Vec<(egui::Rect, bool)> = Vec::with_capacity(names.len());

                            for (i, name) in names.iter().enumerate() {
                                let tab_id = egui::Id::new(("lyrify-nav-tab", id, i));
                                let r = pill_tab(ui, tab_id, name, *selected == i, tab_w, TAB_H);
                                items.push((r.rect, r.hovered()));
                                if r.clicked() && *selected != i {
                                    *selected = i;
                                    changed = true;
                                }
                            }

                            // Hover-Schimmer + Liquid-Pille unter den Texten.
                            let sel = *selected;
                            let mut shapes: Vec<egui::Shape> = items
                                .iter()
                                .enumerate()
                                .filter(|(i, (_, h))| *h && *i != sel)
                                .map(|(_, (r, _))| {
                                    egui::Shape::rect_filled(*r, r.height() * 0.5, accent_alpha(Color32::WHITE, 8))
                                })
                                .collect();
                            shapes.extend(liquid_indicator(
                                ui.ctx(),
                                egui::Id::new(("lyrify-nav-liquid", id)),
                                items[sel].0,
                                accent,
                                f32::INFINITY,
                            ));
                            ui.painter().set(slot, egui::Shape::Vec(shapes));
                        });
                    });
            });
    });
    changed
}

/// Ein Tab: kein Rand, keine Fläche – nur Text. Pille und Hover liegen darunter.
fn pill_tab(ui: &mut egui::Ui, id: egui::Id, label: &str, selected: bool, width: f32, height: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let t = ui.ctx().animate_bool_with_time(id, selected, 0.22);
    let hover = ui.ctx().animate_bool_with_time(id.with("hover"), resp.hovered() && !selected, 0.12);
    let text_color: Color32 =
        egui::lerp(egui::Rgba::from(TAB_TEXT)..=egui::Rgba::from(Color32::WHITE), (t + hover * 0.5).min(1.0)).into();
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(15.0), text_color);
    resp
}

// --------------------------------------------------------------------------- //
// Liquid-Animation (Bausteine)
// --------------------------------------------------------------------------- //

/// Animierter "Liquid"-Indikator, der vom alten zum neuen ausgewählten Eintrag fließt.
///
/// Jede Kante wird einzeln nachgeführt: die Kante in Bewegungsrichtung läuft schnell
/// voraus, die hintere zieht langsam nach -> die Pille dehnt sich wie ein Tropfen und
/// zieht sich am Ziel wieder zusammen. Gestreckt wird sie quer leicht schmaler.
/// `rounding = f32::INFINITY` ergibt eine komplett runde Pille.
pub fn liquid_indicator(ctx: &egui::Context, id: egui::Id, target: egui::Rect, accent: Color32, rounding: f32) -> Vec<egui::Shape> {
    const FAST: f32 = 20.0;
    const SLOW: f32 = 8.0;

    let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.05);
    let tgt = [target.left(), target.top(), target.right(), target.bottom()];
    let mut cur: [f32; 4] = ctx.data(|d| d.get_temp(id)).unwrap_or(tgt);

    let mut settled = true;
    for i in 0..4 {
        let delta = tgt[i] - cur[i];
        // links/oben wachsen nach negativ, rechts/unten nach positiv.
        let expanding = if i < 2 { delta < 0.0 } else { delta > 0.0 };
        let k = if expanding { FAST } else { SLOW };
        cur[i] += delta * (1.0 - (-k * dt).exp());
        if (tgt[i] - cur[i]).abs() < 0.25 {
            cur[i] = tgt[i];
        } else {
            settled = false;
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, cur));
    if !settled {
        ctx.request_repaint();
    }

    let mut rect = egui::Rect::from_min_max(egui::pos2(cur[0], cur[1]), egui::pos2(cur[2], cur[3]));
    let stretch_x = (rect.width() / target.width().max(1.0) - 1.0).clamp(0.0, 1.5);
    let stretch_y = (rect.height() / target.height().max(1.0) - 1.0).clamp(0.0, 1.5);
    rect = rect.shrink2(egui::vec2(rect.width() * 0.10 * stretch_y, rect.height() * 0.12 * stretch_x));

    let rounding = rounding.min(rect.height() * 0.5);
    let motion = (stretch_x + stretch_y).min(1.0);
    vec![
        egui::Shape::rect_filled(rect.expand(3.0), rounding + 3.0, accent_alpha(accent, (22.0 + 40.0 * motion) as u8)),
        egui::Shape::rect_filled(rect, rounding, accent),
        egui::Shape::rect_stroke(rect, rounding, Stroke::new(1.0_f32, accent_alpha(Color32::WHITE, 28))),
    ]
}

/// Hintergrund-Flächen von Einträgen (z. B. Sidebar), unter dem Indikator zu zeichnen.
pub fn item_bases(items: &[(egui::Rect, bool)]) -> Vec<egui::Shape> {
    items
        .iter()
        .map(|(r, hovered)| egui::Shape::rect_filled(*r, 9.0, if *hovered { NAV_ITEM_HOVER } else { NAV_ITEM }))
        .collect()
}