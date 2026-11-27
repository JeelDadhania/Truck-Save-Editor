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

function openSettings() {
  const close = () => { document.getElementById("modal")?.remove(); if (cur) render(); };
  const row = (label, control, hint) => h("div", { class: "setrow" }, h("div", {}, h("b", {}, label), hint && h("small", { class: "block dim" }, hint)), control);
  openSettings.dist = () => h("div", { class: "seg" }, [["km", "Kilometres"], ["mi", "Miles"]].map(([k, l]) => h("button", { class: "segb" + (settings.distance === k ? " on" : ""), onclick: (e) => { settings.distance = k; saveSettings(); e.target.parentNode.replaceWith(openSettings.dist()); } }, l)));
  const curSel = (game) => {
    const s = h("select", { onchange: () => { settings.currency[game] = s.value; saveSettings(); } },
      CURRENCIES[game].map(([code, , pre, post]) => h("option", { value: code, selected: code === settings.currency[game] }, `${code}  (${(pre + "1" + post).trim()})`)));
    return s;
  };
  const modal = h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    h("div", { class: "dialog" },
      h("h2", {}, "Settings"),
      h("p", { class: "dim" }, "These only change how numbers are shown. Your saves always keep the game's own units."),
      row("Distance", openSettings.dist()),
      row("Money shown as (Euro Truck Simulator 2)", curSel("ETS2"), "Converts the game's euros for display"),
      row("Money shown as (American Truck Simulator)", curSel("ATS")),
      h("div", { class: "row" }, h("button", { onclick: close }, "Done"))));
  document.body.append(modal);
}

document.getElementById("settingsBtn").onclick = openSettings;
document.getElementById("helpBtn").onclick = () => openHelp();
