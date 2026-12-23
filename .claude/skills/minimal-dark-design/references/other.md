# Minimal Dark in anderen Frameworks

Die Werte sind dieselben wie in SKILL.md. Hier steht nur, wo sie im jeweiligen System hingehören. Immer: ein Eckenradius für alles, Standard 5 px, keine Schatten auf Flächen, Rahmen 1 px `#262626`, bei Hover Rahmen und Text im Akzent, Übergänge 0,25 s, wo das Framework sie kann.

## Qt / PySide / PyQt (QSS)

```css
QWidget { background: #121212; color: #dcdcdc; font-family: "Motiva Sans", "Segoe UI"; font-size: 10pt; }
QMainWindow::separator, QFrame[frameShape="4"], QFrame[frameShape="5"] { background: #262626; }
QToolBar, QMenuBar, QStatusBar { background: #191919; border: none; }
QMenuBar::item { color: #8b929a; padding: 4px 10px; border: 1px solid transparent; border-radius: 5px; }
QMenuBar::item:selected { background: #191919; color: ACCENT; border-color: ACCENT; }

QPushButton { background: #121212; border: 1px solid #262626; border-radius: 5px; padding: 5px 12px; }
QPushButton:hover { background: #1e1e1e; border-color: ACCENT; color: ACCENT; }
QPushButton:pressed { color: #ffffff; }
QPushButton:disabled { color: #8b929a; }
QPushButton[role="action"] { background: #2e2e2f; border: none; color: STATUS; }
QPushButton[role="action"]:hover { background: STATUS; color: #ffffff; }

QLineEdit, QTextEdit, QPlainTextEdit, QSpinBox, QComboBox { background: #262626; color: #dfe3e6; border: none;
  border-left: 1px solid transparent; border-radius: 5px; padding: 5px 10px; font-weight: 300; }
QLineEdit:hover, QSpinBox:hover { background: #2e2e2f; }
QLineEdit:focus, QTextEdit:focus, QPlainTextEdit:focus, QSpinBox:focus { background: #191919; border-left-color: ACCENT; }
QComboBox:hover { background: #191919; color: ACCENT; }
QComboBox QAbstractItemView { background: #1e1e1e; border: 1px solid #393939; selection-background-color: #191919; selection-color: ACCENT; }

QCheckBox::indicator { width: 14px; height: 14px; border: 1px solid #262626; border-radius: 4px; background: transparent; }
QCheckBox::indicator:hover { border-color: ACCENT; background: #090909; }
QCheckBox::indicator:checked { border-color: ACCENT; image: url(CHECK_ACCENT_SVG); }
QCheckBox:hover { color: ACCENT; }

QMenu { background: #262626; border: 1px solid #393939; border-radius: 5px; padding: 4px 0; }
QMenu::item { padding: 4px 10px; border-left: 1px solid #1e1e1e; }
QMenu::item:selected { background: #191919; color: ACCENT; border-left-color: ACCENT; }
QMenu::separator { height: 1px; background: #121212; margin: 4px 0; }

QListWidget#nav { background: #121212; border: none; }
QListWidget#nav::item { border: 1px solid #262626; border-radius: 5px; padding: 6px 10px; margin: 2px 0; color: #b9bec4; }
QListWidget#nav::item:hover { border-color: ACCENT; color: ACCENT; margin: 2px 2px; }
QListWidget#nav::item:selected { background: #191919; border-color: ACCENT; color: ACCENT; margin: 2px 6px; }

QHeaderView::section { background: #191919; color: #ffffff; border: none; border-bottom: 1px solid #262626; padding: 6px 8px; }
QTableView, QTreeView, QListView { gridline-color: #262626; selection-background-color: ACCENT_TINT; selection-color: ACCENT;
  alternate-background-color: #161616; border: none; }
QTableView::item:hover, QTreeView::item:hover, QListView::item:hover { background: qlineargradient(x1:0, y1:0, x2:1, y2:0, stop:0 #1e1e1e, stop:0.5 #1e1e1e, stop:1 transparent); color: #ffffff; }

QProgressBar { background: #262626; border: none; border-radius: 2px; max-height: 4px; text-align: center; }
QProgressBar::chunk { background: #21d083; border-radius: 2px; }

QScrollBar:vertical { background: transparent; width: 12px; margin: 0; }
QScrollBar:horizontal { background: transparent; height: 12px; margin: 0; }
QScrollBar::handle { background: #262626; border: 2px solid transparent; border-radius: 5px; min-height: 24px; min-width: 24px; }
QScrollBar::handle:hover, QScrollBar::handle:pressed { background: ACCENT; }
QScrollBar::add-line, QScrollBar::sub-line, QScrollBar::add-page, QScrollBar::sub-page { height: 0; width: 0; background: none; }
```

ACCENT, ACCENT_TINT (Akzent zu 22 % über `#121212`), STATUS und CHECK_ACCENT_SVG vor dem Laden im Python-Code ersetzen. STATUS ist `#06e39d` zum Starten, `#2699ff` zum Laden, `#f12446` zum Stoppen, und wird über `button.setProperty("role", "action")` plus ein eigenes Stylesheet pro Schaltfläche gesetzt. Für den Haken eine kleine SVG mit Strich in Akzentfarbe in ein Temp-Verzeichnis schreiben. QSS kann keine Übergänge, das ist hinzunehmen. Windows-Akzent: `winreg.QueryValueEx(winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\DWM"), "AccentColor")[0]` liefert 0xAABBGGRR.

## WPF / WinUI

Ressourcen in `App.xaml` als `SolidColorBrush` mit den Schlüsseln `MdBg` `#121212`, `MdBar` `#191919`, `MdSurface` `#1e1e1e`, `MdBorder` `#262626`, `MdHover` `#2e2e2f`, `MdMenuBorder` `#393939`, `MdText` `#dcdcdc`, `MdTextMuted` `#8b929a`, `MdAccent`, dazu `<CornerRadius x:Key="MdRadius">5</CornerRadius>`. `MdAccent` aus `SystemParameters.WindowGlassColor` oder unter WinUI aus `SystemAccentColor` nehmen.

In allen Control-Templates `CornerRadius="{StaticResource MdRadius}"`, keine `DropShadowEffect`. Schaltfläche: `Background=MdBg`, `BorderBrush=MdBorder`, `BorderThickness=1`, Trigger `IsMouseOver` setzt `Background=MdSurface`, `BorderBrush=MdAccent`, `Foreground=MdAccent`, mit `ColorAnimation` über 0,25 s. TextBox: `Background=MdBorder`, `BorderThickness="1,0,0,0"`, `BorderBrush=Transparent`, bei Fokus `Background=MdBar` und `BorderBrush=MdAccent`. Navigation als `ListBox` mit eigenem `ItemContainerStyle`: `BorderBrush=MdBorder`, ausgewählt `Background=MdBar`, `BorderBrush=MdAccent`, `Foreground=MdAccent`, `Margin="6,2"`. ContextMenu: `Background=MdBorder`, `BorderBrush=MdMenuBorder`, MenuItem bei Hover `Background=MdBar`, `Foreground=MdAccent` und linke Kante im Akzent.

## Tkinter / CustomTkinter

Tkinter: `ttk.Style().theme_use("clam")` als Basis, dann `configure` für `TFrame`, `TLabel`, `TButton`, `TEntry`, `Treeview` mit den Farben und `relief="flat"`. `TButton`: `background="#121212"`, `bordercolor="#262626"`, `borderwidth=1`. Hover über `style.map("TButton", background=[("active", "#1e1e1e")], foreground=[("active", ACCENT)], bordercolor=[("active", ACCENT)])`. `TEntry`: `fieldbackground="#262626"`, `foreground="#dfe3e6"`, `borderwidth=0`, bei Fokus `fieldbackground="#191919"`. Menüs: `tk.Menu(bg="#262626", fg="#dcdcdc", activebackground="#191919", activeforeground=ACCENT, relief="flat", bd=0)`.

CustomTkinter: `corner_radius=5` an jedem Widget. Schaltfläche `fg_color="#121212"`, `border_width=1`, `border_color="#262626"`, `hover_color="#1e1e1e"`, Text im Akzent bei Hover über `bind("<Enter>")`. Hauptaktion `fg_color="#2e2e2f"`, `text_color=STATUS`, `hover_color=STATUS`. Eingabe `fg_color="#262626"`, `border_width=0`, `text_color="#dfe3e6"`. Fenster `fg_color="#121212"`.

## Flutter

`ThemeData(brightness: Brightness.dark, scaffoldBackgroundColor: Color(0xFF121212), colorScheme: ColorScheme.dark(primary: accent, surface: Color(0xFF121212)), dividerColor: Color(0xFF262626), splashFactory: NoSplash.splashFactory)`. Formen überall `RoundedRectangleBorder(borderRadius: BorderRadius.circular(5))`, `elevation: 0`. Buttons über `OutlinedButton.styleFrom` mit `side: BorderSide(color: Color(0xFF262626))` und `WidgetStateProperty` für Hover: Rahmen und Text im Akzent, Fläche `#1e1e1e`. Eingaben: `InputDecorationTheme(filled: true, fillColor: Color(0xFF262626), border: InputBorder.none, focusedBorder: Border(left: BorderSide(color: accent)))` über eine eigene `InputBorder`-Klasse oder ein `Container` mit linker Kante. Animationen mit `Duration(milliseconds: 250)` und `Curves.easeOut`.

## SwiftUI

Farben als `Color(hex:)`-Erweiterung in einer Datei `Theme.swift`, dazu `let mdRadius: CGFloat = 5`. Eigener `ButtonStyle`: Hintergrund `#121212`, `.overlay(RoundedRectangle(cornerRadius: mdRadius).stroke(hover ? accent : Color(hex: 0x262626)))`, Text bei Hover im Akzent, Hintergrund bei Hover `#1e1e1e`, `.animation(.easeOut(duration: 0.25), value: hover)`. Keine `.shadow`. Akzent aus `Color.accentColor`, der die Systemfarbe liefert.

## Terminal-Oberflächen (TUI)

Ratatui, Textual, Bubble Tea: Hintergrund `#121212`, Rahmen `#262626` mit einfachen Linien, aktiver Rahmen und Titel im Akzent, Text `#dcdcdc`, Nebeninfos `#8b929a`, Eingaben mit Hintergrund `#262626`, ausgewählte Zeile mit Hintergrund `#191919` und Text im Akzent, laufende Einträge `#06e39d`. Abgerundete Rahmenzeichen ╭╮ nur, wenn der Eckenradius nicht 0 ist.
