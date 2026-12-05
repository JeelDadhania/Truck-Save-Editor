// Small visual helpers: game and Steam icons, country flags, brand tiles.
const svgEl = (html, size = 16, cls = "") => {
  const s = document.createElement("span");
  s.className = "ico " + cls;
  s.style.cssText = `width:${size}px;height:${size}px`;
  s.innerHTML = html;
  return s;
};
const TRUCK = '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M2 6h12v9H2zM15 9h4l3 3v3h-7zM6.5 19a2 2 0 100-4 2 2 0 000 4zm11 0a2 2 0 100-4 2 2 0 000 4z"/></svg>';
const STEAM = '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 1a11 11 0 00-11 10.2l5.9 2.4a3.1 3.1 0 011.8-.5l2.7-3.8v-.1a4.2 4.2 0 114.2 4.2h-.1l-3.8 2.7a3.1 3.1 0 01-6.1.8L1.2 14.6A11 11 0 1012 1zM7.6 18.6l-1.4-.6a2.3 2.3 0 104.3-1.7l1.4.6a1.6 1.6 0 11-4.3 1.7zm9.2-5.3a2.8 2.8 0 100-5.6 2.8 2.8 0 000 5.6zm0-.9a1.9 1.9 0 110-3.8 1.9 1.9 0 010 3.8z"/></svg>';
const steamIcon = () => svgEl(STEAM, 15, "steam");
// ETS2 = blue truck, ATS = red truck, with the game name next to it
const gameIcon = (game) => h("span", { class: "game " + String(game).toLowerCase() }, svgEl(TRUCK, 15, "gtruck"), h("b", {}, game));

// Country flags, drawn small. Stripes: [direction, colors]; extras for the crosses and the UK.
const S = (dir, ...c) => ({ dir, c });
const FLAG_DEF = {
  austria: S("h", "#ed2939", "#fff", "#ed2939"), belgium: S("v", "#000", "#fdda24", "#ef3340"), bulgaria: S("h", "#fff", "#00966e", "#d62612"),
  croatia: S("h", "#ff0000", "#fff", "#171796"), czech: S("h", "#fff", "#d7141a"), estonia: S("h", "#0072ce", "#000", "#fff"),
  france: S("v", "#0055a4", "#fff", "#ef4135"), germany: S("h", "#000", "#dd0000", "#ffce00"), hungary: S("h", "#ce2939", "#fff", "#477050"),
  italy: S("v", "#009246", "#fff", "#ce2b37"), latvia: S("h", "#9e3039", "#fff", "#9e3039"), lithuania: S("h", "#fdb913", "#006a44", "#c1272d"),
  luxembourg: S("h", "#ed2939", "#fff", "#00a1de"), netherlands: S("h", "#ae1c28", "#fff", "#21468b"), poland: S("h", "#fff", "#dc143c"),
  romania: S("v", "#002b7f", "#fcd116", "#ce1126"), russia: S("h", "#fff", "#0039a6", "#d52b1e"), slovakia: S("h", "#fff", "#0b4ea2", "#ee1c25"),
  ireland: S("v", "#169b62", "#fff", "#ff883e"), ukraine: S("h", "#0057b7", "#ffd700"), serbia: S("h", "#c6363c", "#0c4076", "#fff"),
  greece: S("h", "#0d5eaf", "#fff", "#0d5eaf", "#fff", "#0d5eaf"), spain: S("h", "#aa151b", "#f1bf00", "#f1bf00", "#aa151b"),
  portugal: S("v", "#006600", "#006600", "#ff0000", "#ff0000", "#ff0000"), turkey: S("h", "#e30a17"), albania: S("h", "#e41e20"),
  usa: S("h", "#b22234", "#fff", "#b22234", "#fff", "#b22234", "#fff", "#b22234"), mexico: S("v", "#006847", "#fff", "#ce1126"),
  canada: S("v", "#d52b1e", "#fff", "#fff", "#d52b1e"), finland: { cross: ["#fff", "#003580"] }, sweden: { cross: ["#006aa7", "#fecc00"] },
  denmark: { cross: ["#c8102e", "#fff"] }, norway: { cross: ["#ba0c2f", "#fff", "#00205b"] }, switzerland: { swiss: true }, uk: { uk: true },
  slovenia: S("h", "#fff", "#0057a8", "#ee1c25"), belarus: S("h", "#c8313e", "#c8313e", "#4aa657"), moldova: S("v", "#0046ae", "#ffd200", "#cc092f"), andorra: S("v", "#10069f", "#fedf00", "#d50032"), egypt: S("h", "#ce1126", "#fff", "#000"), iraq: S("h", "#ce1126", "#fff", "#000"), syria: S("h", "#ce1126", "#fff", "#000"), jordan: S("h", "#000", "#fff", "#007a3d"), macedonia: S("h", "#d20000", "#ffe600"), liecht: S("h", "#002b7f", "#ce1126"), cyprus: S("h", "#fff", "#d57800"), bosnia: S("v", "#002f6c", "#f2cd00"), lebanon: S("h", "#ed1c24", "#fff", "#fff", "#00a651"), saudia: S("h", "#006c35"),
  iceland: { cross: ["#02529c", "#fff", "#dc1e35"] }, bulgaria2: null,
};
const norm = (c) => String(c || "").toLowerCase().replace(/[ _-]/g, "");
function flagSvg(country) {
  const key = norm(country);
  const d = FLAG_DEF[{ unitedkingdom: "uk", czechrepublic: "czech", unitedstates: "usa", arizona: "usa", california: "usa", nevada: "usa", newmexico: "usa", oregon: "usa", utah: "usa", washington: "usa" }[key] || key];
  const box = (inner) => `<svg viewBox="0 0 30 20" preserveAspectRatio="none">${inner}</svg>`;
  if (!d) return box('<rect width="30" height="20" fill="#3a3e50"/>');
  if (d.uk) return box('<rect width="30" height="20" fill="#012169"/><path d="M0 0L30 20M30 0L0 20" stroke="#fff" stroke-width="4"/><path d="M0 0L30 20M30 0L0 20" stroke="#c8102e" stroke-width="1.6"/><path d="M15 0V20M0 10H30" stroke="#fff" stroke-width="6"/><path d="M15 0V20M0 10H30" stroke="#c8102e" stroke-width="3.4"/>');
  if (d.swiss) return box('<rect width="30" height="20" fill="#d52b1e"/><path d="M15 4v12M9 10h12" stroke="#fff" stroke-width="4"/>');
  if (d.cross) { const [bg, fg, ring] = d.cross; const o = ring ? 'stroke="' + ring + '"' : ""; return box(`<rect width="30" height="20" fill="${bg}"/><path d="M10 0V20M0 10H30" stroke="${fg}" stroke-width="4.4"/>` + (ring ? `<path d="M10 0V20M0 10H30" stroke="${ring}" stroke-width="2"/>` : "")); }
  const n = d.c.length;
  const parts = d.c.map((col, i) => d.dir === "h" ? `<rect y="${(20 / n) * i}" width="30" height="${20 / n + 0.2}" fill="${col}"/>` : `<rect x="${(30 / n) * i}" width="${30 / n + 0.2}" height="20" fill="${col}"/>`);
  return box(parts.join(""));
}
const flagIcon = (country) => { const s = svgEl(flagSvg(country), 22, "flag"); s.style.height = "15px"; s.title = country || ""; return s; };

// ETS2/ATS country keys come lowercase ("spain", "uk"); show them as proper names
const COUNTRY_NAME = { uk: "United Kingdom", czech: "Czech Republic", usa: "United States" };
const countryName = (c) => {
  const raw = String(c || "");
  const en = COUNTRY_NAME[norm(raw)] || raw.replace(/[_-]/g, " ").replace(/\b\w/g, (m) => m.toUpperCase());
  return typeof nm === "function" ? nm("countries", raw.replace(/ /g, "_"), en) : en;
};
const countryTag = (c) => h("span", { class: "country" }, flagIcon(c), countryName(c));

// Brand tile: a lettered square in a colour taken from the name (stands in for a logo)
function brandTile(name, size = 28) {
  const word = String(name || "?").trim();
  let hue = 0;
  for (const ch of word) hue = (hue * 31 + ch.charCodeAt(0)) % 360;
  const t = h("span", { class: "brand-tile", style: `width:${size}px;height:${size}px;background:hsl(${hue} 38% 22%);color:hsl(${hue} 70% 78%);border-color:hsl(${hue} 38% 34%)` }, word.slice(0, 2));
  return t;
}

// One dialog design for Settings, Language, Help, Import and the parts editor
function dlg(title, sub, body, close, opts = {}) {
  return h("div", { class: "dialog" + (opts.wide ? " wide" : "") },
    h("div", { class: "dhead" },
      h("div", { class: "dtitle" }, h("h2", {}, title), sub && h("span", { class: "dsub" }, sub)),
      opts.headExtra || null,
      h("button", { class: "ghost dx", title: "Close", onclick: close }, "✕")),
    h("div", { class: "dbody" }, ...[].concat(body).filter(Boolean)),
    opts.foot ? h("div", { class: "dfoot" }, ...[].concat(opts.foot)) : null);
}
// A bordered section with a small numbered label
let secN = 0;
const dsec = (label, ...kids) => h("section", { class: "dsec" }, h("div", { class: "dlabel" }, label), ...kids.flat().filter(Boolean));

// Line icons (24px grid, 1.8 stroke)
const ICONS = {
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 00.3 1.8l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.8-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 11-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.8.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.8 1.7 1.7 0 00-1.5-1H3a2 2 0 110-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.8l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.8.3H9a1.7 1.7 0 001-1.5V3a2 2 0 114 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.8-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.8V9a1.7 1.7 0 001.5 1H21a2 2 0 110 4h-.1a1.7 1.7 0 00-1.5 1z"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3z"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9.2a2.6 2.6 0 015 .8c0 1.7-2.5 2.2-2.5 3.8M12 17.2v.1"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4 3.6-6 8-6s8 2 8 6"/>',
  bus: '<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M3 11h18M8 5v6M13 5v6"/><circle cx="7" cy="18.5" r="1.5"/><circle cx="17" cy="18.5" r="1.5"/>',
  truck: '<path d="M2 6h12v10H2zM14 9h4.5l3.5 3.5V16h-8z"/><circle cx="6.5" cy="18" r="2"/><circle cx="17.5" cy="18" r="2"/>',
  garage: '<path d="M3 21V9l9-5 9 5v12M7 21v-7h10v7M7 17h10"/>',
  pin: '<path d="M12 21s7-6.2 7-12a7 7 0 10-14 0c0 5.8 7 12 7 12z"/><circle cx="12" cy="9" r="2.5"/>',
  people: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c0-3.6 3-5.5 6.5-5.5s6.5 1.9 6.5 5.5M16 4.8a3.5 3.5 0 010 6.4M18 14.8c2.2.6 3.5 2.2 3.5 5.2"/>',
  box: '<path d="M3 7.5L12 3l9 4.5v9L12 21l-9-4.5zM3 7.5l9 4.5 9-4.5M12 12v9"/>',
  route: '<circle cx="6" cy="19" r="2"/><circle cx="18" cy="5" r="2"/><path d="M8 19h7a3.5 3.5 0 000-7H9a3.5 3.5 0 010-7h7"/>',
  backup: '<path d="M3 12a9 9 0 109-9 9.7 9.7 0 00-6.7 2.8L3 8M3 3v5h5M12 7v5l3 2"/>',
  folder: '<path d="M3 6.5A1.5 1.5 0 014.5 5H9l2 2.5h8.5A1.5 1.5 0 0121 9v9a1.5 1.5 0 01-1.5 1.5h-15A1.5 1.5 0 013 18z"/>',
  copy: '<rect x="9" y="9" width="11" height="11"/><path d="M5 15V5h10"/>',
  save: '<path d="M5 3h11l3 3v15H5zM8 3v6h7V3M8 21v-7h8v7"/>',
  undo: '<path d="M9 14L4 9l5-5M4 9h10a6 6 0 010 12h-3"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  wrench: '<path d="M14.7 6.3a4 4 0 005 5L21 13l-8 8-3-3 8-8zM3 21l5-5"/>',
  fuel: '<path d="M4 21V5a2 2 0 012-2h6a2 2 0 012 2v16M3 21h12M14 10h2.5a1.5 1.5 0 011.5 1.5V16a1.5 1.5 0 003 0V9l-3-3M6 8h6"/>',
  refresh: '<path d="M20 11a8 8 0 00-14-4L4 9M4 4v5h5M4 13a8 8 0 0014 4l2-2M20 20v-5h-5"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="M21 21l-4.5-4.5"/>',
  trash: '<path d="M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14M10 11v6M14 11v6"/>',
  star: '<path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7"/>',
  restore: '<rect x="5" y="9" width="10" height="10"/><path d="M9 9V5h10v10h-5"/>',
  min: '<path d="M5 12h14"/>',
  max: '<rect x="5" y="5" width="14" height="14"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  flag: '<path d="M5 21V4M5 4h13l-2.5 4.5L18 13H5"/>',
};
const ic = (name, size = 16) => { const s = svgEl(`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="square" stroke-linejoin="miter">${ICONS[name] || ""}</svg>`, size, "line"); return s; };

document.querySelectorAll("i[data-ic]").forEach((e) => e.replaceWith(ic(e.dataset.ic)));

// Theme: system, dark or light
const THEMES = [["system", "System"], ["dark", "Dark"], ["light", "Light"]];
function setTheme(t) {
  localStorage.setItem("tse-theme", t);
  document.documentElement.dataset.theme = t === "system" ? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark") : t;
}
matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => { if ((localStorage.getItem("tse-theme") || "system") === "system") setTheme("system"); });

// A dropdown that shows a flag (or icon) in front of every option: items are {value, label, flag}
function flagSelect(items, value, onpick) {
  const menu = h("div", { class: "pmenu", hidden: true });
  const wrap = h("div", { class: "pickwrap fsel" });
  const cur = () => items.find((i) => i.value === value) || items[0];
  const face = (i) => [i.flag ? h("img", { class: "flag", src: i.flag, alt: "" }) : null, h("span", { class: "fname" }, i.label)];
  const draw = () => {
    const btn = h("button", { class: "pick", onclick: (e) => { e.stopPropagation(); menu.hidden = !menu.hidden; } }, h("span", { class: "plabel" }, ...face(cur())), h("span", { class: "chev" }, "▾"));
    menu.replaceChildren(...items.map((i) => h("button", { class: "pitem" + (i.value === value ? " on" : ""), onclick: () => { value = i.value; menu.hidden = true; draw(); onpick(i.value); } }, h("span", { class: "plabel" }, ...face(i)))));
    wrap.replaceChildren(btn, menu);
  };
  draw();
  return wrap;
}

// a click anywhere else closes every open dropdown
document.addEventListener("click", () => document.querySelectorAll(".pmenu").forEach((m) => (m.hidden = true)));

// Window controls: the window has no system title bar, the top bar does its job
(function () {
  const w = window.__TAURI__ && !window.__TAURI__.mock && window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow;
  if (!w) return;
  const win = w();
  document.querySelector(".wctl").hidden = false;
  document.getElementById("wMin").onclick = () => win.minimize();
  const maxBtn = document.getElementById("wMax");
  const sync = async () => { const m = await win.isMaximized(); maxBtn.replaceChildren(ic(m ? "restore" : "max", 18)); maxBtn.title = m ? "Restore" : "Maximize"; };
  maxBtn.onclick = () => win.toggleMaximize();
  win.onResized(sync); sync();
  document.getElementById("wClose").onclick = () => win.close();
})();

// Show the window only after the page has drawn its first frame, so there is no white or black flash
(function () {
  const w = window.__TAURI__ && !window.__TAURI__.mock && window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow;
  if (!w) return;
  const show = () => requestAnimationFrame(() => requestAnimationFrame(() => w().show().then(() => w().setFocus()).catch(() => {})));
  if (document.readyState === "complete") show(); else addEventListener("load", show);
})();

// A company or truck-brand logo from the player's own game; a lettered tile until it is read, or if there is none.
const logoCache = new Map(); // "company:bcp" -> data URL, or "" when the game has none
let logoWaiting = new Map(); // id -> tiles that want it
function showLogo(tile, url, name, kind) {
  if (!url) return;
  const img = new Image();
  img.src = url;
  img.alt = name;
  tile.classList.add("haslogo", "logo-" + kind);
  tile.replaceChildren(img);
}
function fetchLogos() {
  const want = logoWaiting;
  logoWaiting = new Map();
  const ids = [...want.keys()];
  invoke("logos", { game: cur?.game || "ETS2", ids }).then((got) => {
    for (const id of ids) {
      logoCache.set(`${cur?.game || "ETS2"}|${id}`, got[id] || "");
      for (const [tile, name] of want.get(id)) showLogo(tile, got[id], name, id.split(":")[0]);
    }
  }).catch(() => {}); // no game on this computer: the lettered tiles stay
}
function logoTile(kind, key, name, size = 28) {
  const tile = brandTile(name, size);
  if (!key) return tile;
  const id = `${kind}:${key}`, known = logoCache.get(`${cur?.game || "ETS2"}|${id}`);
  if (known !== undefined) { showLogo(tile, known, name, kind); return tile; }
  if (!logoWaiting.size) setTimeout(fetchLogos, 0);
  if (!logoWaiting.has(id)) logoWaiting.set(id, []);
  logoWaiting.get(id).push([tile, name]);
  return tile;
}
// "Mercedes-Benz Actros" -> "mercedes"; trailer makers have no logo in the game
const truckBrand = (model) => String(model || "").split(/[ -]/)[0].toLowerCase().replace(/[^a-z0-9_]/g, "");
