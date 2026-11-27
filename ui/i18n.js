// ---- Languages ----
// Every piece of interface text goes through tr(). It looks the English text up in the chosen language's
// dictionary (ui/lang/<code>.json) and falls back to English. Numbers inside a text are handled for you:
// "Visited (8)" is looked up as "Visited ({n})".

// [file code, locale tag] in the order of the old tool's menu. The label comes from the system's own language names.
const LANGS = [
  ["de", "de-DE"], ["en", "en-US"], ["es", "es-ES"], ["fr", "fr-FR"], ["it", "it-IT"], ["nl", "nl-NL"], ["pl", "pl-PL"],
  ["pt-BR", "pt-BR"], ["pt-PT", "pt-PT"], ["tr", "tr-TR"], ["ru", "ru-RU"], ["ko", "ko-KR"], ["zh-CN", "zh-CN"], ["ja", "ja-JP"],
];

// "Deutsch (Deutschland)", "日本語 (日本)": a language written in itself, with its region
function langLabel(tag) {
  try {
    const n = new Intl.DisplayNames([tag], { type: "language" }).of(tag);
    return n.charAt(0).toLocaleUpperCase(tag) + n.slice(1);
  } catch { return tag; }
}
const flagOf = (code) => `lang/flags/${code}.png`;
const systemTag = () => navigator.language || "en-US";

const I18N = { lang: "en", locale: "en-US", dict: {}, data: {}, seen: new Set(), custom: [] };
const NUM = /-?\d[\d,]*(?:\.\d+)?/g;

function tr(s) {
  if (typeof s !== "string" || !s.trim()) return s;
  const m = s.match(/^(\s*)([\s\S]*?)(\s*)$/);
  const core = m[2];
  I18N.seen.add(core.replace(NUM, "{n}")); // lets a test run list every text the interface shows
  if (I18N.lang === "en") return s;
  const d = I18N.dict;
  if (d[core] !== undefined) return m[1] + d[core] + m[3];
  const nums = core.match(NUM);
  if (nums) {
    const hit = d[core.replace(NUM, "{n}")];
    if (hit !== undefined) { let i = 0; return m[1] + hit.replace(/\{n\}/g, () => nums[i++] ?? "") + m[3]; }
  }
  return s;
}

// Text with names in it: t("Will be hired in {a}", city)
function t(template, ...args) {
  return tr(template).replace(/\{([a-d])\}/g, (_, k) => args["abcd".indexOf(k)] ?? "");
}

// Game names (cities, cargo, companies) in the chosen language, from the old tool's name lists
function nm(kind, id, fallback) {
  return I18N.data[kind]?.[id] ?? fallback;
}
const cityNm = (id, fallback) => nm("cities", id, fallback);
const cargoNm = (id, fallback) => nm("cargo", String(id).replace(/^cargo\./, ""), fallback);
const companyNm = (key, fallback) => nm("companies", key, fallback);

function fmtNum(n) {
  return Number(n).toLocaleString(I18N.locale);
}

async function loadJson(path) {
  try { const r = await fetch(path); return r.ok ? await r.json() : {}; } catch { return {}; }
}

// Static texts in index.html carry data-t; remember their English and translate on every language change
function applyStatic() {
  document.querySelectorAll("[data-t]").forEach((el) => {
    if (!el.dataset.en) el.dataset.en = el.dataset.t || el.textContent.trim();
    const attr = el.dataset.tattr;
    if (attr) el.setAttribute(attr, tr(el.dataset.en)); else el.textContent = tr(el.dataset.en);
  });
  document.documentElement.lang = I18N.lang;
}

async function setLang(code, rerender = true) {
  const known = LANGS.find((l) => l[0] === code);
  try { I18N.custom = typeof invoke === "function" ? await invoke("custom_langs") : []; } catch { I18N.custom = []; }
  const isCustom = I18N.custom.some((c) => c.code === code);
  if (!known && !isCustom) code = "en";
  I18N.lang = code;
  I18N.locale = known ? known[1] : code;
  let dict = known && code !== "en" ? await loadJson(`lang/${code}.json`) : {};
  if (isCustom) { // a file you made or edited: filled-in values win over the built-in text
    try { const mine = JSON.parse(await invoke("read_custom_lang", { code })); for (const [k, v] of Object.entries(mine)) if (k !== "_name" && String(v).trim()) dict[k] = v; } catch {}
  }
  I18N.dict = code === "en" ? {} : dict;
  I18N.data = known && code !== "en" ? await loadJson(`lang/data_${code}.json`) : {};
  if (code === "pt-PT" && !Object.keys(I18N.data.cities || {}).length) I18N.data = await loadJson("lang/data_pt-BR.json"); // same names
  try { localStorage.setItem("tse-lang", code); } catch {}
  applyStatic();
  if (rerender && typeof scan === "function") {
    await scan();
    if (typeof cur !== "undefined" && cur) render();
  }
}

function initialLang() {
  try { const s = localStorage.getItem("tse-lang"); if (s) return s; /* a saved choice, built in or custom */ } catch {}
  const nav = (navigator.language || "en").toLowerCase();
  return (LANGS.find((l) => l[0].toLowerCase() === nav) || LANGS.find((l) => l[0].toLowerCase() === nav.split("-")[0]) || LANGS.find((l) => l[0] === "en"))[0];
}
