"""Builds ui/lang/*.json from tools/translations/*.tsv.

Each TSV row: English text, then de es fr it ja ko nl pl pt-BR pt-PT ru tr zh-CN.
An empty cell falls back to the old tool's translation of the same text (if any), then to English.
A blank pt-PT cell uses the pt-BR text.

Game names (cities, cargo, companies, countries) come from the name lists of the original TS SE Tool
(Apache-2.0, https://github.com/LIPtoH/TS-SE-Tool). Pass its lang folder as the first argument:
    python tools/build_lang.py "<path to TS.SE.Tool>/lang"
"""
import glob, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "ui", "lang")
CODES = ["de", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt-BR", "pt-PT", "ru", "tr", "zh-CN"]
OLD_FOLDER = {"de": "de-DE", "es": "es-ES", "fr": "fr-FR", "it": "it-IT", "ja": "ja-JP", "ko": "ko-KR", "nl": "nl-NL",
              "pl": "pl-PL", "pt-BR": "pt-BR", "pt-PT": "pt-PT", "ru": "ru-RU", "tr": "tr-TR", "zh-CN": "zh-CN"}


def read_pairs(path):
    out = {}
    if not os.path.isfile(path):
        return out
    for line in open(path, encoding="utf-8-sig"):
        line = line.rstrip("\n")
        if ";" in line and not line.startswith("["):
            k, v = line.split(";", 1)
            if k and v.strip():
                out[k] = v.strip()
    return out


def main():
    old_root = sys.argv[1] if len(sys.argv) > 1 else None
    rows = {}
    for f in sorted(glob.glob(os.path.join(HERE, "translations", "*.tsv"))):
        for n, line in enumerate(open(f, encoding="utf-8"), 1):
            line = line.rstrip("\n")
            if not line.strip():
                continue
            cells = line.split("\t")
            cells += [""] * (14 - len(cells))
            if len(cells) > 14:
                raise SystemExit(f"{os.path.basename(f)}:{n}: too many columns ({len(cells)}) in: {cells[0][:60]}")
            key = cells[0]
            if key in rows:
                raise SystemExit(f"{os.path.basename(f)}:{n}: duplicate key: {key[:60]}")
            rows[key] = dict(zip(CODES, cells[1:]))

    # fallback: the old tool's interface translations, matched by identical English text
    old_en, old_tr = {}, {}
    if old_root:
        old_en = read_pairs(os.path.join(old_root, "Default", "lngfile.txt"))
        for code in CODES:
            old_tr[code] = read_pairs(os.path.join(old_root, OLD_FOLDER[code], "lngfile.txt"))
    by_text = {}
    for k, v in old_en.items():
        by_text.setdefault(v.lower(), []).append(k)

    os.makedirs(OUT, exist_ok=True)
    report = []
    for code in CODES:
        d = {}
        for key, cells in rows.items():
            val = cells[code] or (cells["pt-BR"] if code == "pt-PT" else "")
            if not val and old_root:
                for ok in by_text.get(key.lower(), []):
                    if old_tr[code].get(ok):
                        val = old_tr[code][ok]
                        break
            if val:
                d[key] = val
        json.dump(d, open(os.path.join(OUT, f"{code}.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=0, sort_keys=True)
        report.append((code, len(d), len(rows)))

    # English key list: used by "Make blank translation for system language"
    json.dump({k: k for k in rows}, open(os.path.join(OUT, "en.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=0, sort_keys=True)

    # game names in each language
    if old_root:
        for code in CODES:
            folder = os.path.join(old_root, OLD_FOLDER[code])
            data = {
                "cities": read_pairs(os.path.join(folder, "cities_translate.txt")),
                "cargo": read_pairs(os.path.join(folder, "cargo_translate.txt")),
                "companies": read_pairs(os.path.join(folder, "companies_translate.txt")),
                "countries": read_pairs(os.path.join(folder, "countries_translate.txt")),
            }
            json.dump(data, open(os.path.join(OUT, f"data_{code}.json"), "w", encoding="utf-8"), ensure_ascii=False, separators=(",", ":"))
            report.append((f"data_{code}", sum(len(v) for v in data.values()), 0))
    for r in report:
        print(*r)
    print("rows:", len(rows))


main()
