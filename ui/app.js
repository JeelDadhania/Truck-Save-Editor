const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const SKILLS = {
  adr: "ADR (hazardous goods)", long_dist: "Long distance", heavy: "High value cargo",
  fragile: "Fragile cargo", urgent: "Just-in-time delivery", mechanical: "Ecodriving",
};
const SIZES = [["6", "Tiny", 1], ["2", "Small", 3], ["3", "Large", 5]]; // [status, name, capacity]
const CAP = { 0: 0, 6: 1, 2: 3, 3: 5 };

let cur = null; // { dir, game, data }
let tab = "profile";
const pending = new Map(); // key -> action

// ---------- tiny helpers ----------
function h(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) e[k] = v;
  }
  e.append(...kids.flat().filter((x) => x != null && x !== false));
  return e;
}
const fmt = (n) => Number(n).toLocaleString("en-US");
const ago = (sec) => {
  if (!sec) return "";
  const d = Math.max(0, Date.now() / 1000 - sec);
  const u = [[86400, "d"], [3600, "h"], [60, "m"]].find(([n]) => d >= n);
  return u ? `${Math.floor(d / u[0])}${u[1]} ago` : "just now";
};
const num = (el) => Math.max(0, Math.round(+el.value) || 0);

function toast(msg, err) {
  const t = $("toast");
  t.textContent = msg;
  t.className = "show" + (err ? " err" : "");
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.className = ""), 4000);
}

function refreshApply() {
  const b = $("apply");
  const n = [...pending.values()].flat().reduce((sum, a) => sum + (a.ids ? a.ids.length : 1), 0);
  b.disabled = !pending.size;
  b.textContent = n ? `Save ${n} change${n > 1 ? "s" : ""}` : "No changes";
}
function queue(key, action) {
  pending.set(key, action);
  refreshApply();
}
function unqueue(key) {
  pending.delete(key);
  refreshApply();
}
function clearPending() {
  pending.clear();
  cityEdits.clear();
  refreshApply();
}

function show(which) {
  for (const id of ["empty", "pview", "editor"]) $(id).hidden = id !== which;
}

// ---------- custom profile folders ----------
async function renderFolders() {
  const list = await invoke("get_folders");
  const game = h("select", {}, h("option", { value: "ETS2" }, "ETS2"), h("option", { value: "ATS" }, "ATS"));
  const add = async () => {
    const dir = await window.__TAURI__.dialog.open({ directory: true, title: "Choose a profiles folder (or one profile folder)" });
    if (!dir) return;
    try { await invoke("add_folder", { path: dir, game: game.value }); await scan(); } catch (e) { toast(String(e), true); }
  };
  $("folders").replaceChildren(
    h("h3", {}, "Custom folders"),
    ...list.map((f) => h("div", { class: "folder", title: f.path }, h("span", { class: "tag" }, f.game), h("code", {}, f.path),
      h("button", { class: "x", title: "Remove", onclick: async () => { await invoke("remove_folder", { path: f.path }); scan(); } }, "×"))),
    h("div", { class: "row tight" }, game, h("button", { class: "ghost", onclick: add }, "Add folder…"))
  );
}

// ---------- sidebar ----------
async function scan() {
  const list = $("profiles");
  list.replaceChildren();
  renderFolders();
  const profiles = await invoke("scan_profiles");
  if (!profiles.length) list.append(h("p", { class: "tag" }, "No profiles found"));
  for (const p of profiles) {
    list.append(
      h("div", { class: "profile" },
        h("button", { class: "phead", onclick: () => openProfile(p) }, p.name, h("span", { class: "tag" }, p.game), p.steam && h("span", { class: "tag", title: "Steam Cloud profile: turn off Steam Cloud for the game, or the cloud copy can overwrite your edits" }, "Steam"), p.custom && h("span", { class: "tag" }, "custom")),
        !p.saves.length && h("div", { class: "save" }, "No saves"),
        p.saves.map((s) => h("button", { class: "save", onclick: (e) => openSave(p, s, e.currentTarget) }, h("span", {}, s.name), h("small", {}, ago(s.modified))))
      )
    );
  }
}

async function openSave(p, s, btn) {
  if (pending.size && !confirm("Discard unsaved changes?")) return;
  try {
    const data = await invoke("load_save", { dir: s.dir });
    cur = { dir: s.dir, game: p.game, data };
    clearPending();
    document.querySelectorAll(".save.on").forEach((e) => e.classList.remove("on"));
    btn.classList.add("on");
    show("editor");
    $("crumb").textContent = `${p.game} · ${p.name}`;
    $("title").textContent = s.name;
    render();
  } catch (e) {
    if (String(e).startsWith("BSII") && confirm("This save uses the binary format, which the editor cannot read yet.\n\nSwitch the game to readable saves? Close the game first, then save once in the game and open the new save here.")) {
      try { await invoke("fix_save_format", { game: p.game }); toast("Done. Save again in the game, then rescan."); } catch (err) { toast(String(err), true); }
      return;
    }
    toast(String(e), true);
  }
}

// ---------- profile page ----------
async function openProfile(p) {
  if (pending.size && !confirm("Discard unsaved changes?")) return;
  clearPending();
  cur = null;
  document.querySelectorAll(".save.on").forEach((e) => e.classList.remove("on"));
  try {
    const info = await invoke("profile_info", { path: p.path });
    const name = h("input", { value: info.name, maxLength: 20 });
    const company = h("input", { value: info.company, maxLength: 20 });
    const cloneName = h("input", { placeholder: "New profile name", maxLength: 20 });
    const full = h("input", { type: "checkbox", class: "chk" });
    const run = (fn, ok) => async () => {
      try { await fn(); toast(ok); await scan(); show("empty"); } catch (e) { toast(String(e), true); }
    };
    $("pview").replaceChildren(
      h("span", { class: "dim" }, p.game + " profile"),
      h("h2", {}, info.name),
      h("p", { class: "dim" }, "Close the game before changing profiles. Rename and company edits keep a backup of profile.sii."),
      h("div", { class: "cards" },
        h("div", { class: "card" }, h("span", {}, "Profile name"), name,
          h("button", { onclick: run(() => invoke("rename_profile", { path: p.path, name: name.value }), "Profile renamed") }, "Rename")),
        h("div", { class: "card" }, h("span", {}, "Company name"), company,
          h("button", { onclick: run(() => invoke("set_company", { path: p.path, name: company.value }), "Company name saved") }, "Save")),
        h("div", { class: "card" }, h("span", {}, "Clone profile"), cloneName,
          h("label", { class: "inline" }, full, " Copy all saves (otherwise only the autosave)"),
          h("button", { onclick: run(() => invoke("clone_profile", { path: p.path, name: cloneName.value, full: full.checked }), "Profile cloned") }, "Clone"))
      )
    );
    show("pview");
  } catch (e) {
    toast(String(e), true);
  }
}

// ---------- tabs ----------
const TABS = { profile: "Profile", trucks: "Trucks & trailers", garages: "Garages", cities: "Cities", drivers: "Drivers", backups: "Backups" };

async function render() {
  $("tabs").replaceChildren(
    ...Object.entries(TABS).map(([k, label]) => h("button", { class: "tab" + (k === tab ? " on" : ""), onclick: () => { tab = k; render(); } }, label))
  );
  const panel = $("panel");
  panel.replaceChildren(await { profile: profileTab, trucks: trucksTab, garages: garagesTab, cities: citiesTab, drivers: driversTab, backups: backupsTab }[tab]());
}

function field(label, input, hint) {
  return h("label", { class: "card" }, h("span", {}, label), input, hint && h("small", {}, hint));
}

// ---- Profile ----
function profileTab() {
  const o = cur.data.overview;
  const preview = h("small", {}, fmt(o.money));
  const money = h("input", { type: "number", min: 0, step: 1000, value: o.money, oninput: () => { queue("money", { do: "set_money", value: num(money) }); preview.textContent = fmt(num(money)); } });
  const xp = h("input", { type: "number", min: 0, value: o.xp, oninput: () => queue("xp", { do: "set_xp", value: num(xp) }) });
  const loan = h("input", { type: "number", min: 0, step: 10000, value: o.loan_limit, oninput: () => queue("loan", { do: "set_loan_limit", value: num(loan) }) });
  const selects = [];
  const skillCards = o.skills.map(([key, val]) => {
    const isAdr = key === "adr";
    const level = isAdr ? [...val.toString(2)].filter((c) => c === "1").length : Math.min(6, val);
    const sel = h("select", {
      onchange: () => queue("skill:" + key, { do: "set_skill", key, value: isAdr ? (1 << +sel.value) - 1 : +sel.value }),
    }, [0, 1, 2, 3, 4, 5, 6].map((n) => h("option", { value: n, selected: n === level }, "Level " + n)));
    selects.push([key, sel]);
    return field(SKILLS[key], sel);
  });
  const maxAll = h("button", {
    class: "ghost",
    onclick: () => selects.forEach(([key, sel]) => { sel.value = 6; sel.dispatchEvent(new Event("change")); }),
  }, "Max all skills");
  return h("div", {},
    h("div", { class: "cards" },
      field("Money", money, preview),
      field("Experience points", xp),
      field("Loan limit", loan),
      h("div", { class: "card" }, h("span", {}, "Distance driven"), h("b", {}, fmt(o.total_distance) + " km"))
    ),
    h("h3", {}, "Skills", maxAll),
    h("div", { class: "cards" }, skillCards)
  );
}

// ---- shared bits ----
function seg(items, value, onpick) {
  return h("div", { class: "seg" }, items.map(([k, label]) => h("button", { class: "segb" + (k === value ? " on" : ""), onclick: () => onpick(k) }, label)));
}
const badge = (text, cls) => h("span", { class: "badge " + (cls || "") }, text);
const note = (text) => h("p", { class: "explain" }, text);

// ---- Trucks ----
const pct = (v) => Math.round(v * 100);
function bar(label, v, good) {
  const p = pct(v);
  const tone = good ? (p < 25 ? "bad" : p < 60 ? "mid" : "ok") : p > 50 ? "bad" : p > 20 ? "mid" : "ok";
  return h("div", { class: "bar" }, h("span", {}, label), h("i", {}, h("u", { class: tone, style: `width:${Math.min(100, p)}%` })), h("b", {}, p + "%"));
}

let vehView = "all", vehSort = "name";
const wearOf = (v) => Math.max(v.engine, v.transmission, v.cabin, v.chassis);

function trucksTab() {
  const all = cur.data.vehicles;
  if (!all.length) return h("p", { class: "dim" }, "No trucks or trailers found in this save.");
  const sorts = { name: (a, b) => a.name.localeCompare(b.name), wear: (a, b) => wearOf(b) - wearOf(a), odometer: (a, b) => b.odometer - a.odometer };
  const list = all.filter((v) => vehView === "all" || v.kind === vehView).sort(sorts[vehSort]);
  const count = (k) => all.filter((v) => k === "all" || v.kind === k).length;
  const sortSel = h("select", { onchange: () => { vehSort = sortSel.value; render(); } },
    [["name", "Sort: name"], ["wear", "Sort: most worn"], ["odometer", "Sort: most driven"]].map(([k, l]) => h("option", { value: k, selected: k === vehSort }, l)));
  return h("div", {},
    note("Your company's trucks and trailers. Each shows its model, where it is stored and who drives it."),
    h("div", { class: "row" },
      seg([["all", `All (${count("all")})`], ["truck", `Trucks (${count("truck")})`], ["trailer", `Trailers (${count("trailer")})`]], vehView, (k) => { vehView = k; render(); }),
      sortSel,
      h("button", { onclick: () => { queue("repair_all", { do: "repair_all" }); toast("Repair everything queued"); } }, "Repair everything")),
    h("div", { class: "cards wide" }, list.map(vehicleCard)));
}

function vehicleCard(x) {
  const plate = h("input", { value: x.plate, maxLength: 12, oninput: () => queue("plate:" + x.id, { do: "set_plate", id: x.id, text: plate.value }) });
  const fact = (k, v, dim) => h("div", { class: "fact" }, h("span", {}, k), h("b", { class: dim ? "dim" : "" }, v));
  return h("div", { class: "card veh" },
    h("div", { class: "vhead" },
      h("div", {}, h("b", { class: "vname" }, x.name), x.detail && h("small", { class: "block" }, x.detail)),
      badge(x.kind === "truck" ? "Truck" : "Trailer", x.kind)),
    h("div", { class: "facts" },
      fact("Stored in", x.garage ? x.garage + " garage" : "Not in a garage", !x.garage),
      fact("Driver", x.driver || "Nobody", !x.driver),
      fact("Driven", fmt(x.odometer) + " km")),
    x.kind === "truck" && [bar("Engine wear", x.engine), bar("Transmission", x.transmission), bar("Cabin", x.cabin)],
    bar(x.kind === "truck" ? "Chassis wear" : "Body wear", x.chassis),
    x.fuel != null && bar("Fuel", x.fuel, true),
    field("License plate", plate),
    h("div", { class: "row tight" },
      h("button", { class: "ghost", onclick: () => { queue("repair:" + x.id, { do: "repair", id: x.id }); toast("Repair queued"); } }, "Repair"),
      x.fuel != null && h("button", { class: "ghost", onclick: () => { queue("refuel:" + x.id, { do: "refuel", id: x.id }); toast("Refuel queued"); } }, "Fill tank")));
}

// ---- Cities ----
let cityView = "visited", cityFilter = "";
const cityEdits = new Map(); // city id -> wanted visited state (only differences from the save)

function syncCityEdits() {
  const yes = [], no = [];
  for (const [id, v] of cityEdits) (v ? yes : no).push(id);
  const actions = [];
  if (yes.length) actions.push({ do: "set_visited", ids: yes, visited: true });
  if (no.length) actions.push({ do: "set_visited", ids: no, visited: false });
  if (actions.length) queue("cities", actions); else unqueue("cities");
}

async function citiesTab() {
  const list = await invoke("get_cities", { dir: cur.dir, game: cur.game });
  const eff = (c) => (cityEdits.has(c.id) ? cityEdits.get(c.id) : c.visited);
  const setVisit = (c, v) => { if (v === c.visited) cityEdits.delete(c.id); else cityEdits.set(c.id, v); };
  const body = h("tbody", {});
  const info = h("span", { class: "dim" });
  const segBox = h("div", {});
  const shown = () => {
    const f = cityFilter.toLowerCase();
    return list.filter((c) => (cityView === "all" || (cityView === "visited") === c.visited)
      && (!f || c.name.toLowerCase().includes(f) || c.country.toLowerCase().includes(f) || c.code.toLowerCase() === f));
  };
  const draw = () => {
    const rows = shown();
    const nv = list.filter(eff).length;
    info.textContent = `${nv} visited of ${list.length} cities`;
    segBox.replaceChildren(seg([["visited", `Visited (${list.filter((c) => c.visited).length})`], ["new", `Not visited (${list.filter((c) => !c.visited).length})`], ["all", `All (${list.length})`]], cityView, (k) => { cityView = k; draw(); }));
    body.replaceChildren(...rows.slice(0, 250).map((c) => h("tr", {},
      h("td", {}, h("input", { type: "checkbox", class: "chk", checked: eff(c), onchange: (e) => { setVisit(c, e.target.checked); syncCityEdits(); draw(); } })),
      h("td", { class: "name" }, c.name),
      h("td", {}, c.code && badge(c.code)),
      h("td", { class: "dim" }, c.country),
      h("td", { class: "dim right" }, c.count > 1 ? "×" + c.count : ""))));
    if (rows.length > 250) body.append(h("tr", {}, h("td"), h("td", { class: "dim", colSpan: 4 }, `…and ${rows.length - 250} more. Use the search to narrow it down.`)));
    if (!rows.length) body.append(h("tr", {}, h("td"), h("td", { class: "dim", colSpan: 4 }, "No cities match.")));
  };
  const all = (v) => () => { shown().forEach((c) => setVisit(c, v)); syncCityEdits(); draw(); toast(v ? `Marked ${shown().length} cities as visited` : `Marked ${shown().length} cities as not visited`); };
  const search = h("input", { type: "search", class: "search", placeholder: "Search city, country or code (D, GB…)", value: cityFilter, oninput: () => { cityFilter = search.value; draw(); } });
  draw();
  return h("div", {},
    note("A ticked city counts as visited, which unlocks it on your map. The tool lists every city of the game, not only the ones you have been to."),
    h("div", { class: "row" }, segBox, search),
    h("div", { class: "row" }, h("button", { onclick: all(true) }, "Visit all shown"), h("button", { class: "ghost", onclick: all(false) }, "Unvisit all shown"), info),
    h("table", {}, body));
}

// ---- Garages ----
const GARAGE_SIZES = [[0, "Not owned"], [6, "Tiny"], [2, "Small"], [3, "Large"]];
let grgView = "owned", grgFilter = "";

function garagesTab() {
  const g = cur.data.garages;
  const status = (x) => (pending.has("garage:" + x.id) ? pending.get("garage:" + x.id).status : x.status);
  const body = h("tbody", {});
  const segBox = h("div", {});
  const draw = () => {
    const f = grgFilter.toLowerCase();
    const rows = g.filter((x) => (grgView === "all" || (grgView === "owned") === (x.status !== 0)) && (!f || x.city.toLowerCase().includes(f) || x.code.toLowerCase() === f));
    segBox.replaceChildren(seg([["owned", `Owned (${g.filter((x) => x.status).length})`], ["not", `Not owned (${g.filter((x) => !x.status).length})`], ["all", `All (${g.length})`]], grgView, (k) => { grgView = k; draw(); }));
    body.replaceChildren(...rows.map((x) => {
      const sel = h("select", { onchange: () => { const s = +sel.value; if (s === x.status) unqueue("garage:" + x.id); else queue("garage:" + x.id, { do: "set_garage_size", id: x.id, status: s }); draw(); } },
        GARAGE_SIZES.map(([s, n]) => h("option", { value: s, selected: s === status(x) }, n)));
      const changed = status(x) !== x.status;
      return h("tr", { class: changed ? "changed" : "" },
        h("td", { class: "name" }, x.city, x.hq && badge("HQ", "hq")),
        h("td", {}, x.code && badge(x.code)),
        h("td", { class: "dim" }, x.status ? `Trucks ${x.vehicles}/${x.capacity} · Drivers ${x.drivers}/${x.capacity} · Trailers ${x.trailers}` : "—"),
        h("td", {}, sel));
    }));
    if (!rows.length) body.append(h("tr", {}, h("td", { class: "dim", colSpan: 4 }, "No garages match.")));
  };
  const queueAll = (pick, to, msg) => () => { g.filter(pick).forEach((x) => queue("garage:" + x.id, { do: "set_garage_size", id: x.id, status: to })); toast(msg); draw(); };
  const search = h("input", { type: "search", class: "search", placeholder: "Search city or code", value: grgFilter, oninput: () => { grgFilter = search.value; draw(); } });
  draw();
  return h("div", {},
    note("Pick a size to buy, upgrade, downgrade or sell a garage. Making one smaller or selling it only works while the slots that would disappear are empty. The HQ cannot be sold."),
    h("div", { class: "row" }, segBox, search),
    h("div", { class: "row" },
      h("button", { onclick: queueAll((x) => !x.status, 3, "Buying every garage as Large") }, "Buy all missing (Large)"),
      h("button", { class: "ghost", onclick: queueAll((x) => x.status && x.capacity < 5, 3, "Upgrading every garage to Large") }, "Upgrade all to Large")),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "City"), h("th", {}, ""), h("th", {}, "Contents"), h("th", {}, "Size"))), body));
}

// ---- Drivers ----
let drvPage = 0, drvFilter = "", drvView = null;
function driversTab() {
  const d = cur.data.drivers;
  const hired = d.filter((x) => x.hired).length;
  if (drvView === null) drvView = hired ? "hired" : "pool";
  const PER = 20;
  const body = h("tbody", {});
  const pager = h("span", { class: "dim" });
  const segBox = h("div", {});
  const level = (val, isAdr) => (isAdr ? [...val.toString(2)].filter((c) => c === "1").length : Math.min(6, val));
  const draw = () => {
    const f = drvFilter.toLowerCase();
    const list = d.filter((x) => (drvView === "all" || (drvView === "hired") === x.hired) && (!f || x.name.toLowerCase().includes(f) || x.home.toLowerCase().includes(f)));
    const pages = Math.max(1, Math.ceil(list.length / PER));
    drvPage = Math.min(drvPage, pages - 1);
    pager.textContent = `${list.length} drivers · page ${drvPage + 1} of ${pages}`;
    segBox.replaceChildren(seg([["hired", `Hired (${hired})`], ["pool", `Can be hired (${d.length - hired})`], ["all", `All (${d.length})`]], drvView, (k) => { drvView = k; drvPage = 0; draw(); }));
    body.replaceChildren(...list.slice(drvPage * PER, drvPage * PER + PER).map((x) => h("tr", {},
      h("td", { class: "name" }, x.name, x.hired && badge("Hired", "hq")),
      h("td", { class: "dim" }, x.home || "—"),
      h("td", { class: "dim" }, x.truck || "—"),
      ...x.skills.map(([key, val]) => {
        const isAdr = key === "adr";
        const q = pending.get(`drv:${x.id}:${key}`);
        const shownLevel = q ? level(q.value, isAdr) : level(val, isAdr);
        const sel = h("select", { onchange: () => queue(`drv:${x.id}:${key}`, { do: "set_driver_skill", id: x.id, key, value: isAdr ? (1 << +sel.value) - 1 : +sel.value }) },
          [0, 1, 2, 3, 4, 5, 6].map((n) => h("option", { value: n, selected: n === shownLevel }, n)));
        return h("td", {}, sel);
      }))));
    if (!list.length) body.append(h("tr", {}, h("td", { class: "dim", colSpan: 9 }, hired || drvView !== "hired" ? "No drivers match." : "You have not hired any drivers yet.")));
  };
  const search = h("input", { type: "search", class: "search", placeholder: "Search name or home city", value: drvFilter, oninput: () => { drvFilter = search.value; drvPage = 0; draw(); } });
  const step = (n) => () => { drvPage = Math.max(0, drvPage + n); draw(); };
  draw();
  return h("div", {},
    note("Besides you, the game keeps a pool of drivers that can be hired. You can change the skills of hired drivers and of drivers in the pool. Your own skills are on the Profile tab."),
    h("div", { class: "row" }, segBox, search),
    h("div", { class: "row" },
      h("button", { onclick: () => { queue("drivers_max", { do: "max_all_drivers" }); toast("All drivers set to max skills"); } }, "Max all drivers"),
      h("button", { class: "ghost", onclick: step(-1) }, "‹"), h("button", { class: "ghost", onclick: step(1) }, "›"), pager),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Name"), h("th", {}, "Home"), h("th", {}, "Truck"), ...Object.values(SKILLS).map((n) => h("th", { title: n }, n.split(" ")[0])))), body));
}

async function backupsTab() {
  const list = await invoke("list_backups", { dir: cur.dir });
  if (!list.length) return h("p", { class: "dim" }, "No backups yet. One is made automatically each time you save.");
  return h("table", {}, h("tbody", {}, list.map((n) => {
    const ts = +n.split("-").pop();
    return h("tr", {}, h("td", {}, new Date(ts > 1e12 ? ts : ts * 1000).toLocaleString()),
      h("td", {}, h("button", { class: "ghost", onclick: async () => {
        if (!confirm("Restore this backup? Your current save is kept as a new backup.")) return;
        try {
          await invoke("restore_backup", { dir: cur.dir, name: n });
          cur.data = await invoke("load_save", { dir: cur.dir });
          clearPending(); toast("Backup restored"); render();
        } catch (e) { toast(String(e), true); }
      } }, "Restore")));
  })));
}

// ---------- save ----------
$("apply").onclick = async () => {
  if (!cur || !pending.size) return;
  try {
    cur.data = await invoke("apply_edits", { dir: cur.dir, actions: [...pending.values()].flat() });
    clearPending();
    toast("Saved. A backup was kept next to the save.");
    render();
  } catch (e) {
    toast(String(e), true);
  }
};

$("rescan").onclick = scan;
scan();

// ---------- updates (real app only) ----------
if (!window.__TAURI__.mock) {
  window.__TAURI__.app?.getVersion().then((v) => ($("ver").textContent = "v" + v));
  invoke("check_update").then((v) => {
    if (!v) return;
    const b = $("update");
    b.hidden = false;
    b.textContent = `Update to ${v}`;
    b.onclick = async () => {
      b.disabled = true;
      b.textContent = "Installing…";
      try { await invoke("install_update"); } catch (e) { toast(String(e), true); b.disabled = false; b.textContent = `Update to ${v}`; }
    };
  }).catch(() => {}); // offline, or no release published yet
}
