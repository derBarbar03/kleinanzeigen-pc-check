# Minimal Dark in anderen Frameworks

Die Werte sind dieselben wie in SKILL.md. Hier steht nur, wo sie im jeweiligen System hingehören. Immer: Ecken 0, keine Schatten auf Flächen, Akzent nur für Aktives und Titel.

## Qt / PySide / PyQt (QSS)

```css
QWidget { background: #121212; color: #dcdcdc; font-family: "Segoe UI"; font-size: 10pt; }
QMainWindow::separator, QFrame[frameShape="5"] { background: #262626; }
QToolBar, QMenuBar, QStatusBar { background: #191919; border: none; }
QPushButton { background: #1e1e1e; border: 1px solid transparent; padding: 5px 12px; border-radius: 0; }
QPushButton:hover { background: #2e2e2f; border-color: ACCENT; color: #f2f2f2; }
QPushButton:pressed { background: ACCENT_DARK; }
QLineEdit, QTextEdit, QPlainTextEdit, QComboBox, QSpinBox { background: #0c0c0c; border: 1px solid transparent; padding: 4px 8px; border-radius: 0; }
QLineEdit:focus, QComboBox:hover { border-color: ACCENT; }
QListWidget#nav::item { border: 1px solid #262626; border-radius: 3px; padding: 6px 12px; margin: 2px 0; color: #b9bec4; }
QListWidget#nav::item:selected { background: #191919; border-color: ACCENT; color: ACCENT; }
QHeaderView::section { background: #191919; border: none; padding: 6px 8px; }
QTableView { gridline-color: #262626; selection-background-color: ACCENT_TINT; alternate-background-color: #161616; }
QScrollBar:vertical { background: transparent; width: 12px; }
QScrollBar::handle:vertical { background: #1e1e1e; border-radius: 4px; min-height: 24px; }
QScrollBar::handle:vertical:hover { background: ACCENT; }
QScrollBar::add-line, QScrollBar::sub-line { height: 0; }
```

ACCENT, ACCENT_DARK und ACCENT_TINT vor dem Laden im Python-Code ersetzen. Windows-Akzent: `winreg.QueryValueEx(winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM"), "AccentColor")[0]` liefert 0xAABBGGRR.

## WPF / WinUI

Ressourcen in `App.xaml` als `SolidColorBrush` mit den Schlüsseln `MdBg`, `MdBar`, `MdSurface`, `MdBorder`, `MdHover`, `MdText`, `MdTextMuted`, `MdAccent`. `MdAccent` aus `SystemParameters.WindowGlassColor` oder unter WinUI aus `SystemAccentColor` nehmen. In allen Control-Templates `CornerRadius="0"`, keine `DropShadowEffect`. Navigation als `ListBox` mit eigenem `ItemContainerStyle`: `BorderBrush=MdBorder`, `CornerRadius="3"`, ausgewählt `BorderBrush=MdAccent` und `Foreground=MdAccent`.

## Tkinter / CustomTkinter

Tkinter: `ttk.Style().theme_use("clam")` als Basis, dann `configure` für `TFrame`, `TLabel`, `TButton`, `TEntry`, `Treeview` mit den Farben und `relief="flat"`, `borderwidth=0`. Hover über `style.map("TButton", background=[("active", "#2e2e2f")])`.
CustomTkinter: `corner_radius=0` an jedem Widget, `fg_color="#1e1e1e"`, `hover_color="#2e2e2f"`, `border_color=ACCENT` für die Hauptaktion. Fenster `fg_color="#121212"`.

## Flutter

`ThemeData(brightness: Brightness.dark, scaffoldBackgroundColor: Color(0xFF121212), colorScheme: ColorScheme.dark(primary: accent, surface: Color(0xFF1E1E1E)), dividerColor: Color(0xFF262626))`. Für Buttons, Karten, Eingaben `shape: RoundedRectangleBorder(borderRadius: BorderRadius.zero)` und `elevation: 0`. Navigation als `NavigationRail` mit eigenem Stil oder eigene Liste.

## SwiftUI

Farben als `Color(hex:)`-Erweiterung in einer Datei `Theme.swift`. `.buttonStyle(.plain)` mit eigenem `ButtonStyle`: Hintergrund `#1e1e1e`, bei Hover `#2e2e2f` plus `.overlay(Rectangle().stroke(accent))`. Keine `.cornerRadius`, keine `.shadow`. Akzent aus `Color.accentColor`, der die Systemfarbe liefert.

## Terminal-Oberflächen (TUI)

Ratatui, Textual, Bubble Tea: Hintergrund `#121212`, Rahmen `#262626` mit einfachen Linien, aktiver Rahmen und Titel im Akzent, Text `#dcdcdc`, Nebeninfos `#8b929a`. Keine abgerundeten Rahmen-Zeichen.
