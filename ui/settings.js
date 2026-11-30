// ---- Program settings: display units and currency (stored on this PC only) ----
// Rates relative to the game's own money (EUR in Euro Truck Simulator 2, USD in American Truck Simulator).
const CURRENCIES = {
  ETS2: [["EUR", 1, "€", ""], ["GBP", 0.8836, "£", ""], ["CHF", 1.099, "", " CHF"], ["BGN", 1.956, "", " лв"], ["PLN", 4.308, "", " zł"], ["RON", 4.76, "", " lei"],
    ["TRY", 6.436, "₺", ""], ["DKK", 7.469, "", " kr"], ["NOK", 10.03, "", " kr"], ["SEK", 10.81, "", " kr"], ["CZK", 25.85, "", " Kč"], ["RUB", 70.69, "₽", ""], ["HUF", 332, "", " Ft"]],
  ATS: [["USD", 1, "$", ""], ["EUR", 0.856, "€", ""], ["CAD", 1.3, "C$", ""], ["MXN", 18.69, "MX$", ""]],
};

const settings = (() => {
  const d = { distance: "km", currency: { ETS2: "EUR", ATS: "USD" } };
  try { return { ...d, ...JSON.parse(localStorage.getItem("tse-settings") || "{}") }; } catch { return d; }
})();
const saveSettings = () => { try { localStorage.setItem("tse-settings", JSON.stringify(settings)); } catch {} };

function fmtDist(km) {
  return settings.distance === "mi" ? `${fmt(Math.round(km * 0.621371))} mi` : `${fmt(km)} km`;
}

function fmtMoney(n) {
  const game = (typeof cur !== "undefined" && cur?.game) || "ETS2";
  const list = CURRENCIES[game] || CURRENCIES.ETS2;
  const [, rate, pre, post] = list.find((c) => c[0] === settings.currency[game]) || list[0];
  return `${pre}${fmt(Math.round(n * rate))}${post}`;
}

async function makeBlankTranslation() {
  const sys = systemTag();
  try {
    const keys = Object.keys(await loadJson("lang/en.json"));
    const template = { _name: langLabel(sys) };
    keys.forEach((k) => (template[k] = ""));
    const file = await invoke("make_blank_translation", { code: sys, content: JSON.stringify(template, null, 2) });
    toast(`${tr("Blank translation created:")} ${file}`);
  } catch (e) { toast(String(e), true); }
}

function themeSeg() {
  const cur = localStorage.getItem("tse-theme") || "system";
  const box = h("div", { class: "seg" }, THEMES.map(([k, l]) => h("button", { class: "segb" + (cur === k ? " on" : ""), onclick: () => { setTheme(k); box.replaceWith(themeSeg()); } }, l)));
  return box;
}

async function openSettings() {
  try { I18N.custom = await invoke("custom_langs"); } catch { I18N.custom = []; }
  const close = () => { document.getElementById("modal")?.remove(); if (cur) render(); };
  const row = (label, control, hint) => h("div", { class: "setrow" }, h("div", {}, h("b", {}, label), hint && h("small", { class: "block dim" }, hint)), control);
  openSettings.dist = () => h("div", { class: "seg" }, [["km", "Kilometres"], ["mi", "Miles"]].map(([k, l]) => h("button", { class: "segb" + (settings.distance === k ? " on" : ""), onclick: (e) => { settings.distance = k; saveSettings(); e.target.parentNode.replaceWith(openSettings.dist()); } }, l)));
  const curSel = (game) => {
    const s = h("select", { onchange: () => { settings.currency[game] = s.value; saveSettings(); } },
      CURRENCIES[game].map(([code, , pre, post]) => h("option", { value: code, selected: code === settings.currency[game] }, `${code}  (${(pre + "1" + post).trim()})`)));
    return s;
  };
  const langSel = flagSelect([...LANGS.map(([code, tag]) => ({ value: code, label: langLabel(tag), flag: flagOf(code) })), ...I18N.custom.filter((c) => !LANGS.some((l) => l[0] === c.code)).map((c) => ({ value: c.code, label: c.name, flag: null }))], I18N.lang, async (code) => { document.getElementById("modal")?.remove(); await setLang(code); openSettings(); });
  const auto = h("input", { type: "checkbox", class: "chk", checked: settings.autoCheck !== false, onchange: () => { settings.autoCheck = auto.checked; saveSettings(); } });
  const link = (label, key) => h("button", { class: "ghost small", onclick: () => invoke("open_link", { url: LINKS[key] }).catch((e) => toast(String(e), true)) }, label, " ↗");
  const version = $("ver").textContent;
  const dev = await invoke("is_debug").catch(() => false);
  const result = h("small", { class: "dim" }, "");
  const checkBtn = h("button", { class: "ghost small", onclick: async () => {
    checkBtn.disabled = true; result.className = "dim"; result.replaceChildren(tr("Checking…"));
    try {
      const u = window.__TAURI__.mock ? null : await invoke("check_update");
      if (u) { result.className = ""; result.replaceChildren(`${tr("Version")} ${u.version} ${tr("is available.")} `, h("button", { class: "small", onclick: () => { document.getElementById("modal")?.remove(); offerUpdate(u.version, false, u.notes); $("update").click(); } }, "Update now")); }
      else result.replaceChildren(tr("You have the latest version."));
    } catch (e) { result.replaceChildren(tr("Could not check for updates. Check your internet connection and try again.")); }
    checkBtn.disabled = false;
  } }, "Check for updates");
  const modal = h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    dlg("Settings", `TruckWright ${version}`, [
      h("div", { class: "dgrid" },
        h("div", { class: "dcol" },
          dsec("Appearance", row("Theme", themeSeg()), row("Language", langSel), h("button", { class: "ghost small langblank", title: "Creates a file with every text of the program and empty translations. Fill them in, then choose your language here.", onclick: makeBlankTranslation }, ic("globe", 16), h("span", { class: "blanktxt" }, h("b", {}, tr("Make blank translation for system language")), h("small", {}, langLabel(systemTag()))))),
          dsec("Units", row("Distance", openSettings.dist()))),
        h("div", { class: "dcol" },
          dsec("Money", row("Money shown as (Euro Truck Simulator 2)", curSel("ETS2")), row("Money shown as (American Truck Simulator)", curSel("ATS")), h("small", { class: "dim" }, "These only change how numbers are shown. Your saves always keep the game's own units.")),
          dsec("Updates",
            h("label", { class: "inline" }, auto, " ", tr("Check for updates when the program starts")),
            row("Version", checkBtn, version),
            result,
            dev ? h("button", { class: "ghost small", title: "Development build only: shows the update pop-up with a made-up version", onclick: () => { close(); offerUpdate("9.9.9", true, SAMPLE_NOTES); } }, "Preview the update pop-up") : null),
          dsec("Community", h("div", { class: "row tight" }, link("GitHub", "project"), link("Report a problem", "issues")))))],
      close, { wide: true, foot: h("button", { onclick: close }, "Done") }));
  document.body.append(modal);
}

document.getElementById("settingsBtn").onclick = openSettings;
document.getElementById("helpBtn").onclick = () => openHelp();
