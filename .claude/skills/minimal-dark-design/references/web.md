# Minimal Dark im Web

Für HTML/CSS, React, Vue, Svelte, Tauri, Electron und Artifacts. Die Variablen tragen das Präfix `--md-`, damit sie sich nicht mit anderen Bibliotheken beißen.

## Variablen

```css
:root {
  /* Akzent: in Electron/Tauri aus der Windows-Akzentfarbe setzen, sonst Orange */
  --md-accent: #ca5010;
  --md-accent-tint: color-mix(in srgb, var(--md-accent) 22%, #121212);

  --md-bg: #121212;
  --md-bar: #191919;
  --md-surface: #1e1e1e;
  --md-border: #262626;
  --md-hover: #2e2e2f;
  --md-input: #0c0c0c;

  --md-text: #dcdcdc;
  --md-text-strong: #f2f2f2;
  --md-text-soft: #b9bec4;
  --md-text-muted: #8b929a;

  --md-green: #21d083;
  --md-red: #f12446;
  --md-blue: #428fd8;
  --md-yellow: #e3b341;

  --md-radius: 0px;
  --md-ease: .25s ease-out;
  --md-font: "Motiva Sans", "Segoe UI", system-ui, -apple-system, Arial, sans-serif;
}
```

Systemakzent: In Electron liefert `systemPreferences.getAccentColor()` die Farbe als `RRGGBBAA`, in Tauri über ein Plugin oder die Registry. Im reinen Browser gibt es die CSS-Systemfarbe `AccentColor`, sie wird aber nicht überall unterstützt, deshalb nur mit Rückfall: `--md-accent: AccentColor;` erst nach einem `@supports (color: AccentColor)`-Test setzen.

## Grundstile

```css
* { box-sizing: border-box; }
html, body {
  margin: 0; height: 100%;
  background: var(--md-bg); color: var(--md-text);
  font: 14px/1.45 var(--md-font);
}

/* Gerüst */
.md-app { display: grid; grid-template: "top top" auto "nav main" 1fr / 200px 1fr; height: 100vh; }
.md-topbar { grid-area: top; display: flex; gap: 8px; align-items: center; padding: 7px 10px;
  background: var(--md-bar); border-bottom: 1px solid var(--md-border); }
.md-topbar .md-spacer { flex: 1; }
.md-sidebar { grid-area: nav; padding: 18px 8px 12px 0; border-right: 1px solid var(--md-border);
  display: flex; flex-direction: column; gap: 4px; }
.md-brand { color: var(--md-accent); font-size: 17px; font-weight: 600; padding: 0 14px; }
.md-context { color: var(--md-text-muted); font-size: 11px; padding: 0 14px 14px; }
.md-main { grid-area: main; padding: 14px 16px 10px 20px; overflow: auto; }

/* Navigation */
.md-nav-item { display: block; padding: 6px 12px; border: 1px solid var(--md-border); border-radius: 3px;
  color: var(--md-text-soft); text-decoration: none; cursor: pointer; transition: var(--md-ease); }
.md-nav-item:hover { background: var(--md-bar); color: var(--md-text-strong); }
.md-nav-item.active { background: var(--md-bar); border-color: var(--md-accent); color: var(--md-accent); }

/* Titel */
.md-page-title { color: var(--md-accent); font-size: 22px; font-weight: 400; margin: 0 0 12px; }
.md-section-title { color: var(--md-accent); font-size: 15px; font-weight: 400; margin: 18px 0 8px; }

/* Schaltflächen */
.md-btn { background: var(--md-surface); color: var(--md-text); border: 1px solid transparent;
  border-radius: var(--md-radius); padding: 5px 12px; font: inherit; cursor: pointer; transition: var(--md-ease); }
.md-btn:hover { background: var(--md-hover); border-color: var(--md-accent); color: var(--md-text-strong); }
.md-btn:active { background: color-mix(in srgb, var(--md-accent) 35%, var(--md-surface)); }
.md-btn:disabled { opacity: .45; cursor: default; border-color: transparent; }
.md-btn.primary { border-color: var(--md-accent); color: var(--md-text-strong); }
.md-btn-row { display: flex; gap: 8px; margin-bottom: 12px; }
.md-btn-row .md-btn { flex: 1; height: 32px; }

/* Eingaben */
.md-input, select, textarea { background: var(--md-input); color: var(--md-text); border: 1px solid transparent;
  border-radius: var(--md-radius); padding: 5px 8px; font: inherit; outline: none; transition: var(--md-ease); }
.md-input:hover, .md-input:focus { border-color: var(--md-accent); }
.md-input::placeholder { color: var(--md-text-muted); }
input[type="checkbox"] { accent-color: var(--md-accent); }

/* Formular zweispaltig */
.md-form { display: grid; grid-template-columns: minmax(220px, max-content) 1fr; gap: 8px 24px; align-items: center; justify-items: start; }
.md-form > .md-input, .md-form > select, .md-form > textarea { justify-self: stretch; max-width: 420px; }

/* Tabellen */
.md-table { width: 100%; border-collapse: collapse; }
.md-table th { background: var(--md-bar); color: var(--md-text-strong); font-weight: 400; text-align: left; padding: 6px 8px; }
.md-table td { padding: 6px 8px; border-top: 1px solid var(--md-border); }
.md-table tbody tr:nth-child(odd) { background: #161616; }
.md-table tbody tr:hover { background: var(--md-bar); }
.md-table tbody tr.selected { background: var(--md-accent-tint); }

/* Listeneintrag wie im Theme-Manager */
.md-item { display: flex; align-items: center; gap: 12px; padding: 10px 20px; }
.md-item-title { color: var(--md-text-strong); }
.md-item-sub { color: var(--md-text); font-size: 13px; }
.md-item-meta { color: var(--md-text-muted); font-size: 12px; }
.md-item-actions { margin-left: auto; display: flex; gap: 8px; }

/* Text */
a { color: var(--md-accent); text-decoration: none; }
a:hover { text-decoration: underline; }
.md-muted { color: var(--md-text-muted); }
.md-pos { color: var(--md-green); }
.md-neg { color: var(--md-red); }
.md-info { color: var(--md-blue); }
.md-warn { color: var(--md-yellow); }

/* Scrollbalken */
*::-webkit-scrollbar { width: 12px; height: 12px; }
*::-webkit-scrollbar-track, *::-webkit-scrollbar-corner { background: transparent; }
*::-webkit-scrollbar-thumb { background: var(--md-surface); border: 2px solid transparent; border-radius: 8px; background-clip: padding-box; }
*::-webkit-scrollbar-thumb:hover { background-color: var(--md-accent); }
* { scrollbar-color: var(--md-surface) transparent; scrollbar-width: thin; }
```

## Gerüst

```html
<div class="md-app">
  <header class="md-topbar">
    <button class="md-btn primary">Starten</button>
    <button class="md-btn">Aktualisieren</button>
    <span class="md-spacer"></span>
    <input class="md-input" placeholder="Link einfügen" style="width:340px">
    <button class="md-btn">Prüfen</button>
  </header>
  <nav class="md-sidebar">
    <div class="md-brand">App-Name</div>
    <div class="md-context">Kontext · Info</div>
    <a class="md-nav-item active">Übersicht</a>
    <a class="md-nav-item">Einstellungen</a>
    <a class="md-nav-item">Protokoll</a>
  </nav>
  <main class="md-main">
    <h1 class="md-page-title">Übersicht</h1>
    <div class="md-btn-row"><button class="md-btn">Aktion eins</button><button class="md-btn">Aktion zwei</button></div>
    <!-- Inhalt -->
  </main>
</div>
```

## Tailwind

```js
// tailwind.config.js, theme.extend
colors: {
  md: {
    accent: "var(--md-accent)", bg: "#121212", bar: "#191919", surface: "#1e1e1e",
    border: "#262626", hover: "#2e2e2f", input: "#0c0c0c",
    text: "#dcdcdc", strong: "#f2f2f2", soft: "#b9bec4", muted: "#8b929a",
    green: "#21d083", red: "#f12446", blue: "#428fd8", yellow: "#e3b341",
  },
},
borderRadius: { none: "0", DEFAULT: "0", nav: "3px" },
fontFamily: { sans: ['"Motiva Sans"', '"Segoe UI"', "system-ui", "sans-serif"] },
```

Die Variable `--md-accent` trotzdem in `:root` setzen, damit der Akzent zur Laufzeit wechseln kann.
