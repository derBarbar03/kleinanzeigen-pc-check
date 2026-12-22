"""Regelbasierte Erkennung von PC-Komponenten in Anzeigentexten."""
from __future__ import annotations

import re
from dataclasses import asdict, dataclass, field

CORE = ("cpu", "gpu", "ram", "storage", "mainboard", "psu")


@dataclass
class Component:
    category: str           # cpu, gpu, ram, storage, mainboard, psu, case
    key: str                # normalisierter Schlüssel, z.B. "nvidia:rtx-3070"
    label: str              # Anzeigename
    attrs: dict = field(default_factory=dict)
    pos: int = -1
    assumed: bool = False   # nicht genannt, aber für Komplett-PC angenommen


@dataclass
class Extraction:
    components: list[Component] = field(default_factory=list)
    flags: dict = field(default_factory=dict)

    def get(self, category: str) -> list[Component]:
        return [c for c in self.components if c.category == category]

    def first(self, category: str) -> Component | None:
        items = self.get(category)
        return items[0] if items else None

    def to_dict(self) -> dict:
        return {"components": [asdict(c) for c in self.components], "flags": self.flags}

    @classmethod
    def from_dict(cls, d: dict) -> "Extraction":
        return cls([Component(**c) for c in d.get("components", [])], d.get("flags", {}))


# --------------------------------------------------------------------------- Hilfen

def normalize(text: str) -> str:
    t = (text or "").lower()
    for s in ("™", "®", "(r)", "(tm)"):
        t = t.replace(s, "")
    t = re.sub(r"[–—−]", "-", t).replace("\xa0", " ")
    t = re.sub(r"[ \t]+", " ", t)
    return t


def _line(text: str, pos: int) -> str:
    start = text.rfind("\n", 0, pos) + 1
    end = text.find("\n", pos)
    return text[start:end if end != -1 else len(text)]


LABEL_RE = {
    "cpu": re.compile(r"\b(cpu|prozessor|processor)\b"),
    "gpu": re.compile(r"\b(gpu|grafikkarte|grafik|graka|videokarte|geforce|nvidia|radeon)\b"),
    "mainboard": re.compile(r"\b(mainboard|motherboard|board|mobo|chipsatz)\b"),
}
UPGRADE_RE = re.compile(r"(aufrüst|aufruest|upgrade|bis zu|unterstützt|unterstuetzt|kompatibel|passt|reicht für|reicht fuer|geeignet für|statt|ersetzt|vorher|früher|frueher|suche)[^\n]{0,30}$")
NEG_RE = re.compile(r"(nicht|kein|keine|keinen|ohne|nichts|null)\s*(\w+\s*){0,2}$")


def _context_ok(text: str, pos: int) -> bool:
    """Verwirft Nennungen wie 'aufrüstbar auf RTX 4090'."""
    before = text[max(0, pos - 40):pos]
    return not UPGRADE_RE.search(before)


def _pick(cands: list[Component], text: str, category: str) -> Component | None:
    if not cands:
        return None
    label = LABEL_RE.get(category)

    def score(c: Component):
        bonus = 1 if label and label.search(_line(text, c.pos)) else 0
        return (-bonus, c.pos)

    return sorted(cands, key=score)[0]


def _overlaps(spans: list[tuple[int, int]], s: int, e: int) -> bool:
    return any(s < e2 and e > s2 for s2, e2 in spans)


# --------------------------------------------------------------------------- CPU

INTEL_CORE_RE = re.compile(r"\bi([3579])\s*-?\s*(\d{4,5})([a-z]{0,2})\b")
INTEL_GEN_RE = re.compile(r"\bi([3579])\b[^\n\d]{0,20}?(\d{1,2})\s*\.?\s*(?:gen\b|generation)")
INTEL_ULTRA_RE = re.compile(r"\bultra\s*([579])\s*-?\s*(\d{3})([a-z]{0,2})\b")
XEON_RE = re.compile(r"\bxeon\s*(?:cpu\s*)?(e[357])\s*-?\s*(\d{4})\s*(?:v\s*(\d))?")
PENTIUM_RE = re.compile(r"\b(pentium|celeron)\b")
RYZEN_RE = re.compile(r"\bryzen\s*([3579])\s*(?:pro\s*)?(\d{4})\s*(x3d|xt|x|ge|g|f)?\b")
RYZEN_SHORT_RE = re.compile(r"\br([3579])\s*-?\s*(\d{4})\s*(x3d|xt|x|ge|g|f)?\b")
RYZEN_BARE_RE = re.compile(r"\b(\d{4})(x3d|x|g)\b")
FX_RE = re.compile(r"\bfx\s*-?\s*(\d{4})\b")
ATHLON_RE = re.compile(r"\bathlon\b")

RYZEN_MODELS = {
    "1200", "1300", "1400", "1500", "1600", "1700", "1800", "1900", "1920", "1950",
    "2200", "2300", "2400", "2500", "2600", "2700", "2920", "2950", "2990",
    "3100", "3200", "3300", "3400", "3500", "3600", "3700", "3800", "3900", "3950",
    "4100", "4300", "4500", "4600", "4650", "4700", "5300", "5500", "5600", "5700",
    "5800", "5900", "5950", "7500", "7600", "7700", "7800", "7900", "7950", "8300",
    "8400", "8500", "8600", "8700", "9600", "9700", "9800", "9900", "9950",
}


def intel_gen(num: str) -> int | None:
    if len(num) == 5:
        g = int(num[:2])
        return g if 10 <= g <= 14 else None
    if len(num) == 4:
        g = int(num[0])
        return g if 2 <= g <= 9 else None
    return None


def _ryzen(tier: str, num: str, suf: str | None, pos: int, strict: bool = False) -> Component | None:
    if num not in RYZEN_MODELS and (strict or num[0] not in "123457891" or num[2:] not in ("00", "50", "20", "90")):
        return None
    suf = (suf or "").replace("ge", "g").replace("f", "")
    return Component("cpu", f"amd:ryzen-{tier}-{num}{suf}", f"AMD Ryzen {tier} {num}{suf.upper()}",
                     {"brand": "amd", "family": "ryzen", "tier": int(tier),
                      "series": int(num[0]) * 1000, "suffix": suf}, pos)


def find_cpus(t: str) -> list[Component]:
    out: list[Component] = []
    for m in INTEL_CORE_RE.finditer(t):
        tier, num, suf = m.groups()
        gen = intel_gen(num)
        if gen is None or not _context_ok(t, m.start()):
            continue
        k = "k" if "k" in suf else ""
        out.append(Component("cpu", f"intel:i{tier}-{num}{k}", f"Intel Core i{tier}-{num}{suf.upper()}",
                             {"brand": "intel", "family": "core", "tier": int(tier), "gen": gen, "k": bool(k)},
                             m.start()))
    if not out:
        for m in INTEL_GEN_RE.finditer(t):
            tier, gen = m.group(1), int(m.group(2))
            if 2 <= gen <= 14 and _context_ok(t, m.start()):
                out.append(Component("cpu", f"intel:i{tier}-gen{gen}", f"Intel Core i{tier} ({gen}. Gen)",
                                     {"brand": "intel", "family": "core", "tier": int(tier), "gen": gen, "k": False},
                                     m.start()))
    for m in INTEL_ULTRA_RE.finditer(t):
        tier, num, suf = m.groups()
        if not num.startswith("2") or not _context_ok(t, m.start()):
            continue
        k = "k" if "k" in suf else ""
        out.append(Component("cpu", f"intel:ultra-{tier}-{num}{k}", f"Intel Core Ultra {tier} {num}{suf.upper()}",
                             {"brand": "intel", "family": "ultra", "tier": int(tier), "k": bool(k)}, m.start()))
    for m in XEON_RE.finditer(t):
        e, num, v = m.groups()
        key = f"intel:xeon-{e}-{num}" + (f"-v{v}" if v else "")
        out.append(Component("cpu", key, f"Intel Xeon {e.upper()}-{num}" + (f" v{v}" if v else ""),
                             {"brand": "intel", "family": "xeon", "v": int(v) if v else None}, m.start()))
    for regex in (RYZEN_RE, RYZEN_SHORT_RE):
        for m in regex.finditer(t):
            if _context_ok(t, m.start()):
                c = _ryzen(*m.groups(), m.start())
                if c:
                    out.append(c)
    if not any(c.attrs.get("family") == "ryzen" for c in out):
        for m in RYZEN_BARE_RE.finditer(t):
            before = t[max(0, m.start() - 8):m.start()]
            if re.search(r"(rx|radeon|rtx|gtx|ddr\d?)\s*-?\s*$", before) or not _context_ok(t, m.start()):
                continue
            n = int(m.group(1)[1:3])
            tier = "9" if n >= 90 else "7" if n >= 70 else "5" if n >= 40 else "3"
            c = _ryzen(tier, *m.groups(), m.start(), strict=True)
            if c:
                out.append(c)
    for m in FX_RE.finditer(t):
        out.append(Component("cpu", f"amd:fx-{m.group(1)}", f"AMD FX-{m.group(1)}",
                             {"brand": "amd", "family": "fx"}, m.start()))
    if not out:
        for regex, key, label, fam, brand in (
            (PENTIUM_RE, None, None, None, "intel"), (ATHLON_RE, "amd:athlon", "AMD Athlon", "athlon", "amd")):
            m = regex.search(t)
            if m:
                k = key or f"intel:{m.group(1)}"
                out.append(Component("cpu", k, label or f"Intel {m.group(1).title()}",
                                     {"brand": brand, "family": fam or m.group(1)}, m.start()))
    return out


# --------------------------------------------------------------------------- GPU

NV_RE = re.compile(r"\b(?:geforce\s*)?(rtx|gtx|gt)\s*-?\s*(\d{3,4})\s*(ti\s*super|super|ti)?\b")
NV_BARE_RE = re.compile(r"\b(10[5-8]0|16[56]0|20[5-8]0|30[5-9]0|40[6-9]0|50[5-9]0)\s*(ti\s*super|super|ti)?\b")
AMD_GPU_RE = re.compile(r"\b(?:radeon\s*)?rx\s*-?\s*(\d{3,4})\s*(xtx|xt|gre)?\b")
AMD_BARE_RE = re.compile(r"\b(5[5-7]00|6[4-9][05]0|7[6-9]00|90[67]0)\s*(xtx|xt|gre)\b")
VEGA_RE = re.compile(r"\b(?:rx\s*)?vega\s*(56|64)\b")
ARC_RE = re.compile(r"\barc\s*([ab])\s*(\d{3})\b")
R9_RE = re.compile(r"\b(?:radeon\s*)?r9\s*(270x?|280x?|290x?|380x?|390x?|fury)\b")
VRAM_RE = re.compile(r"^[^\S\n]*\(?(?:mit[^\S\n]*)?(\d{1,2})[^\S\n]*gb(?![^\S\n]*-?[^\S\n]*(?:ram|ddr|arbeits|speicher))")


def _vram(t: str, end: int) -> int | None:
    m = VRAM_RE.search(t[end:end + 30])
    if m and 2 <= int(m.group(1)) <= 32:
        return int(m.group(1))
    return None


def find_gpus(t: str) -> list[Component]:
    out: list[Component] = []
    spans: list[tuple[int, int]] = []

    def add(m, key, label, brand):
        if _overlaps(spans, m.start(), m.end()) or not _context_ok(t, m.start()):
            return
        spans.append((m.start(), m.end()))
        attrs = {"brand": brand}
        v = _vram(t, m.end())
        if v:
            attrs["vram"] = v
        out.append(Component("gpu", key, label, attrs, m.start()))

    def nv_suffix(s):
        s = re.sub(r"\s+", " ", (s or "").strip())
        return s

    for m in NV_RE.finditer(t):
        fam, num, suf = m.group(1), m.group(2), nv_suffix(m.group(3))
        n = int(num)
        if (fam == "rtx" and not 2050 <= n <= 5090) or (fam == "gtx" and not 600 <= n <= 1660) \
                or (fam == "gt" and not 210 <= n <= 1030):
            continue
        key = f"nvidia:{fam}-{num}" + (f"-{suf.replace(' ', '-')}" if suf else "")
        add(m, key, f"NVIDIA GeForce {fam.upper()} {num}" + (f" {suf.title()}" if suf else ""), "nvidia")
    for m in AMD_GPU_RE.finditer(t):
        num, suf = m.group(1), (m.group(2) or "")
        n = int(num)
        if not (460 <= n <= 590 or 5300 <= n <= 9070):
            continue
        add(m, f"amd:rx-{num}" + (f"-{suf}" if suf else ""), f"AMD Radeon RX {num}" + (f" {suf.upper()}" if suf else ""), "amd")
    for m in VEGA_RE.finditer(t):
        add(m, f"amd:vega-{m.group(1)}", f"AMD Radeon RX Vega {m.group(1)}", "amd")
    for m in R9_RE.finditer(t):
        add(m, f"amd:r9-{m.group(1)}", f"AMD Radeon R9 {m.group(1).upper()}", "amd")
    for m in ARC_RE.finditer(t):
        add(m, f"intel:arc-{m.group(1)}{m.group(2)}", f"Intel Arc {m.group(1).upper()}{m.group(2)}", "intel")
    # Nennungen ohne Präfix (z.B. "Palit 3070 GamingPro") nur mit Suffix oder GPU-Label in der Zeile
    for m in NV_BARE_RE.finditer(t):
        num, suf = m.group(1), nv_suffix(m.group(2))
        if not suf and not LABEL_RE["gpu"].search(_line(t, m.start())):
            continue
        n = int(num)
        fam = "gtx" if n < 2000 else "rtx"
        key = f"nvidia:{fam}-{num}" + (f"-{suf.replace(' ', '-')}" if suf else "")
        add(m, key, f"NVIDIA GeForce {fam.upper()} {num}" + (f" {suf.title()}" if suf else ""), "nvidia")
    for m in AMD_BARE_RE.finditer(t):
        add(m, f"amd:rx-{m.group(1)}-{m.group(2)}", f"AMD Radeon RX {m.group(1)} {m.group(2).upper()}", "amd")
    return out


# --------------------------------------------------------------------------- RAM

RAM_KW = r"(?:ram|arbeitsspeicher|memory|dimm|so-dimm)"
H = r"[^\S\n]*"   # Leerraum ohne Zeilenumbruch
RAM_PATTERNS = [
    re.compile(r"(\d)" + H + r"[x×]" + H + r"(\d{1,2})" + H + r"gb"),                                  # 2x8gb
    re.compile(r"(\d{1,3})" + H + r"gb" + H + r"(?:ddr" + H + r"([345])\S*" + H + r")?-?" + H + RAM_KW + r"\b"),  # 16gb (ddr4) ram
    re.compile(r"(\d{1,3})" + H + r"gb" + H + r"(?:[a-zäöüß.\-]+[^\S\n]+){0,6}?(?<!g)ddr" + H + r"([345])"),         # 16gb ddr4
    re.compile(r"\bddr" + H + r"([345])\S*" + H + r"(?:-?" + H + RAM_KW + r")?" + H + r"[:\-]?" + H + r"(\d{1,3})" + H + r"gb"),  # ddr4 16gb
    re.compile(r"\b" + RAM_KW + r"\b" + H + r"[:\-]?" + H + r"(?:[a-z0-9.\-]+[^\S\n]+){0,4}?(\d{1,3})" + H + r"gb"),  # ram: corsair 16gb
]
RAM_SIZES = {2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 96, 128, 192, 256}
MAX_CTX_RE = re.compile(r"(auf|bis|max\.?|maximal|erweiterbar|unterstützt|unterstuetzt|slots?)\s*(zu\s*)?$")


def find_ram(t: str) -> list[Component]:
    cands = []
    for i, rx in enumerate(RAM_PATTERNS):
        for m in rx.finditer(t):
            g = m.groups()
            if i == 0:
                line = _line(t, m.start())
                if not re.search(r"ram|ddr|arbeitsspeicher|speicher|dimm", line):
                    continue
                amount, ddr = int(g[0]) * int(g[1]), None
                dm = re.search(r"ddr\s*([345])", line)
                ddr = dm.group(1) if dm else None
            elif i == 3:
                ddr, amount = g[0], int(g[1])
            else:
                amount, ddr = int(g[0]), (g[1] if len(g) > 1 else None)
            if amount not in RAM_SIZES:
                continue
            if MAX_CTX_RE.search(t[max(0, m.start() - 20):m.start()]):
                continue
            cands.append((m.start(), amount, ddr))
    if not cands:
        return []
    pos, amount, ddr = min(cands, key=lambda c: c[0])
    if ddr is None:
        same = [c for c in cands if c[1] == amount and c[2]]
        ddr = same[0][2] if same else None
    if ddr is None:
        dm = re.search(r"(?<!g)\bddr\s*([345])", t)
        ddr = dm.group(1) if dm else None
    attrs = {"gb": amount, "type": f"ddr{ddr}" if ddr else None}
    label = f"{amount} GB RAM" + (f" DDR{ddr}" if ddr else "")
    return [Component("ram", f"ram:{attrs['type'] or 'unknown'}:{amount}", label, attrs, pos)]


# --------------------------------------------------------------------------- Speicher

CAP_RE = re.compile(r"(\d+(?:[.,]\d+)?)\s*(tb|gb)\b")
KW = [
    ("nvme", re.compile(r"nvme|m\.?\s?2\b|pcie|990 ?pro|980 ?pro|970 ?evo|sn\d{3,4}|\bp[35] ?plus|\bkc3000|\bnv[123]\b")),
    ("ssd", re.compile(r"\bssd|860 ?evo|870 ?evo|mx500|\bbx500")),
    ("hdd", re.compile(r"\bhdd|festplatte|\d{4} ?(rpm|u/min)|barracuda|wd blue|seagate|toshiba")),
    ("ram", re.compile(r"\bram\b|arbeitsspeicher|(?<!g)ddr\s*[345]|\bdimm")),
    ("gpu", re.compile(r"\b(rtx|gtx|rx|gt)\s*-?\s*\d|vram|gddr|grafik|\barc\s*[ab]\d")),
]


OPTION_LINE_RE = re.compile(r"aufpreis|optional|upgrade|statt |auf wunsch|aufrüst|aufruest|erweiterbar|nachrüst|max\.|maximal|unterstützt")


def find_storage(t: str) -> list[Component]:
    out = []
    for m in CAP_RE.finditer(t):
        if OPTION_LINE_RE.search(_line(t, m.start())):
            continue
        val = float(m.group(1).replace(",", "."))
        gb = val * 1000 if m.group(2) == "tb" else val
        if not 60 <= gb <= 30000:
            continue
        line_start = t.rfind("\n", 0, m.start()) + 1
        line_end = t.find("\n", m.end())
        line_end = len(t) if line_end == -1 else line_end
        best = None
        for kind, rx in KW:
            for km in rx.finditer(t, line_start, line_end):
                if km.start() >= m.start() and km.start() < m.end():
                    continue
                d = km.start() - m.end() if km.start() >= m.end() else m.start() - km.end()
                d = d if km.start() >= m.end() else d + 3   # Keyword nach der Zahl leicht bevorzugen
                if best is None or d < best[0]:
                    best = (d, kind)
        if not best or best[1] in ("ram", "gpu") or best[0] > 40:
            continue
        kind = best[1]
        if kind != "hdd" and gb < 100 and m.group(2) == "gb":
            continue
        cap = f"{val:g} TB" if m.group(2) == "tb" else f"{int(val)} GB"
        label = {"nvme": "NVMe-SSD", "ssd": "SSD", "hdd": "HDD"}[kind]
        out.append(Component("storage", f"storage:{kind}:{int(gb)}", f"{cap} {label}",
                             {"gb": int(gb), "type": kind}, m.start()))
    unique = {}
    for c in out:   # gleiche Platte mehrfach erwähnt -> einmal zählen (lieber unter- als überschätzen)
        unique.setdefault(c.key, c)
    return list(unique.values())[:6]


GPU_AFTER_RE = re.compile(r"^[^\n]{0,30}?(rtx|gtx|geforce|radeon|\brx\s*\d|\barc\b|grafikkarte|vram|gddr)")
GPU_BEFORE_RE = re.compile(r"(rtx|gtx|rx|gt|arc|ti|super|xtx?|gre|vram|grafikkarte)[\w ]{0,8}$")
BARE_GB_RE = re.compile(r"\b(\d{1,4})\s*gb\b")
BARE_TB_RE = re.compile(r"\b(\d{1,2}(?:[.,]\d)?)\s*tb\b")


def find_bare(t: str, need_ram: bool, need_storage: bool) -> list[Component]:
    """Nur wenn mit Schlüsselwörtern nichts gefunden wurde: '16GB' -> RAM, '512GB'/'1TB' -> SSD."""
    out = []
    for m in BARE_GB_RE.finditer(t):
        if GPU_BEFORE_RE.search(t[max(0, m.start() - 20):m.start()]) or GPU_AFTER_RE.search(t[m.end():m.end() + 40]):
            continue
        gb = int(m.group(1))
        if need_ram and gb in RAM_SIZES and 8 <= gb <= 128 and not any(c.category == "ram" for c in out):
            out.append(Component("ram", f"ram:unknown:{gb}", f"{gb} GB RAM", {"gb": gb, "type": None, "guessed": True}, m.start()))
        elif need_storage and gb >= 240:
            out.append(Component("storage", f"storage:ssd:{gb}", f"{gb} GB Speicher (als SSD gewertet)",
                                 {"gb": gb, "type": "ssd", "guessed": True}, m.start()))
    if need_storage:
        for m in BARE_TB_RE.finditer(t):
            val = float(m.group(1).replace(",", "."))
            if 0.25 <= val <= 20:
                gb = int(val * 1000)
                out.append(Component("storage", f"storage:ssd:{gb}", f"{val:g} TB Speicher (als SSD gewertet)",
                                     {"gb": gb, "type": "ssd", "guessed": True}, m.start()))
    return out


# --------------------------------------------------------------------------- Mainboard / Netzteil

CHIPSETS = {
    "a320", "a520", "a620", "b350", "b450", "b550", "b650", "b650e", "b850", "x370", "x470", "x570",
    "x670", "x670e", "x870", "x870e", "h61", "h67", "p67", "z68", "h77", "b75", "z77", "h81", "b85",
    "h87", "h97", "z87", "z97", "h110", "b150", "h170", "z170", "b250", "h270", "z270", "h310", "b360",
    "b365", "h370", "z370", "z390", "h410", "b460", "h470", "z490", "h510", "b560", "h570", "z590",
    "h610", "b660", "h670", "z690", "b760", "h770", "z790", "b860", "z890", "x99", "x299", "trx40",
}
CHIPSET_RE = re.compile(r"\b([abhpxz]\d{2,3})(e)?[a-z]{0,3}\b")
PSU_KW = re.compile(r"netzteil|\bpsu\b|80\s*\+|80\s*plus|bronze|gold|platin|titan|seasonic|be ?quiet|straight power|pure power|system power|dark power|corsair (rm|cx|hx|tx)|\bnt\b")
WATT_RE = re.compile(r"\b(\d{3,4})\s*(?:w|watt)\b")
RM_RE = re.compile(r"\b(?:rm|cx|hx|tx|mwe|focus\s*gx-?)\s*(\d{3,4})[xme]?\b")


def find_mainboards(t: str) -> list[Component]:
    out = []
    for m in CHIPSET_RE.finditer(t):
        cs = m.group(1) + (m.group(2) or "")
        if cs not in CHIPSETS:
            cs = m.group(1)
            if cs not in CHIPSETS:
                continue
        out.append(Component("mainboard", f"chipset:{cs}", f"Mainboard {cs.upper()}", {"chipset": cs}, m.start()))
    return out


def find_psus(t: str) -> list[Component]:
    out = []
    for rx in (WATT_RE, RM_RE):
        for m in rx.finditer(t):
            w = int(m.group(1))
            if not 250 <= w <= 1800:
                continue
            ctx = t[max(0, m.start() - 50):m.end() + 50]
            line = _line(t, m.start())
            if rx is WATT_RE and not (PSU_KW.search(line) or PSU_KW.search(ctx)):
                continue
            if re.search(r"tdp|verbrauch|leistungsaufnahme|monitor|lautsprecher", line):
                continue
            eff = bool(re.search(r"gold|platin|titan", line))
            out.append(Component("psu", f"psu:{w}", f"Netzteil {w} W" + (" (80+ Gold o. besser)" if eff else ""),
                                 {"watt": w, "efficient": eff}, m.start()))
    return out


# --------------------------------------------------------------------------- Flags

DEFECT_RE = re.compile(r"defekt|bastler|ohne funktion|startet nicht|kein bild|bluescreen|für teile|fuer teile|ersatzteilspender|nicht funktionsf")
WITHOUT = {
    "gpu": re.compile(r"ohne\s+(eigene\s+|dedizierte\s+)?(grafikkarte|gpu|graka)(?![\s-]*(kühler|halter|stütze))"),
    "storage": re.compile(r"ohne\s+(ssd|festplatte|hdd|speichermedi)"),
    "ram": re.compile(r"ohne\s+(ram|arbeitsspeicher)"),
    "psu": re.compile(r"ohne\s+netzteil"),
    "cpu": re.compile(r"ohne\s+(cpu|prozessor)(?![\s-]*(kühler|kuehler|lüfter|luefter|cooler))"),
}
INTEGRATED_RE = re.compile(r"\b(imac|mac ?mini|mac ?studio|mac ?pro|macbook|all[- ]in[- ]one|aio[- ]pc|surface|raspberry|thin ?client|touch[- ]?panel)\b")
PC_TITLE_RE = re.compile(r"\b(pc|computer|rechner|tower|workstation|desktop|system|komplett|optiplex|thinkcentre|elitedesk|prodesk|gamer|gaming\s*pc|mini ?pc|nuc)\b")
EXTRAS = {
    "Monitor": re.compile(r"\b(monitor|bildschirm)\b"),
    "Tastatur": re.compile(r"\btastatur\b"),
    "Maus": re.compile(r"\bmaus\b"),
    "Windows-Lizenz": re.compile(r"windows\s*1[01]\s*(pro|home)?\s*(lizenz|key|aktiviert)|lizenz"),
}


def _defect(t: str) -> bool:
    for m in DEFECT_RE.finditer(t):
        if not NEG_RE.search(t[max(0, m.start() - 25):m.start()]):
            return True
    return False


def find_flags(title: str, text: str) -> dict:
    tt = normalize(title)
    return {
        "wanted": bool(re.match(r"\s*(suche|gesucht|ankauf|kaufe)\b", tt) or re.search(r"\bsuche\b", tt)),
        "trade": bool(re.search(r"\btausch", tt)),
        "defect": _defect(text),
        "without": [c for c, rx in WITHOUT.items() if rx.search(text)],
        "extras": [name for name, rx in EXTRAS.items() if rx.search(text)],
        "pc_title": bool(PC_TITLE_RE.search(tt)),
        "integrated": bool(INTEGRATED_RE.search(tt)),
    }


# --------------------------------------------------------------------------- Gesamt

def _extract_block(t: str) -> dict[str, list[Component]]:
    return {
        "cpu": find_cpus(t), "gpu": find_gpus(t), "ram": find_ram(t),
        "storage": find_storage(t), "mainboard": find_mainboards(t), "psu": find_psus(t),
    }


def extract(title: str, description: str = "") -> Extraction:
    """Erkennt Komponenten. Beschreibung hat Vorrang, fehlende Kategorien kommen aus dem Titel."""
    tn, dn = normalize(title), normalize(description)
    full = tn + "\n" + dn
    flags = find_flags(title, full)
    desc, tit = _extract_block(dn), _extract_block(tn)
    comps: list[Component] = []
    for cat in CORE:
        if cat in flags["without"]:
            continue
        src, txt = (desc, dn) if desc[cat] else (tit, tn)
        cands = src[cat]
        if cat == "storage":
            comps.extend(cands)
        else:
            c = _pick(cands, txt, cat)
            if c:
                comps.append(c)
    cats = {c.category for c in comps}
    need_ram = "ram" not in cats and "ram" not in flags["without"]
    need_sto = "storage" not in cats and "storage" not in flags["without"]
    if (need_ram or need_sto) and ("cpu" in cats or (flags["pc_title"] and "gpu" in cats)):
        for t in (tn, dn):
            extra = find_bare(t, need_ram, need_sto)
            if extra:
                comps.extend(extra)
                break
        cats = {c.category for c in comps}
    bundle = bool(re.search(r"bundle|aufrüst|aufruest|\bkit\b|\bset\b|mainboard|motherboard", tn)) and not flags["pc_title"]
    flags["complete_pc"] = not bundle and (
        (flags["pc_title"] and bool(cats & {"cpu", "gpu"})) or ("cpu" in cats and bool(cats & {"storage", "gpu"})))
    return Extraction(comps, flags)


def extract_title_only(title: str) -> Extraction:
    """Für Marktpreis-Abfragen: nur Titel, ohne Vorrangregeln."""
    return extract(title, "")
