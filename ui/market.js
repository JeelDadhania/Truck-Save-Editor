// ---- Cargo market and Freight market ----
let marketCache = null;
async function loadMarket() {
  if (!marketCache || marketCache.dir !== cur.dir || marketCache.data === null) {
    marketCache = { dir: cur.dir, data: await invoke("get_market", { dir: cur.dir }), countries: new Map() };
    marketCache.points = await invoke("map_points", { game: cur.game }).catch(() => ({})) || {};
    marketCache.perUnit = kmPerUnit(marketCache.data, marketCache.points);
    try { (await invoke("get_cities", { dir: cur.dir, game: cur.game })).forEach((c) => marketCache.countries.set(c.id, c.country)); } catch {}
  }
  return marketCache.data;
}
// Road km per map unit in a straight line: the middle value over every offer the save already holds
const lineBetween = (a, b) => (a && b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : 0);
function kmPerUnit(m, points) {
  const ratios = [];
  for (const c of m.companies) for (const o of c.offers) {
    const line = lineBetween(points[`${c.key}.${c.city_id}`], points[o.target]);
    // very short hops wind too much to say anything about long roads
    if (!o.empty && o.distance > 0 && line > 3000) ratios.push(o.distance / line);
  }
  ratios.sort((a, b) => a - b);
  return ratios.length >= 20 ? ratios[ratios.length >> 1] : 0;
}
// Estimated road distance between two "company.city" yards; 0 when it cannot be told
function estimateKm(from, to) {
  const line = from === to ? 0 : lineBetween(marketCache?.points?.[from], marketCache?.points?.[to]);
  return line && marketCache.perUnit ? Math.max(1, Math.round(line * marketCache.perUnit)) : 0;
}
// The middle of the distances the save holds between two cities (either direction, any company); 0 if none
function cityPairKm(m, a, b) {
  if (a === b) return 0;
  const cityOf = (target) => target.slice(target.indexOf(".") + 1);
  const v = m.distances.filter((d) => d.km > 0 && ((d.from_city === a && cityOf(d.to) === b) || (d.from_city === b && cityOf(d.to) === a))).map((d) => d.km).sort((x, y) => x - y);
  return v.length ? v[v.length >> 1] : 0;
}
const countryOfCity = (id) => marketCache?.countries?.get(id) || "";
const hm = (min) => (min < 0 ? "overdue" : `${Math.floor(min / 60)} h ${String(min % 60).padStart(2, "0")} m`);
const URGENCY = ["Standard", "Important", "Urgent"];
const cityOptions = (companies, only) => {
  const map = new Map();
  companies.filter(only || (() => true)).forEach((c) => map.set(c.city_id, c));
  return [...map.values()].sort((a, b) => a.city.localeCompare(b.city));
};
const cityLabel = (c) => `${cityNm(c.city_id, c.city)}${c.code ? ` [${c.code}]` : ""}`;
const coName = (c) => companyNm(c.key, c.name);
// "Company (City)" of an offer's destination, in the chosen language
const targetName = (o) => {
  const [co, ci] = String(o.target).split(".");
  const en = String(o.target_name).match(/^(.*) \((.*)\)$/);
  return `${companyNm(co, en ? en[1] : co)} (${cityNm(ci, en ? en[2] : ci)})`;
};

// ---------- Cargo market ----------
let cmCity = null;
async function cargoTab() {
  const m = await loadMarket();
  const slotted = m.companies.filter((c) => c.slots > 0);
  const cities = cityOptions(slotted);
  if (!cities.some((c) => c.city_id === cmCity)) cmCity = cities[0]?.city_id;
  const inCity = slotted.filter((c) => c.city_id === cmCity);
  const sel = h("select", { onchange: () => { cmCity = sel.value; render(); } }, cities.map((c) => h("option", { value: c.city_id, selected: c.city_id === cmCity }, cityLabel(c))));
  const status = (c) => {
    const q = pending.get("seeds:" + c.id) || pending.get("seeds:city:" + cmCity);
    return q ? (q.mode === "reset" ? "Cargo list will be reset when you save" : "Cargo list will be re-rolled when you save") : null;
  };
  const setCity = (mode) => () => {
    inCity.forEach((c) => unqueue("seeds:" + c.id));
    queue("seeds:city:" + cmCity, { do: "set_cargo_seeds", companies: inCity.map((c) => c.id), mode });
    toast(mode === "reset" ? "Reset queued for every company in this city" : "Randomize queued for every company in this city");
    render();
  };
  const setOne = (c, mode) => () => { unqueue("seeds:city:" + cmCity); queue("seeds:" + c.id, { do: "set_cargo_seeds", companies: [c.id], mode }); toast("Queued"); render(); };
  const card = (c) => h("div", { class: "card veh" },
    h("div", { class: "vhead" }, h("div", { class: "vtitle" }, logoTile("company", c.key, coName(c)), h("div", {}, h("b", { class: "vname" }, coName(c)), h("small", { class: "block" }, countryOfCity(c.city_id) ? countryTag(countryOfCity(c.city_id)) : cityNm(c.city_id, c.city)))), badge(`${c.slots} offer slots`)),
    status(c) && h("small", { class: "pendingnote" }, status(c)),
    h("div", { class: "seeds" }, h("span", { class: "dim" }, "Cargo seeds (when the game next rolls cargo)"),
      c.seeds.length ? h("div", { class: "seedlist" }, c.seeds.map((t) => h("span", { class: "seed" }, hm(t - m.game_time)))) : h("small", { class: "dim" }, "None: the game will roll new ones")),
    h("table", { class: "mini" },
      h("tbody", {}, c.offers.map((o) => h("tr", { class: o.empty ? "dim" : "" },
        h("td", {}, "#" + (o.slot + 1)),
        h("td", {}, o.empty ? "Empty slot" : `${cargoNm(o.cargo_id, o.cargo)} → ${targetName(o)}`),
        h("td", { class: "right" }, o.empty ? "" : `${fmtDist(o.distance)} · ${hm(o.minutes_left)}`),
        h("td", {}, !o.empty && badge(URGENCY[o.urgency], "u" + o.urgency)))))),
    h("div", { class: "row tight" },
      h("button", { class: "ghost", onclick: setOne(c, "reset") }, "Reset cargo list"),
      h("button", { class: "ghost", onclick: setOne(c, "random") }, "Randomize cargo list")));
  return h("div", {},
    note("Each company decides which cargo it offers from its cargo seeds. Reset makes the game roll a fresh list. Randomize sets new random seeds, so the offers change. The table shows what is offered now."),
    h("div", { class: "row" }, sel, countryOfCity(cmCity) ? countryTag(countryOfCity(cmCity)) : null,
      h("button", { onclick: setCity("reset") }, "Reset all in this city"),
      h("button", { class: "ghost", onclick: setCity("random") }, "Randomize all in this city")),
    h("div", { class: "cards wide" }, inCity.map(card)));
}

// ---------- Freight market ----------
const fm = { srcCity: null, src: null, dstCity: null, dst: null, cargo: null, opt: 0, urgency: 0, hours: 72, km: "", search: "", jobs: [] };

function syncJobs() {
  for (const k of [...pending.keys()]) if (k.startsWith("job:")) pending.delete(k);
  const used = {};
  for (const j of fm.jobs) {
    const slot = (used[j.company] = (used[j.company] ?? -1) + 1);
    pending.set(`job:${j.company}:${slot}`, { do: "set_job", company: j.company, slot, target: j.target, cargo: j.cargo, urgency: j.urgency, distance: j.km, hours: j.hours,
      variant: j.opt.variant, definition: j.opt.definition, units: j.opt.units, fill: j.opt.fill, truck: j.opt.truck, ferry_time: j.ferry_time, ferry_price: j.ferry_price });
  }
  refreshApply();
}

async function freightTab() {
  const m = await loadMarket();
  const slotted = m.companies.filter((c) => c.slots > 0);
  const srcCities = cityOptions(slotted), dstCities = cityOptions(m.companies);
  if (!srcCities.some((c) => c.city_id === fm.srcCity)) fm.srcCity = srcCities[0]?.city_id;
  const srcCos = slotted.filter((c) => c.city_id === fm.srcCity);
  if (!srcCos.some((c) => c.id === fm.src)) fm.src = srcCos[0]?.id;
  if (!dstCities.some((c) => c.city_id === fm.dstCity)) fm.dstCity = dstCities[0]?.city_id;
  const dstCos = m.companies.filter((c) => c.city_id === fm.dstCity);
  if (!dstCos.some((c) => c.id === fm.dst)) fm.dst = dstCos[0]?.id;
  const cargos = m.cargos.filter((c) => !fm.search || c.name.toLowerCase().includes(fm.search.toLowerCase()) || cargoNm(c.id, c.name).toLowerCase().includes(fm.search.toLowerCase()));
  if (!cargos.some((c) => c.id === fm.cargo)) { fm.cargo = cargos[0]?.id; fm.opt = 0; }
  const cargo = m.cargos.find((c) => c.id === fm.cargo);
  const src = m.companies.find((c) => c.id === fm.src), dst = m.companies.find((c) => c.id === fm.dst);
  const target = dst ? `${dst.key}.${dst.city_id}` : "";
  const known = src && m.distances.find((d) => d.from_city === src.city_id && d.to === target);

  const sameCo = src && src.id === dst?.id;
  const between = !known && !sameCo && src && dst ? cityPairKm(m, src.city_id, dst.city_id) : 0;
  const guess = !known && !between && src && dst ? estimateKm(`${src.key}.${src.city_id}`, target) : 0;
  const autoKm = known?.km || between || guess;

  const mk = (opts, value, onpick, cls) => { const s = h("select", { class: cls, onchange: () => onpick(s.value) }, opts); s.value = value ?? ""; return s; };
  const rerender = () => render();
  const kmInput = h("input", { type: "number", min: 1, max: 20000, value: fm.km !== "" ? fm.km : autoKm || "", placeholder: "km", oninput: () => { fm.km = kmInput.value === "" ? "" : +kmInput.value; } });
  const add = (job) => {
    const j = job || { company: src?.id, target, cargo: fm.cargo, opt: cargo?.options[fm.opt], urgency: fm.urgency, hours: fm.hours, km: +kmInput.value || autoKm || 0, ferry_time: known?.ferry_time || 0, ferry_price: known?.ferry_price || 0 };
    if (!j.company || !j.target || !j.opt) return toast("Choose a source, destination, cargo and trailer first", true);
    if (j.target === `${src?.key}.${src?.city_id}`) return toast("Choose a destination other than the source company", true);
    if (!(j.km > 0)) return toast("Enter the distance in km: it could not be worked out for this route", true);
    const have = fm.jobs.filter((x) => x.company === j.company).length;
    const comp = m.companies.find((c) => c.id === j.company);
    if (have >= comp.slots) return toast(t("{a} only has {b} offer slots", coName(comp), comp.slots), true);
    fm.jobs.push({ ...j, srcName: `${coName(comp)} (${cityNm(comp.city_id, comp.city)})`, dstName: dst ? `${coName(dst)} (${cityNm(dst.city_id, dst.city)})` : j.target, cargoName: cargoNm(j.cargo, m.cargos.find((c) => c.id === j.cargo)?.name || j.cargo) });
    syncJobs(); fm.km = ""; rerender();
  };
  const random = () => {
    const pool = m.distances.filter((d) => src && d.from_city === src.city_id);
    if (!src || !pool.length) return toast("No known routes from this source yet", true);
    const pick = (a) => a[Math.floor(Math.random() * a.length)];
    const d = pick(pool), c = pick(m.cargos), o = pick(c.options);
    const dco = m.companies.find((x) => `${x.key}.${x.city_id}` === d.to);
    if (!dco) return;
    add({ company: src.id, target: d.to, cargo: c.id, opt: o, urgency: Math.floor(Math.random() * 3), hours: fm.hours, km: d.km, ferry_time: d.ferry_time, ferry_price: d.ferry_price });
  };
  const optLabel = (o) => {
    // "trailer_def.scs.flatbed.single_3.flatbed_w" -> "Flatbed (single 3)"
    const parts = o.definition.replace("trailer_def.", "").split(".");
    const [owner, body, chain] = parts;
    const pretty = (s) => String(s || "").replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());
    const who = owner && owner !== "scs" ? ` · ${pretty(owner)}` : "";
    return `${pretty(body)}${chain ? ` (${chain.replace(/_/g, " ")})` : ""}${who} — ${o.units} ${tr(o.units > 1 ? "units" : "unit")}${o.seen > 1 ? ` · ${tr("seen")} ${o.seen}×` : ""}`;
  };

  const list = fm.jobs.length ? h("table", {},
    h("thead", {}, h("tr", {}, ...["From", "To", "Cargo", "Distance", "Urgency", "Expires", ""].map((t) => h("th", {}, t)))),
    h("tbody", {}, fm.jobs.map((j, i) => h("tr", {}, h("td", { class: "name" }, j.srcName), h("td", {}, j.dstName), h("td", {}, j.cargoName), h("td", {}, fmtDist(j.km)),
      h("td", {}, badge(URGENCY[j.urgency], "u" + j.urgency)), h("td", { class: "dim" }, j.hours + " h"),
      h("td", {}, h("button", { class: "x", title: "Remove", onclick: () => { fm.jobs.splice(i, 1); syncJobs(); rerender(); } }, "×")))))) : h("p", { class: "dim" }, "No jobs in the list yet.");

  const coStrip = (list, id) => { const c = list.find((x) => x.id === id); return c ? h("div", { class: "costrip" }, logoTile("company", c.key, coName(c), 26), h("b", {}, coName(c)), countryOfCity(c.city_id) ? countryTag(countryOfCity(c.city_id)) : null) : null; };
  return h("div", {},
    note("Add custom jobs to a company's offer list. Jobs fill the company's offer slots in order and replace what is there. Cargo and trailers come from offers that already exist in your save, so they are known to work."),
    h("div", { class: "fmgrid" },
      h("div", { class: "card" }, h("span", {}, "From (source)"),
        mk(srcCities.map((c) => h("option", { value: c.city_id }, cityLabel(c))), fm.srcCity, (v) => { fm.srcCity = v; fm.km = ""; rerender(); }),
        mk(srcCos.map((c) => h("option", { value: c.id }, `${coName(c)} · ${c.slots} ${tr("slots")}`)), fm.src, (v) => { fm.src = v; fm.km = ""; rerender(); }),
        coStrip(srcCos, fm.src)),
      h("div", { class: "card" }, h("span", {}, "To (destination)"),
        mk(dstCities.map((c) => h("option", { value: c.city_id }, cityLabel(c))), fm.dstCity, (v) => { fm.dstCity = v; fm.km = ""; rerender(); }),
        mk(dstCos.map((c) => h("option", { value: c.id }, coName(c))), fm.dst, (v) => { fm.dst = v; fm.km = ""; rerender(); }),
        coStrip(dstCos, fm.dst)),
      h("div", { class: "card" }, h("span", {}, "Cargo"),
        h("input", { type: "search", class: "search", placeholder: "Search cargo", value: fm.search, oninput: (e) => { fm.search = e.target.value; clearTimeout(fm.t); fm.t = setTimeout(rerender, 250); } }),
        mk(cargos.slice(0, 400).map((c) => h("option", { value: c.id }, cargoNm(c.id, c.name))), fm.cargo, (v) => { fm.cargo = v; fm.opt = 0; rerender(); }),
        cargo && mk(cargo.options.map((o, i) => h("option", { value: i }, optLabel(o))), fm.opt, (v) => { fm.opt = +v; })),
      h("div", { class: "card" }, h("span", {}, "Details"),
        h("label", { class: "inline" }, "Urgency ", mk(URGENCY.map((u, i) => h("option", { value: i }, u)), fm.urgency, (v) => { fm.urgency = +v; })),
        h("label", { class: "inline" }, "Expires in (hours) ", h("input", { type: "number", min: 1, max: 720, value: fm.hours, oninput: (e) => { fm.hours = +e.target.value || 72; } })),
        h("label", { class: "inline" }, "Distance (km) ", kmInput),
        h("small", { class: "dim" }, known ? tr(`Known route: ${known.km} km${known.ferry_time ? " by ferry" : ""}`) : between ? "From jobs between these two cities in your save." : guess ? "Estimated from the map, so only approximate. You can change it." : src && src.id === dst?.id ? "Choose a destination other than the source company." : "This route is not known and could not be estimated: enter the distance."))),
    h("div", { class: "row" },
      h("button", { onclick: () => add() }, "Add job to list"),
      h("button", { class: "ghost", onclick: random }, "Random job from this source"),
      h("button", { class: "ghost", onclick: () => { fm.jobs = []; syncJobs(); rerender(); } }, "Clear list"),
      h("span", { class: "dim" }, fm.jobs.length ? `${fm.jobs.length} job${fm.jobs.length > 1 ? "s" : ""} will be written when you save` : "")),
    list);
}
