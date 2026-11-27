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

function queue(key, action) {
  pending.set(key, action);
  const b = $("apply");
  b.disabled = false;
  b.textContent = `Save ${pending.size} change${pending.size > 1 ? "s" : ""}`;
}
function clearPending() {
  pending.clear();
  const b = $("apply");
  b.disabled = true;
  b.textContent = "No changes";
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

// ---- Trucks ----
const pct = (v) => Math.round(v * 100);
function bar(label, v, good) {
  const p = pct(v);
  const tone = good ? (p < 25 ? "bad" : p < 60 ? "mid" : "ok") : p > 50 ? "bad" : p > 20 ? "mid" : "ok";
  return h("div", { class: "bar" }, h("span", {}, label), h("i", {}, h("u", { class: tone, style: `width:${Math.min(100, p)}%` })), h("b", {}, p + "%"));
}

function trucksTab() {
  const v = cur.data.vehicles;
  if (!v.length) return h("p", { class: "dim" }, "No vehicles found in this save.");
  return h("div", {},
    h("div", { class: "row" },
      h("button", { onclick: () => { queue("repair_all", { do: "repair_all" }); toast("Repair everything queued"); } }, "Repair everything"),
      h("span", { class: "dim" }, `${v.length} vehicles`)
    ),
    h("div", { class: "cards wide" }, v.map(vehicleCard))
  );
}

function vehicleCard(x) {
  const plate = h("input", { value: x.plate, maxLength: 12, oninput: () => queue("plate:" + x.id, { do: "set_plate", id: x.id, text: plate.value }) });
  return h("div", { class: "card veh" },
    h("div", { class: "vhead" }, h("b", {}, x.kind === "truck" ? "Truck" : "Trailer"), x.current && h("span", { class: "tag" }, "current")),
    h("small", {}, fmt(x.odometer) + " km"),
    x.kind === "truck" && [bar("Engine wear", x.engine), bar("Transmission", x.transmission), bar("Cabin", x.cabin)],
    bar("Chassis wear", x.chassis),
    x.fuel != null && bar("Fuel", x.fuel, true),
    field("License plate", plate),
    h("div", { class: "row" },
      h("button", { class: "ghost", onclick: () => { queue("repair:" + x.id, { do: "repair", id: x.id }); toast("Repair queued"); } }, "Repair"),
      x.fuel != null && h("button", { class: "ghost", onclick: () => { queue("refuel:" + x.id, { do: "refuel", id: x.id }); toast("Refuel queued"); } }, "Fill tank")
    )
  );
}

// ---- Cities ----
let cityFilter = "";
async function citiesTab() {
  const list = await invoke("get_cities", { dir: cur.dir, game: cur.game });
  const state = (c) => {
    if (pending.has("cities_all")) return pending.get("cities_all").visited;
    const q = pending.get("city:" + c.id);
    return q ? q.visited : c.visited;
  };
  const count = h("b", {}, "");
  const body = h("tbody", {});
  const draw = () => {
    const f = cityFilter.toLowerCase();
    const shown = list.filter((c) => !f || c.name.toLowerCase().includes(f) || c.country.includes(f));
    count.textContent = `${list.filter(state).length} of ${list.length} visited`;
    body.replaceChildren(...shown.slice(0, 300).map((c) => h("tr", {},
      h("td", {}, h("input", { type: "checkbox", checked: state(c), class: "chk", onchange: (e) => queue("city:" + c.id, { do: "set_visited", ids: [c.id], visited: e.target.checked }) || (count.textContent = `${list.filter(state).length} of ${list.length} visited`) })),
      h("td", { class: "name" }, c.name), h("td", { class: "dim" }, c.country.replace(/_/g, " ")))));
    if (shown.length > 300) body.append(h("tr", {}, h("td"), h("td", { class: "dim" }, `…and ${shown.length - 300} more, refine the search`)));
  };
  const all = (v) => () => {
    for (const k of [...pending.keys()]) if (k.startsWith("city:")) pending.delete(k);
    queue("cities_all", { do: "set_visited_all", game: cur.game, visited: v });
    draw();
  };
  const search = h("input", { type: "search", placeholder: "Search city or country", class: "search", value: cityFilter, oninput: () => { cityFilter = search.value; draw(); } });
  draw();
  return h("div", {},
    h("div", { class: "row" }, search, h("button", { onclick: all(true) }, "Visit all"), h("button", { class: "ghost", onclick: all(false) }, "Clear all"), count),
    h("table", {}, body));
}

// ---- Garages / Drivers / Backups ----
function garagesTab() {
  const g = cur.data.garages;
  const rows = g.map((x) => {
    const bigger = SIZES.filter(([, , cap]) => cap > (CAP[x.status] ?? 0));
    const sel = h("select", { onchange: () => sel.value && queue("garage:" + x.id, { do: "upgrade_garage", id: x.id, status: +sel.value }) },
      h("option", { value: "" }, bigger.length ? "Upgrade to…" : "Max size"),
      bigger.map(([s, n]) => h("option", { value: s }, n)));
    sel.disabled = !bigger.length;
    return h("tr", {}, h("td", {}, x.city), h("td", {}, x.size), h("td", {}, sel));
  });
  return h("div", {},
    h("div", { class: "row" }, h("button", {
      onclick: () => { g.filter((x) => x.status !== 3).forEach((x) => queue("garage:" + x.id, { do: "upgrade_garage", id: x.id, status: 3 })); toast("All garages set to Large"); },
    }, "Upgrade all to Large"), h("span", { class: "dim" }, "Garages can only be made bigger.")),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "City"), h("th", {}, "Size"), h("th", {}, "Change"))), h("tbody", {}, rows))
  );
}

let drvPage = 0, drvFilter = "";
function driversTab() {
  const d = cur.data.drivers;
  if (!d.length) return h("p", { class: "dim" }, "You have no hired drivers.");
  const PER = 20;
  const body = h("tbody", {});
  const pager = h("span", { class: "dim" });
  const levels = (val, isAdr) => (isAdr ? [...val.toString(2)].filter((c) => c === "1").length : Math.min(6, val));
  const draw = () => {
    const f = drvFilter.toLowerCase();
    const list = d.filter((x) => !f || x.home.includes(f));
    const pages = Math.max(1, Math.ceil(list.length / PER));
    drvPage = Math.min(drvPage, pages - 1);
    pager.textContent = `${list.length} drivers · page ${drvPage + 1} of ${pages}`;
    body.replaceChildren(...list.slice(drvPage * PER, drvPage * PER + PER).map((x) => h("tr", {},
      h("td", { class: "name" }, x.home || "-"),
      ...x.skills.map(([key, val]) => {
        const isAdr = key === "adr";
        const queued = pending.get(`drv:${x.id}:${key}`);
        const cur = queued ? (isAdr ? [...queued.value.toString(2)].filter((c) => c === "1").length : queued.value) : levels(val, isAdr);
        const sel = h("select", { onchange: () => queue(`drv:${x.id}:${key}`, { do: "set_driver_skill", id: x.id, key, value: isAdr ? (1 << +sel.value) - 1 : +sel.value }) },
          [0, 1, 2, 3, 4, 5, 6].map((n) => h("option", { value: n, selected: n === cur }, n)));
        return h("td", {}, sel);
      }))));
  };
  const search = h("input", { type: "search", class: "search", placeholder: "Search by home city", value: drvFilter, oninput: () => { drvFilter = search.value; drvPage = 0; draw(); } });
  const step = (n) => () => { drvPage = Math.max(0, drvPage + n); draw(); };
  draw();
  return h("div", {},
    h("div", { class: "row" }, search,
      h("button", { onclick: () => { queue("drivers_max", { do: "max_all_drivers" }); toast("All drivers set to max skills"); } }, "Max all drivers"),
      h("button", { class: "ghost", onclick: step(-1) }, "‹"), h("button", { class: "ghost", onclick: step(1) }, "›"), pager),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Home"), ...Object.values(SKILLS).map((n) => h("th", { title: n }, n.split(" ")[0])))), body));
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
    cur.data = await invoke("apply_edits", { dir: cur.dir, actions: [...pending.values()] });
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
