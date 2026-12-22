"""HTML-Übersicht aller bewerteten Anzeigen."""
from __future__ import annotations

import html
from datetime import datetime

CSS = """
:root{--bg:#f6f7f9;--card:#fff;--text:#1c1f24;--muted:#6b7280;--line:#e5e7eb;--good:#0f7b3f;--goodbg:#e8f6ee;--bad:#b42318;--warn:#9a6700}
@media (prefers-color-scheme:dark){:root{--bg:#121418;--card:#1b1e24;--text:#e6e8eb;--muted:#9aa1ac;--line:#2b3038;--good:#4ade80;--goodbg:#14301f;--bad:#f87171;--warn:#facc15}}
*{box-sizing:border-box}body{margin:0;font:14px/1.45 system-ui,-apple-system,Segoe UI,Roboto,sans-serif;background:var(--bg);color:var(--text)}
header{padding:20px 24px 8px}h1{font-size:20px;margin:0 0 4px}.sub{color:var(--muted)}
.bar{display:flex;gap:8px;flex-wrap:wrap;padding:8px 24px 16px}
.bar button{border:1px solid var(--line);background:var(--card);color:var(--text);padding:6px 12px;border-radius:999px;cursor:pointer}
.bar button.on{background:var(--text);color:var(--bg)}
main{padding:0 24px 40px;display:grid;gap:10px}
.ad{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:14px 16px;display:grid;grid-template-columns:1fr auto;gap:6px 16px}
.ad.deal{border-color:var(--good);box-shadow:inset 4px 0 0 var(--good)}
.t{font-weight:600;font-size:15px;color:inherit;text-decoration:none}.t:hover{text-decoration:underline}
.meta{color:var(--muted);font-size:12.5px}
.nums{text-align:right;white-space:nowrap}.nums .big{font-size:18px;font-weight:700;font-variant-numeric:tabular-nums}
.pos{color:var(--good)}.neg{color:var(--bad)}
.badge{display:inline-block;font-size:11.5px;font-weight:600;padding:1px 8px;border-radius:999px;background:var(--goodbg);color:var(--good);margin-left:6px}
details{grid-column:1/-1}summary{cursor:pointer;color:var(--muted);font-size:12.5px}
table{border-collapse:collapse;margin-top:6px;font-size:13px}td{padding:2px 14px 2px 0;vertical-align:top}
td.v{text-align:right;font-variant-numeric:tabular-nums}.as{color:var(--muted);font-style:italic}
.warn{grid-column:1/-1;color:var(--warn);font-size:12.5px}
.desc{white-space:pre-wrap;color:var(--muted);font-size:12.5px;max-height:220px;overflow:auto;margin-top:6px}
"""

JS = """
const ads=[...document.querySelectorAll('.ad')];
function show(mode,btn){document.querySelectorAll('.bar button').forEach(b=>b.classList.remove('on'));btn.classList.add('on');
ads.forEach(a=>{a.style.display=(mode==='all'||(mode==='deal'&&a.dataset.deal==='1')||(mode==='priced'&&a.dataset.ratio))?'':'none'});
const m=document.querySelector('main');
if(mode==='best'){ads.forEach(a=>a.style.display='');[...ads].sort((x,y)=>(+y.dataset.diff||-1e9)-(+x.dataset.diff||-1e9)).forEach(a=>m.appendChild(a));}
else{ads.forEach(a=>m.appendChild(a));}}
"""


def _eur(v) -> str:
    return "–" if v is None else f"{v:,.0f} €".replace(",", ".")


def render(ads: list[dict], title: str = "Kleinanzeigen PC-Check") -> str:
    deals = sum(1 for a in ads if a.get("is_deal"))
    cards = []
    for a in ads:
        v = a.get("valuation") or {}
        diff = v.get("diff")
        cls = "pos" if diff is not None and diff > 0 else "neg" if diff is not None and diff < 0 else ""
        price = _eur(a.get("price")) if a.get("price") is not None else html.escape(a.get("price_text") or "–")
        if a.get("negotiable") and a.get("price") is not None:
            price += " VB"
        rows = "".join(
            f'<tr class="{"as" if p["assumed"] else ""}"><td>{html.escape(p["label"])}</td>'
            f'<td class="v">{_eur(p["value"])}</td><td class="meta">{html.escape(p["source"])}</td></tr>'
            for p in v.get("parts", []))
        warn = "; ".join(v.get("warnings", []))
        ratio = f'{v["ratio"]:.2f}×' if v.get("ratio") else ""
        cards.append(f"""
<article class="ad{' deal' if a.get('is_deal') else ''}" data-deal="{int(bool(a.get('is_deal')))}" data-diff="{'' if diff is None else diff}" data-ratio="{v.get('ratio') or ''}">
  <div>
    <a class="t" href="{html.escape(a['url'])}" target="_blank" rel="noopener">{html.escape(a.get('title') or '')}</a>{'<span class="badge">Deal</span>' if a.get('is_deal') else ''}
    <div class="meta">{html.escape(a.get('location') or '')} · {html.escape(a.get('posted') or '')} · gefunden {html.escape((a.get('first_seen') or '')[:16].replace('T', ' '))}</div>
  </div>
  <div class="nums"><div>Preis <span class="big">{price}</span></div>
    <div>Teilewert <b>{_eur(v.get('total'))}</b> <span class="{cls}">{'' if diff is None else f'({diff:+,.0f} €)'.replace(',', '.')}</span> <span class="meta">{ratio}</span></div></div>
  {f'<div class="warn">{html.escape(warn)}</div>' if warn else ''}
  <details><summary>Komponenten ({len(v.get('parts', []))})</summary>
    <table>{rows or '<tr><td>Keine Komponenten erkannt</td></tr>'}</table>
    <div class="desc">{html.escape((a.get('description') or '')[:3000])}</div>
  </details>
</article>""")
    return f"""<!DOCTYPE html>
<html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="refresh" content="300"><title>{html.escape(title)}</title><style>{CSS}</style></head>
<body><header><h1>{html.escape(title)}</h1>
<div class="sub">{len(ads)} Anzeigen · {deals} Deals · Stand {datetime.now():%d.%m.%Y %H:%M} · Teilewerte sind Schätzungen</div></header>
<div class="bar"><button class="on" onclick="show('all',this)">Neueste</button><button onclick="show('best',this)">Größte Ersparnis</button>
<button onclick="show('deal',this)">Nur Deals</button><button onclick="show('priced',this)">Mit Preis</button></div>
<main>{''.join(cards) or '<p class="sub">Noch keine Anzeigen.</p>'}</main><script>{JS}</script></body></html>"""


def write(ads: list[dict], path: str):
    with open(path, "w", encoding="utf-8") as f:
        f.write(render(ads))
