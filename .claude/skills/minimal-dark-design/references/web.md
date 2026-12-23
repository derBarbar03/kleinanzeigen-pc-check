# Minimal Dark im Web

Für HTML/CSS, React, Vue, Svelte, Tauri, Electron und Artifacts. Die Variablen tragen das Präfix `--md-`, damit sie sich nicht mit anderen Bibliotheken beißen. Die Werte entsprechen den `--minimal_dark_*`-Variablen des Steam-Themes.

## Variablen

```css
:root {
  /* Akzent: in Electron/Tauri aus der Windows-Akzentfarbe setzen, sonst Orange */
  --md-accent: #ca5010;
  --md-accent-tint: color-mix(in srgb, var(--md-accent) 22%, #121212);

  --md-bg: #121212;        /* blacker_alt */
  --md-bar: #191919;       /* blacker */
  --md-surface: #1e1e1e;   /* black */
  --md-border: #262626;    /* be_grey */
  --md-hover: #2e2e2f;     /* greyblack */
  --md-card: #141414;
  --md-card-hover: #181818;
  --md-menu-border: #393939;
  --md-deep: #0c0c0c;

  --md-text: #dcdcdc;
  --md-text-input: #dfe3e6;
  --md-text-strong: #ffffff;
  --md-text-soft: #b9bec4;
  --md-text-muted: #8b929a;
  --md-present: #d6cab7;

  --md-running: #06e39d;
  --md-progress: #21d083;
  --md-blue: #2699ff;
  --md-red: #f12446;
  --md-yellow: #ffc82c;

  /* Theme-Standard "Rounded". "Square" = 0px, "More rounded" = 10px */
  --md-radius: 5px;
  --md-ease: .25s ease-out;
  --md-press: inset 0 0 8px #000000c2;
  --md-popup-shadow: 1px 8px 32px 1px #0009;
  --md-fade: linear-gradient(90deg, var(--md-surface) 0%, var(--md-surface) 50%, transparent 100%);
  --md-font: "Motiva Sans", "Segoe UI", system-ui, -apple-system, Arial, sans-serif;
}

/* OLED-Variante, nur auf Wunsch */
:root.md-oled { --md-bg: #000; --md-bar: #080808; --md-surface: #141414; --md-border: #181818; }
```

Systemakzent: In Electron liefert `systemPreferences.getAccentColor()` die Farbe als `RRGGBBAA`, in Tauri über ein Plugin oder die Registry. Im reinen Browser gibt es die CSS-Systemfarbe `AccentColor`, sie wird aber nicht überall unterstützt, deshalb nur mit Rückfall: `--md-accent: AccentColor;` erst nach einem `@supports (color: AccentColor)`-Test setzen.

## Grundstile

```css
* { box-sizing: border-box; outline: none; }
html, body {
  margin: 0; height: 100%;
  background: var(--md-bg); color: var(--md-text);
  font: 14px/1.45 var(--md-font);
}

/* Gerüst */
.md-app { display: grid; grid-template: "top top" auto "nav main" 1fr / 200px 1fr; height: 100vh; }
.md-topbar { grid-area: top; display: flex; gap: 6px; align-items: center; padding: 6px 10px;
  background: var(--md-bar); border-bottom: 1px solid var(--md-border); }
.md-topbar .md-spacer { flex: 1; }
.md-sidebar { grid-area: nav; padding: 18px 8px 12px; border-right: 1px solid var(--md-border);
  display: flex; flex-direction: column; gap: 4px; background: var(--md-bg); }
.md-brand { color: var(--md-accent); font-size: 17px; font-weight: 600; padding: 0 6px; }
.md-context { color: var(--md-text-muted); font-size: 11px; padding: 0 6px 14px; }
.md-main { grid-area: main; padding: 14px 16px 10px 20px; overflow: auto; }

/* Menüpunkte der Kopfleiste */
.md-menu-btn { background: transparent; color: var(--md-text-muted); border: 1px solid transparent;
  border-radius: var(--md-radius); padding: 4px 10px; font: inherit; font-size: 12px; cursor: pointer; transition: var(--md-ease); }
.md-menu-btn:hover { background: var(--md-bar); color: var(--md-accent); border-color: var(--md-accent); }
.md-menu-btn:active { color: #fff; box-shadow: var(--md-press); }

/* Navigation wie die Einstellungs-Tabs */
.md-nav-item { display: block; margin: 0; padding: 5px 10px; line-height: 16px;
  border: 1px solid var(--md-border); border-radius: var(--md-radius);
  color: var(--md-text-soft); text-decoration: none; cursor: pointer; transition: var(--md-ease); }
.md-nav-item:hover:not(.active) { background: var(--md-bg); color: var(--md-accent); border-color: var(--md-accent); margin: 0 2px; }
.md-nav-item:active:not(.active) { color: #fff; }
.md-nav-item.active { background: var(--md-bar); color: var(--md-accent); border-color: var(--md-accent); margin: 0 6px; }
/* waagerechte Tabs statt Seitenleiste */
.md-tabs { display: flex; gap: 3px; padding: 12px 16px; background: var(--md-bg); border-bottom: 1px solid var(--md-border); }

/* Tabs der Kopfleiste, aneinandergereiht */
.md-toptabs { display: flex; }
.md-toptab { height: 30px; padding: 0 12px; font-size: 13px; color: var(--md-text-soft); background: var(--md-bg);
  border: 1px solid var(--md-border); border-right: none; cursor: pointer; position: relative; transition: var(--md-ease); }
.md-toptab:last-child { border-right: 1px solid var(--md-border); }
.md-toptab:hover { color: var(--md-accent); }
.md-toptab:active { box-shadow: var(--md-press); }
.md-toptab.active { color: var(--md-text-strong); }
.md-toptab.active::after { content: ""; position: absolute; left: 10px; right: 10px; bottom: 4px; height: 1px; background: var(--md-accent); }

/* Titel */
.md-page-title { color: var(--md-accent); font-size: 22px; font-weight: 400; margin: 0 0 12px; }
.md-section-title { color: var(--md-accent); font-size: 15px; font-weight: 400; margin: 18px 0 8px; }

/* Schaltflächen */
.md-btn { background: var(--md-bg); color: var(--md-text); border: 1px solid var(--md-border);
  border-radius: var(--md-radius); padding: 5px 12px; font: inherit; cursor: pointer; transition: all .2s ease-out; }
.md-btn:hover { background: var(--md-surface); color: var(--md-accent); border-color: var(--md-accent); }
.md-btn:active { color: #fff; box-shadow: var(--md-press); }
.md-btn:disabled { opacity: .45; cursor: default; color: var(--md-text-muted); border-color: var(--md-border); background: var(--md-bg); box-shadow: none; }
.md-btn-row { display: flex; gap: 8px; margin-bottom: 12px; }
.md-btn-row .md-btn { flex: 1; height: 32px; }

/* Hauptaktion: Statusfarbe als Text, bei Hover als Fläche */
.md-action { --c: var(--md-accent); background: var(--md-hover); color: var(--c); border: none;
  border-radius: var(--md-radius); padding: 6px 16px; font: inherit; cursor: pointer; transition: var(--md-ease); }
.md-action:hover { background: var(--c); color: #fff; }
.md-action:active { box-shadow: var(--md-press); }
.md-action.run { --c: var(--md-running); }
.md-action.load { --c: var(--md-blue); }
.md-action.stop { --c: var(--md-red); }

/* Eingaben: grau gefüllt, ohne Rahmen, Akzentkante links bei Fokus */
.md-input, select.md-input, textarea.md-input { background: var(--md-border); color: var(--md-text-input);
  border: none; border-left: 1px solid transparent; border-radius: var(--md-radius);
  padding: 6px 10px; font: inherit; font-weight: 300; transition: var(--md-ease); }
.md-input:hover { background: var(--md-hover); }
.md-input:focus { background: var(--md-bar); border-left-color: var(--md-accent); border-top-left-radius: 3px; border-bottom-left-radius: 3px; }
.md-input::placeholder { color: var(--md-text-muted); }
select.md-input:hover { background: var(--md-bar); color: var(--md-accent); }
.md-search { padding-left: 30px; border-left-width: 2px;
  background: var(--md-border) url('data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" fill="none" stroke="%238b929a" stroke-width="2"><circle cx="6" cy="6" r="4.5"/><path d="m9.5 9.5 3.5 3.5"/></svg>') no-repeat 10px center; }
.md-search:hover, .md-search:focus { border-left-color: var(--md-accent); }

/* Checkbox: Haken im Akzent */
.md-check { appearance: none; display: inline-grid; place-content: center; width: 14px; height: 14px; margin: 0; vertical-align: -2px;
  border: 1px solid var(--md-border); border-radius: min(var(--md-radius), 4px); background: transparent; cursor: pointer; transition: var(--md-ease); }
.md-check::before { content: ""; width: 10px; height: 10px; background: var(--md-accent); transform: scale(0); transition: var(--md-ease);
  -webkit-mask: url('data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="black" stroke-width="1.6"><path d="M1.5 5.2 4 7.5 8.5 2.5"/></svg>') center/contain no-repeat;
          mask: url('data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="black" stroke-width="1.6"><path d="M1.5 5.2 4 7.5 8.5 2.5"/></svg>') center/contain no-repeat; }
.md-check:hover { border-color: var(--md-accent); background: #090909; }
.md-check:checked { border-color: var(--md-accent); }
.md-check:checked::before { transform: scale(1); }
label.md-label { display: inline-flex; gap: 8px; align-items: center; cursor: pointer; transition: var(--md-ease); }
label.md-label:hover { color: var(--md-accent); }

/* Formular zweispaltig */
.md-form { display: grid; grid-template-columns: minmax(220px, max-content) 1fr; gap: 8px 24px; align-items: center; justify-items: start; }
.md-form > .md-input { justify-self: stretch; max-width: 420px; }

/* Menü und Kontextmenü */
.md-menu { background: var(--md-border); border: 1px solid var(--md-menu-border); border-radius: var(--md-radius);
  padding: 4px 0; min-width: 180px; box-shadow: var(--md-popup-shadow);
  animation: md-reveal 420ms cubic-bezier(.2,.8,.2,1) both; }
.md-menu-item { display: flex; gap: 8px; align-items: center; padding: 4px 10px; color: var(--md-text);
  border-left: 1px solid var(--md-surface); cursor: pointer; transition: var(--md-ease); }
.md-menu-item:hover { background: var(--md-bar); color: var(--md-accent); border-left-color: var(--md-accent); }
.md-menu-item svg { width: 14px; height: 14px; fill: currentColor; opacity: .8; }
.md-menu-sep { height: 1px; background: var(--md-bg); margin: 4px 0; }
@keyframes md-reveal { from { opacity: 0; clip-path: inset(0 100% 0 0); } to { opacity: 1; clip-path: inset(0); } }

/* Listenzeile wie die Spieleliste */
.md-list { display: flex; flex-direction: column; }
.md-row { display: flex; align-items: center; gap: 8px; padding: 4px 10px; font-size: 12px; color: var(--md-text);
  border-left: 1px solid transparent; cursor: pointer; transition: var(--md-ease); }
.md-row:hover { color: #fff; background: var(--md-fade); }
.md-row.present { color: var(--md-present); }
.md-row.present:hover { color: var(--md-accent); }
.md-row.absent { color: #a3aab9b0; font-weight: lighter; }
.md-row.selected { background: var(--md-fade); color: var(--md-accent); font-weight: 700; }
.md-row.running { color: var(--md-running); border-left-color: var(--md-running);
  background: linear-gradient(90deg, rgb(6 227 157 / 12%) 0%, var(--md-surface) 50%, transparent 100%); }
.md-row.pending { border-left: 2px solid var(--md-running); }
.md-row.pending:hover { border-left-width: 5px; }
.md-group { padding: 4px 10px; font-size: 12px; color: var(--md-text-soft);
  border-top: 1px solid var(--md-border); border-bottom: 1px solid var(--md-border);
  background: linear-gradient(90deg, var(--md-border) 40%, transparent 100%); }

/* Listeneintrag wie im Theme-Manager */
.md-item { display: flex; align-items: center; gap: 12px; padding: 10px 20px; border-bottom: 1px solid var(--md-border); }
.md-item-title { color: var(--md-text-strong); }
.md-item-sub { color: var(--md-text); font-size: 13px; }
.md-item-meta { color: var(--md-text-muted); font-size: 12px; }
.md-item-actions { margin-left: auto; display: flex; gap: 8px; }

/* Karte oder Kachel */
.md-card { background: var(--md-card); border: 1px solid var(--md-border); border-radius: var(--md-radius); padding: 12px; transition: var(--md-ease); }
.md-card:hover { background: var(--md-card-hover); border-color: var(--md-accent); }
.md-card:hover .md-card-title { color: var(--md-accent); }
.md-glass { background: rgba(45,45,45,.25); backdrop-filter: blur(8px); border: 1px solid transparent; border-radius: var(--md-radius); }
.md-glass:hover { border-color: var(--md-border); }

/* Dialog und Meldung */
.md-dialog { background: var(--md-bg); border: 1px solid var(--md-border); border-radius: var(--md-radius); padding: 20px; box-shadow: var(--md-popup-shadow); }
.md-dialog h2 { color: var(--md-accent); font-size: 20px; font-weight: 400; margin: 0 0 14px; }
.md-toast { background: var(--md-bg); border-top: 1px solid var(--md-accent); border-radius: var(--md-radius) 0 0 0; padding: 10px 14px; }

/* Tabelle, abgeleitet */
.md-table { width: 100%; border-collapse: collapse; font-size: 13px; }
.md-table th { background: var(--md-bar); color: var(--md-text-strong); font-weight: 400; text-align: left; padding: 6px 8px; }
.md-table td { padding: 6px 8px; border-top: 1px solid var(--md-border); }
.md-table tbody tr { transition: var(--md-ease); }
.md-table tbody tr:hover { background: var(--md-fade); color: #fff; }
.md-table tbody tr.selected { background: var(--md-accent-tint); }

/* Fortschritt */
.md-progress { height: 4px; background: var(--md-border); border-radius: 2px; overflow: hidden; }
.md-progress > div { height: 100%; background: var(--md-progress); border-radius: 2px; }

/* Text */
a:not([class]) { color: var(--md-accent); text-decoration: none; }
a:not([class]):hover { text-decoration: underline; }
.md-muted { color: var(--md-text-muted); }
.md-pos { color: var(--md-progress); }
.md-neg { color: var(--md-red); }
.md-info { color: var(--md-blue); }
.md-warn { color: var(--md-yellow); }
::selection { background: color-mix(in srgb, var(--md-accent) 40%, transparent); }

/* Scrollbalken */
*::-webkit-scrollbar { width: 12px; height: 12px; }
*::-webkit-scrollbar-track, *::-webkit-scrollbar-corner { background: transparent; }
*::-webkit-scrollbar-thumb { background-color: var(--md-border); background-clip: padding-box;
  border: 2px solid transparent; border-radius: var(--md-radius); transition: background-color 180ms ease, border-width 150ms ease; }
*::-webkit-scrollbar-thumb:hover { background-color: var(--md-accent); }
*::-webkit-scrollbar-thumb:active { background-color: var(--md-accent); border-width: 1px; }
@supports not selector(::-webkit-scrollbar) { * { scrollbar-color: var(--md-border) transparent; scrollbar-width: thin; } }
```

## Gerüst

```html
<div class="md-app">
  <header class="md-topbar">
    <button class="md-action run">Starten</button>
    <button class="md-menu-btn">Aktualisieren</button>
    <span class="md-spacer"></span>
    <input class="md-input md-search" placeholder="Suchen" style="width:300px">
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
    border: "#262626", hover: "#2e2e2f", card: "#141414", menuborder: "#393939",
    text: "#dcdcdc", input: "#dfe3e6", soft: "#b9bec4", muted: "#8b929a", present: "#d6cab7",
    running: "#06e39d", progress: "#21d083", blue: "#2699ff", red: "#f12446", yellow: "#ffc82c",
  },
},
borderRadius: { DEFAULT: "var(--md-radius)", md: "var(--md-radius)", bar: "2px" },
boxShadow: { press: "inset 0 0 8px #000000c2", popup: "1px 8px 32px 1px #0009" },
transitionDuration: { DEFAULT: "250ms" },
transitionTimingFunction: { DEFAULT: "ease-out" },
fontFamily: { sans: ['"Motiva Sans"', '"Segoe UI"', "system-ui", "sans-serif"] },
```

Die Variablen `--md-accent` und `--md-radius` trotzdem in `:root` setzen, damit Akzent und Ecken zur Laufzeit wechseln können. Muster für eine Schaltfläche: `bg-md-bg border border-md-border rounded text-md-text hover:bg-md-surface hover:border-md-accent hover:text-md-accent active:text-white active:shadow-press transition`.
