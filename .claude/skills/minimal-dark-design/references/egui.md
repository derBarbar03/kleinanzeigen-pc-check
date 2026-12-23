# Minimal Dark in egui / eframe

Getestet mit egui und eframe 0.38.1: kompiliert, gerendert und per Screenshot geprüft. In älteren Versionen heißt `corner_radius` noch `rounding`, `Panel::left` heißt `SidePanel::left`, und `text_edit_bg_color` gibt es erst ab 0.31.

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

Nach einer Änderung der Akzentfarbe in den Einstellungen `theme::apply(ui.ctx(), neue_farbe)` erneut aufrufen. Für eckige Kanten wie die Theme-Option "Square" `RADIUS` auf 0 setzen.

## Layout

```rust
fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
    // Kopfleiste
    let bar = egui::Frame::new().fill(theme::BAR).inner_margin(egui::Margin::symmetric(10, 6));
    egui::Panel::top("top").frame(bar).show(ui, |ui| self.top_bar(ui));
    // Seitenleiste
    let side = egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(8, 0));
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

fn top_bar(&mut self, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        theme::action_button(ui, "Starten", theme::RUNNING);
        if ui.button("Aktualisieren").clicked() { /* … */ }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("Prüfen").clicked() { /* … */ }
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Suchen").desired_width(300.0));
        });
    });
}

fn sidebar(&mut self, ui: &mut egui::Ui) {
    ui.add_space(18.0);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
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

Listen wie die Spieleliste mit `theme::list_row`: Ruhefarbe `TEXT`, `PRESENT` für vorhandene oder `TEXT_MUTED` für fehlende Einträge, Zustandskante `Some(RUNNING)` für "läuft gerade". Für eigene Zeilen `theme::fade(painter, rect, theme::SURFACE)` als Hover-Hintergrund nutzen.

Fortschrittsbalken: `egui::ProgressBar::new(p).fill(theme::PROGRESS).desired_height(4.0).corner_radius(2)`.

Dialogfenster mit Fläche `#121212` statt der Menüfarbe: `egui::Window::new("Titel").frame(theme::dialog_frame(ctx))`.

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

## Grenzen von egui

egui teilt Farben über wenige Zustände für alle Widgets. Drei Details des Themes lassen sich mit `Visuals` allein nicht genau treffen, `apply` nähert sie so an:

- **Eingabefelder**: Bei Hover erscheint ein Akzentrahmen statt der helleren Fläche `#2e2e2f`, bei Fokus ein voller Akzentrahmen statt nur der linken Kante.
- **Checkbox**: Der Haken hat in Ruhe die Textfarbe, erst bei Hover den Akzent.
- **Menüeinträge**: Hover zeigt `#1e1e1e` mit vollem Akzentrahmen statt `#191919` mit Akzentkante links.

Die Theming-API von egui 0.38, `add_widget_theme`, könnte das genau abbilden, ist aber noch experimentell und hinter einem Feature versteckt. Nicht verwenden, solange der Nutzer es nicht will.

## theme.rs

```rust
//! Minimal Dark: flaches Dunkel-Design nach dem Steam-Theme von SaiyajinK.
//! Akzentfarbe wie im Theme aus der Windows-Akzentfarbe, sonst Orange.

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Mesh, Rect, Sense, Shadow,
    Stroke, StrokeKind, vec2,
};
use std::sync::Arc;

/// Hintergrund: Inhalt, Seitenleiste, Schaltflächen in Ruhe (`blacker_alt`)
pub const BG: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
/// Kopfleiste, aktive Navigation, Hover von Menüeinträgen (`blacker`)
pub const BAR: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
/// Hover von Schaltflächen und Listenzeilen (`black`)
pub const SURFACE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
/// Linien, Rahmen, Eingabefelder, Menüfläche, Scroll-Griff (`be_grey`)
pub const BORDER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
/// Eingabe bei Hover, Fläche der Hauptaktion (`greyblack`)
pub const HOVER: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2f);
/// Karten und Kacheln
pub const CARD: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
/// Rahmen um Menüs und Popups
pub const MENU_BORDER: Color32 = Color32::from_rgb(0x39, 0x39, 0x39);
pub const TEXT: Color32 = Color32::from_rgb(0xdc, 0xdc, 0xdc);
pub const TEXT_STRONG: Color32 = Color32::WHITE;
pub const TEXT_SOFT: Color32 = Color32::from_rgb(0xb9, 0xbe, 0xc4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x8b, 0x92, 0x9a);
/// Listeneinträge, die vorhanden oder einsatzbereit sind
pub const PRESENT: Color32 = Color32::from_rgb(0xd6, 0xca, 0xb7);
/// Läuft, online, Starten
pub const RUNNING: Color32 = Color32::from_rgb(0x06, 0xe3, 0x9d);
/// Fortschritt, Erfolg
pub const PROGRESS: Color32 = Color32::from_rgb(0x21, 0xd0, 0x83);
/// Laden, Aktualisieren, Information
pub const BLUE: Color32 = Color32::from_rgb(0x26, 0x99, 0xff);
/// Stoppen, Fehler
pub const RED: Color32 = Color32::from_rgb(0xf1, 0x24, 0x46);
/// Hinweise
pub const YELLOW: Color32 = Color32::from_rgb(0xff, 0xc8, 0x2c);
/// Akzent, wenn Windows keinen liefert: Orange wie im Screenshot
pub const ACCENT_DEFAULT: [u8; 3] = [0xca, 0x50, 0x10];
/// Eckenradius. Theme-Standard "Rounded" = 5, "Square" = 0, "More rounded" = 10.
pub const RADIUS: u8 = 5;
/// Übergänge wie im Theme: 0,25 s
pub const EASE: f32 = 0.25;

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

/// Sucht eine installierte Motiva Sans (Steam-Schrift). Wird nie mitgeliefert.
fn motiva_sans() -> Option<Vec<u8>> {
    let local = std::env::var("LOCALAPPDATA").map(|p| format!("{p}\\Microsoft\\Windows\\Fonts")).unwrap_or_default();
    let dirs = [
        "C:\\Windows\\Fonts",
        local.as_str(),
        "C:\\Program Files (x86)\\Steam\\clientui\\fonts",
        "C:\\Program Files\\Steam\\clientui\\fonts",
    ];
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if n.contains("motiva") && n.contains("regular") && (n.ends_with(".ttf") || n.ends_with(".otf")) {
                if let Ok(bytes) = std::fs::read(e.path()) {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

/// Motiva Sans, sonst Segoe UI, sonst DejaVu. Die egui-Schriften bleiben als Rückfall für Zeichen wie ★ und ◇.
pub fn install_fonts(ctx: &egui::Context) {
    let files = ["C:\\Windows\\Fonts\\segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"];
    let Some(bytes) = motiva_sans().or_else(|| files.iter().find_map(|p| std::fs::read(p).ok())) else { return };
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("system".into(), Arc::new(FontData::from_owned(bytes)));
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "system".into());
    ctx.set_fonts(fonts);
}

/// Wendet Minimal Dark auf alle egui-Stile an.
pub fn apply(ctx: &egui::Context, accent: Color32) {
    ctx.all_styles_mut(|style| {
        let r = CornerRadius::same(RADIUS);
        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = None;
        v.weak_text_color = Some(TEXT_MUTED);
        v.panel_fill = BG;
        // Menüs, Dropdowns und Fenster: Fläche #262626, Rahmen #393939 wie die Kontextmenüs.
        // Für Dialogfenster mit Fläche #121212: egui::Window::new(..).frame(theme::dialog_frame(ctx))
        v.window_fill = BORDER;
        v.window_stroke = Stroke::new(1.0, MENU_BORDER);
        v.window_corner_radius = r;
        v.menu_corner_radius = r;
        v.window_shadow = Shadow { offset: [1, 8], blur: 32, spread: 1, color: Color32::from_black_alpha(153) };
        v.popup_shadow = Shadow { offset: [1, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(153) };
        // Spur von Fortschrittsbalken, Rückfall für Eingaben
        v.extreme_bg_color = BORDER;
        // Eingabefelder: #262626 ohne sichtbaren Rahmen
        v.text_edit_bg_color = Some(BORDER);
        v.faint_bg_color = Color32::from_rgb(0x16, 0x16, 0x16);
        v.hyperlink_color = accent;
        v.warn_fg_color = YELLOW;
        v.error_fg_color = RED;
        // Auswahl: Text und Fokusrahmen im Akzent, Fläche als dunkle Tönung
        v.selection.bg_fill = mix(BG, accent, 0.30);
        v.selection.stroke = Stroke::new(1.0, accent);
        v.text_cursor.stroke = Stroke::new(2.0, accent);
        v.table.header_fill = BAR;
        v.table.stripe_fill = Some(Color32::from_rgb(0x16, 0x16, 0x16));
        v.table.hovered_row_fill = Some(SURFACE);
        v.table.selected_row_fill = Some(mix(BG, accent, 0.22));
        v.table.corner_radius = CornerRadius::ZERO;

        // weak_bg_fill = Fläche von Schaltflächen, bg_fill = Checkbox, Radio, Slider-Griff, Scroll-Griff
        let w = &mut v.widgets;
        // Labels, Trennlinien
        w.noninteractive.bg_fill = BG;
        w.noninteractive.weak_bg_fill = BG;
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        // Ruhe: #121212 mit Rahmen #262626
        w.inactive.weak_bg_fill = BG;
        w.inactive.bg_fill = BORDER;
        w.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
        // Hover: eine Stufe heller, Rahmen und Text im Akzent
        w.hovered.weak_bg_fill = SURFACE;
        w.hovered.bg_fill = HOVER;
        w.hovered.bg_stroke = Stroke::new(1.0, accent);
        w.hovered.fg_stroke = Stroke::new(1.0, accent);
        w.hovered.expansion = 0.0;
        // Gedrückt: Text weiß. Griffe beim Ziehen im Akzent
        w.active.weak_bg_fill = SURFACE;
        w.active.bg_fill = accent;
        w.active.bg_stroke = Stroke::new(1.0, accent);
        w.active.fg_stroke = Stroke::new(1.0, TEXT_STRONG);
        w.active.expansion = 0.0;
        // Geöffnetes Dropdown
        w.open.weak_bg_fill = BAR;
        w.open.bg_fill = BAR;
        w.open.bg_stroke = Stroke::new(1.0, accent);
        w.open.fg_stroke = Stroke::new(1.0, accent);
        for wv in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
            wv.corner_radius = r;
        }

        let s = &mut style.spacing;
        s.item_spacing = vec2(8.0, 6.0);
        s.button_padding = vec2(12.0, 5.0);
        s.interact_size.y = 26.0;
        s.icon_width = 14.0;
        s.icon_width_inner = 9.0;
        s.menu_margin = Margin::same(4);
        s.window_margin = Margin::same(20);
        // Scrollbalken wie im Theme: Spur durchsichtig, Griff #262626, 8 px sichtbar
        s.scroll = egui::style::ScrollStyle::solid();
        s.scroll.bar_width = 8.0;
        s.scroll.bar_inner_margin = 2.0;
        s.scroll.dormant_background_opacity = 0.0;
        s.scroll.active_background_opacity = 0.0;
        s.scroll.interact_background_opacity = 0.0;
        style.animation_time = EASE;
    });
}

/// Rahmen für Dialogfenster: Fläche #121212, Rahmen #262626, 20 px Innenabstand.
pub fn dialog_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.global_style()).fill(BG).stroke(Stroke::new(1.0, BORDER))
}

/// Navigationspunkt wie die Einstellungs-Tabs: Kasten mit Rahmen #262626.
/// Hover und aktiv: Rahmen und Text im Akzent, der Kasten rückt 2 bzw. 6 px ein.
pub fn nav_item(ui: &mut egui::Ui, selected: bool, text: &str, accent: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let hovered = resp.hovered();
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), hovered && !selected, EASE);
    let s = ui.ctx().animate_bool_with_time(resp.id.with("s"), selected, EASE);
    let k = h.max(s);
    let inset = 2.0 * h + 6.0 * s;
    let fill = if selected { BAR } else { BG };
    let stroke = BORDER.lerp_to_gamma(accent, k);
    let color = if resp.is_pointer_button_down_on() && !selected { TEXT_STRONG } else { TEXT_SOFT.lerp_to_gamma(accent, k) };
    let painter = ui.painter();
    painter.rect(rect.shrink2(vec2(inset, 0.0)), CornerRadius::same(RADIUS), fill, Stroke::new(1.0, stroke), StrokeKind::Inside);
    painter.text(rect.left_center() + vec2(12.0 + inset, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(14.0), color);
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

/// Breite Schaltfläche wie "Install a theme". Farben kommen aus `apply`.
pub fn wide_button(ui: &mut egui::Ui, text: &str, width: f32) -> egui::Response {
    ui.add_sized([width, 32.0], egui::Button::new(text))
}

/// Hauptaktion wie Spielen, Installieren, Stoppen: Fläche #2e2e2f, Text in `color`.
/// Bei Hover füllt sich die Fläche mit `color`, der Text wird weiß.
/// Farben: RUNNING zum Starten, BLUE zum Laden, RED zum Stoppen, sonst der Akzent.
pub fn action_button(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(14.0), Color32::PLACEHOLDER);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 32.0, 32.0), Sense::click());
    let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), EASE);
    let fill = HOVER.lerp_to_gamma(color, t);
    let text_color = color.lerp_to_gamma(Color32::WHITE, t);
    ui.painter().rect_filled(rect, CornerRadius::same(RADIUS), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, text_color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Waagerechter Ausblend-Verlauf wie bei Listenzeilen im Theme:
/// links `color` voll bis zur Hälfte, dann nach rechts durchsichtig.
pub fn fade(painter: &egui::Painter, rect: Rect, color: Color32) {
    let mid = rect.left() + rect.width() * 0.5;
    let mut mesh = Mesh::default();
    for (x, c) in [(rect.left(), color), (mid, color), (rect.right(), Color32::TRANSPARENT)] {
        mesh.colored_vertex(egui::pos2(x, rect.top()), c);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), c);
    }
    for i in 0..2u32 {
        let b = i * 2;
        mesh.add_triangle(b, b + 1, b + 2);
        mesh.add_triangle(b + 1, b + 2, b + 3);
    }
    painter.add(mesh);
}

/// Listenzeile wie die Spieleliste. `color` ist die Ruhefarbe, etwa TEXT, PRESENT oder RUNNING.
/// `edge` zeichnet eine Zustandskante links, etwa Some(RUNNING) für "läuft gerade".
pub fn list_row(ui: &mut egui::Ui, text: &str, color: Color32, selected: bool, edge: Option<Color32>, accent: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    if hovered || selected {
        fade(painter, rect, SURFACE);
    }
    if let Some(edge) = edge {
        let w = if hovered { 3.0 } else { 1.0 };
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(w, rect.height())), 0.0, edge);
    }
    let text_color = if selected {
        accent
    } else if hovered {
        if color == PRESENT { accent } else { TEXT_STRONG }
    } else {
        color
    };
    painter.text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, text, FontId::proportional(12.5), text_color);
    resp
}
```
