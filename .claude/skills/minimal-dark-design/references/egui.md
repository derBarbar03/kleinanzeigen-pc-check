# Minimal Dark in egui / eframe

Getestet mit egui und eframe 0.38. In älteren Versionen heißt `corner_radius` noch `rounding`, und `Panel::left` heißt `SidePanel::left`.

## Einrichtung

`Cargo.toml`, für die Windows-Akzentfarbe:

```toml
[target.'cfg(windows)'.dependencies]
winreg = "0.55"
```

Das Modul unten als `src/theme.rs` anlegen und beim Start anwenden:

```rust
mod theme;

// in App::new
let accent = theme::accent(settings.accent); // Option<[u8; 3]>, None = Windows-Farbe
theme::install_fonts(&cc.egui_ctx);
theme::apply(&cc.egui_ctx, accent);
```

Nach einer Änderung der Akzentfarbe in den Einstellungen `theme::apply(ui.ctx(), neue_farbe)` erneut aufrufen.

## Layout

```rust
fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
    // Kopfleiste
    let bar = egui::Frame::new().fill(theme::BAR).inner_margin(egui::Margin::symmetric(10, 7));
    egui::Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui));
    // Seitenleiste
    let side = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 0, right: 8, top: 0, bottom: 0 });
    egui::Panel::left("nav").frame(side).resizable(false).exact_size(200.0).show(ui, |ui| self.sidebar(ui));
    // optional: Detailspalte rechts
    // Inhalt
    let central = egui::Frame::central_panel(&ui.ctx().global_style()).inner_margin(egui::Margin { left: 20, right: 16, top: 14, bottom: 10 });
    egui::CentralPanel::default().frame(central).show(ui, |ui| {
        theme::page_title(ui, "Einstellungen", self.accent);
        ui.add_space(8.0);
        // Seiteninhalt
    });
}

fn sidebar(&mut self, ui: &mut egui::Ui) {
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.label(egui::RichText::new("App-Name").size(17.0).strong().color(self.accent));
    });
    ui.add_space(14.0);
    ui.spacing_mut().item_spacing.y = 4.0;
    for (tab, name) in [(Tab::A, "Übersicht"), (Tab::B, "Einstellungen")] {
        if theme::nav_item(ui, self.tab == tab, name, self.accent).clicked() {
            self.tab = tab;
        }
    }
    // Status unten
    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(12.0);
        ui.label(egui::RichText::new(&self.status).small().color(theme::TEXT_MUTED));
    });
}
```

Breite Aktionen nebeneinander:

```rust
ui.horizontal(|ui| {
    let w = ((ui.available_width() - 3.0 * ui.spacing().item_spacing.x) / 4.0).clamp(120.0, 260.0);
    if theme::wide_button(ui, "Speichern", w).clicked() { /* … */ }
    if theme::wide_button(ui, "Verwerfen", w).clicked() { /* … */ }
});
```

Formulare als `egui::Grid` mit zwei Spalten, Abschnittstitel über `theme::section_title`. Im Grid ist `add_space` verboten (Debug-Panic), Abstand dort mit einer leeren Zeile: `ui.label(""); ui.end_row();`.

Tabellen mit `egui_extras::TableBuilder` übernehmen Kopf-, Hover- und Auswahlfarbe aus `visuals.table`. Damit ein Klick auf eine Zeile ankommt, vor der Tabelle `ui.style_mut().interaction.selectable_labels = false;` setzen.

Dezimalzahlen mit Komma in `DragValue`:

```rust
fn dec(v: &mut f64, decimals: usize) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .fixed_decimals(decimals)
        .custom_formatter(move |n, _| format!("{n:.decimals$}").replace('.', ","))
        .custom_parser(|t| t.trim().replace(',', ".").parse().ok())
}
```

## theme.rs

```rust
//! Minimal Dark: flaches, eckiges Dunkel-Design nach dem Steam-Theme von SaiyajinK.
//! Akzentfarbe wie im Theme aus der Windows-Akzentfarbe, sonst Orange.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Shadow, Stroke};
use std::sync::Arc;

/// Hintergrund der Inhaltsflächen
pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
/// Leisten, aktive Navigation, Kopfzeilen
pub const BAR: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
/// Schaltflächen, Karten
pub const SURFACE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// Linien und Rahmen
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Hover auf Flächen
pub const HOVER: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2f);
/// Eingabefelder
pub const INPUT: Color32 = Color32::from_rgb(0x0c, 0x0c, 0x0c);
pub const TEXT: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xdc);
pub const TEXT_STRONG: Color32 = Color32::from_rgb(0xf2, 0xf2, 0xf2);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xb9, 0xbe, 0xc4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8b, 0x92, 0x9a);
/// Erfolg, Deal
pub const GREEN: Color32 = Color32::from_rgb(0x21, 0xd0, 0x83);
/// Negativ, Fehler
pub const RED: Color32 = Color32::from_rgb(0xf1, 0x24, 0x46);
/// Schätzungen, mögliche Deals
pub const BLUE: Color32 = Color32::from_rgb(0x42, 0x8f, 0xd8);
/// Hinweise
pub const YELLOW: Color32 = Color32::from_rgb(0xe3, 0xb3, 0x41);
/// Akzent, wenn Windows keinen liefert: Orange wie im Screenshot
pub const ACCENT_DEFAULT: [u8; 3] = [0xca, 0x50, 0x10];

/// Windows-Akzentfarbe aus der Registry (DWM AccentColor, Format 0xAABBGGRR).
#[cfg(windows)]
pub fn system_accent() -> Option<[u8; 3]> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\DWM").ok()?;
    let v: u32 = key.get_value("AccentColor").ok()?;
    Some([(v & 0xff) as u8, ((v >> 8) & 0xff) as u8, ((v >> 16) & 0xff) as u8])
}

#[cfg(not(windows))]
pub fn system_accent() -> Option<[u8; 3]> {
    None
}

/// Akzentfarbe: eigene Wahl, sonst Windows, sonst Orange.
pub fn accent(custom: Option<[u8; 3]>) -> Color32 {
    let [r, g, b] = custom.or_else(system_accent).unwrap_or(ACCENT_DEFAULT);
    Color32::from_rgb(r, g, b)
}

/// Mischung a -> b, t = Anteil von b
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Systemschrift statt der egui-Schrift, wenn vorhanden (Segoe UI unter Windows).
/// Die egui-Schriften bleiben als Rückfall für Zeichen wie ★ und ◇.
pub fn install_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    let Some(bytes) = candidates.iter().find_map(|p| std::fs::read(p).ok()) else { return };
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("system".into(), Arc::new(FontData::from_owned(bytes)));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
    ctx.set_fonts(fonts);
}

/// Wendet Minimal Dark auf alle egui-Stile an.
pub fn apply(ctx: &egui::Context, accent: Color32) {
    ctx.all_styles_mut(|style| {
        let square = CornerRadius::ZERO;
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.panel_fill = BG;
        v.window_fill = BAR;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = square;
        v.menu_corner_radius = square;
        v.window_shadow = Shadow { offset: [0, 6], blur: 16, spread: 0, color: Color32::from_black_alpha(140) };
        v.popup_shadow = Shadow { offset: [0, 4], blur: 10, spread: 0, color: Color32::from_black_alpha(140) };
        v.extreme_bg_color = INPUT;
        v.faint_bg_color = Color32::from_rgb(0x16, 0x16, 0x16);
        v.hyperlink_color = accent;
        v.warn_fg_color = YELLOW;
        v.error_fg_color = RED;
        v.selection.bg_fill = mix(BG, accent, 0.35);
        v.selection.stroke = Stroke::new(1.0, TEXT_STRONG);
        v.text_cursor.stroke = Stroke::new(2.0, accent);
        v.table.header_fill = BAR;
        v.table.stripe_fill = Some(Color32::from_rgb(0x16, 0x16, 0x16));
        v.table.hovered_row_fill = Some(BAR);
        v.table.selected_row_fill = Some(mix(BG, accent, 0.22));
        v.table.corner_radius = square;

        let w = &mut v.widgets;
        // Labels, Linien, Rahmen
        w.noninteractive.bg_fill = BG;
        w.noninteractive.weak_bg_fill = BG;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        // Schaltflächen, Felder in Ruhe: flach, ohne Rahmen
        w.inactive.bg_fill = SURFACE;
        w.inactive.weak_bg_fill = SURFACE;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        // Hover: hellere Fläche, Rahmen in Akzentfarbe
        w.hovered.bg_fill = HOVER;
        w.hovered.weak_bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, accent);
        w.hovered.fg_stroke = Stroke::new(1.5, TEXT_STRONG);
        w.hovered.expansion = 0.0;
        // Gedrückt
        w.active.bg_fill = mix(SURFACE, accent, 0.35);
        w.active.weak_bg_fill = mix(SURFACE, accent, 0.35);
        w.active.bg_stroke = Stroke::new(1.0, accent);
        w.active.fg_stroke = Stroke::new(1.5, TEXT_STRONG);
        w.active.expansion = 0.0;
        // Geöffnete Menüs
        w.open.bg_fill = BAR;
        w.open.weak_bg_fill = BAR;
        w.open.bg_stroke = Stroke::new(1.0, accent);
        w.open.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
        for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            wv.corner_radius = square;
        }

        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(8.0, 6.0);
        s.button_padding = egui::vec2(12.0, 5.0);
        s.interact_size.y = 26.0;
        s.menu_margin = Margin::same(6);
        s.window_margin = Margin::same(10);
        // Scrollbalken wie im Theme: feste Leiste, Griff in Flächenfarbe
        s.scroll = egui::style::ScrollStyle::solid();
        s.scroll.bar_width = 10.0;
        style.animation_time = 0.2;
    });
}

/// Navigationspunkt wie in Millennium: volle Breite, aktiv mit Akzentrahmen und Akzentschrift.
pub fn nav_item(ui: &mut egui::Ui, selected: bool, text: &str, accent: Color32) -> egui::Response {
    let height = 30.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::click());
    let painter = ui.painter();
    let hovered = resp.hovered();
    let (fill, stroke, color) = if selected {
        (BAR, Stroke::new(1.0, accent), accent)
    } else if hovered {
        (BAR, Stroke::new(1.0, BORDER), TEXT_STRONG)
    } else {
        (BG, Stroke::new(1.0, BORDER), TEXT_SOFT)
    };
    painter.rect(rect.shrink(0.5), CornerRadius::same(3), fill, stroke, egui::StrokeKind::Inside);
    painter.text(rect.left_center() + egui::vec2(12.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(15.0), color);
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Seitentitel in Akzentfarbe
pub fn page_title(ui: &mut egui::Ui, text: &str, accent: Color32) {
    ui.label(egui::RichText::new(text).size(22.0).color(accent));
}

/// Abschnittstitel: Akzentfarbe, klein
pub fn section_title(ui: &mut egui::Ui, text: &str, accent: Color32) {
    ui.label(egui::RichText::new(text).size(15.0).color(accent));
}

/// Breite, flache Schaltfläche wie "Install a theme"
pub fn wide_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 32.0], egui::Button::new(egui::RichText::new(text).color(TEXT_STRONG)))
}
```
