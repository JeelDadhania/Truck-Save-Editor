const rawInvoke = window.__TAURI__.core.invoke;
const logEvent = (level, msg) => rawInvoke("log_event", { level, msg: String(msg) }).catch(() => {});
// every failed backend call goes to the log file, then still reaches the screen as before
const invoke = (cmd, args) => rawInvoke(cmd, args).catch((e) => { if (cmd !== "log_event") logEvent("error", `${cmd}: ${e}`); throw e; });
addEventListener("error", (e) => logEvent("error", `page error: ${e.message} at ${e.filename}:${e.lineno}`));
addEventListener("unhandledrejection", (e) => logEvent("error", `unhandled: ${e.reason}`));
const $ = (id) => document.getElementById(id);

const SKILLS = {
  adr: "ADR (hazardous goods)", long_dist: "Long distance", heavy: "High value cargo",
  fragile: "Fragile cargo", urgent: "Just-in-time delivery", mechanical: "Ecodriving",
};
const SIZES = [["6", "Tiny", 1], ["2", "Small", 3], ["3", "Large", 5]]; // [status, name, capacity]
const CAP = { 0: 0, 6: 1, 2: 3, 3: 5 };

let profilesCache = [];
let cur = null; // { dir, game, data }
let tab = "profile";
const pending = new Map(); // key -> action

// ---------- tiny helpers ----------
function h(tag, props, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) e[k] = k === "placeholder" || k === "title" || k === "alt" ? tr(v) : v;
  }
  e.append(...kids.flat().filter((x) => x != null && x !== false).map((x) => (typeof x === "string" ? tr(x) : x)));
  return e;
}
const fmt = (n) => Number(n).toLocaleString(I18N.locale || "en-US");
const ago = (sec) => {
  if (!sec) return "";
  const d = Math.max(0, Date.now() / 1000 - sec);
  const u = [[30 * 86400, "mo"], [86400, "d"], [3600, "h"], [60, "min"]].find(([n]) => d >= n);
  return u ? `${Math.floor(d / u[0])} ${u[1]} ago` : "just now";
};
const num = (el) => Math.max(0, Math.round(+el.value) || 0);

function toast(msg, err) {
  const t = $("toast");
  t.textContent = tr(msg);
  t.className = "show" + (err ? " err" : "");
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.className = ""), 4000);
}

let onPending = null; // a tab can set this to refresh its own buttons when the queue changes
function refreshApply() {
  const b = $("apply");
  if (onPending) onPending();
  const n = [...pending.values()].flat().reduce((sum, a) => sum + (a.ids ? a.ids.length : 1), 0);
  b.disabled = !pending.size;
  b.textContent = tr(n ? `Save ${n} change${n > 1 ? "s" : ""}` : "No changes");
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
  pendingXp = null;
  if (typeof fm !== "undefined") fm.jobs = [];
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
    h("div", { class: "sidehead" }, h("h3", {}, "Custom folders"), h("button", { class: "ghost small", onclick: () => scan() }, ic("refresh", 13), "Rescan")),
    ...list.map((f) => h("div", { class: "folder", title: f.path }, gameIcon(f.game), h("code", {}, f.path),
      h("button", { class: "x", title: "Remove", onclick: async () => { await invoke("remove_folder", { path: f.path }); scan(); } }, "×"))),
    h("div", { class: "row tight" }, game, h("button", { class: "ghost small", onclick: add }, ic("plus", 13), "Add folder…"))
  );
}

// ---------- sidebar ----------
let selPath = null;
const profileLabel = (p) => h("span", { class: "plabel" }, h("b", { class: "pname" }, p.name), gameIcon(p.game),
  p.steam && h("span", { title: "Steam Cloud profile: turn off Steam Cloud for the game, or the cloud copy can overwrite your edits" }, steamIcon()),
  p.custom && h("span", { class: "tag" }, "custom"));

// A readable name for a save: the name the player gave it in the game, else a clear name for the folder
const saveTitle = (s) => {
  if (s.title) return s.title;
  const n = s.name;
  if (n === "autosave") return tr("Autosave");
  const m = n.match(/^autosave_(drive|job)(?:_(\d+))?$/);
  if (m) return `${tr("Autosave")} · ${tr(m[1] === "drive" ? "driving" : "job")}${m[2] ? " " + m[2] : ""}`;
  if (n === "quicksave") return tr("Quick save");
  return /^\d+$/.test(n) ? `${tr("Save")} ${n}` : n;
};
// Date and time of a save in the user's own language and time zone; "full" adds seconds, the zone name and its region
const tzRegion = () => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || ""; } catch { return ""; } };
function fmtWhen(sec, full = false) {
  if (!sec) return "";
  try {
    const f = new Intl.DateTimeFormat(I18N.locale || undefined, full
      ? { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit", second: "2-digit", timeZoneName: "short" }
      : { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
    const text = f.format(new Date(sec * 1000));
    return full && tzRegion() ? `${text} (${tzRegion().replace(/_/g, " ")})` : text;
  } catch { return ""; }
}
const showAutosaves = () => localStorage.getItem("tse-show-autosaves") !== "0";
// the "Show autosaves" checkbox, with how many there are
function autoToggle(p) {
  const n = p.saves.filter((s) => s.kind === "autosave").length;
  if (!n) return null;
  const box = h("input", { type: "checkbox", class: "chk", checked: showAutosaves(), onchange: () => { localStorage.setItem("tse-show-autosaves", box.checked ? "1" : "0"); renderProfiles(); } });
  return h("label", { class: "inline autosw" }, box, ` ${tr("Show autosaves")} (${n})`);
}
function saveRows(p) {
  const rows = p.saves.filter((s) => s.kind !== "autosave" || showAutosaves() || (cur && cur.dir === s.dir));
  return rows.map((s) => {
    const when = s.saved_at || s.modified;
    const sub = fmtWhen(when);
    const money = s.money != null && typeof fmtMoney === "function" ? ` · ${fmtMoney(s.money)}` : "";
    return h("button", { class: "save" + (cur && cur.dir === s.dir ? " on" : ""), title: `${tr("Saved in the game")}: ${fmtWhen(when, true)}${s.modified && Math.abs(s.modified - when) > 120 ? `\n${tr("File last changed")}: ${fmtWhen(s.modified, true)}` : ""}\n${tr("Folder")}: ${s.name}${money}${s.xp != null ? " · XP " + fmt(s.xp) : ""}`, onclick: (e) => openSave(p, s, e.currentTarget) },
      h("span", { class: "savename" }, saveTitle(s)),
      h("small", { class: "saveago" }, ago(when)),
      sub && h("small", { class: "savesub" }, sub));
  });
}

function renderProfiles() {
  const list = $("profiles");
  const profiles = profilesCache;
  if (!profiles.length) return list.replaceChildren(h("p", { class: "dim" }, "No profiles found"));
  const sel = profiles.find((p) => p.path === selPath) || profiles.find((p) => p.saves.length) || profiles[0];
  selPath = sel.path;
  const menu = h("div", { class: "pmenu", hidden: true },
    profiles.map((p) => h("button", { class: "pitem" + (p === sel ? " on" : ""), onclick: () => { selPath = p.path; renderProfiles(); } }, profileLabel(p), h("small", {}, `${p.saves.length} ${tr("saves")}`))));
  const pick = h("button", { class: "pick", onclick: (e) => { e.stopPropagation(); menu.hidden = !menu.hidden; } }, profileLabel(sel), h("span", { class: "chev" }, "▾"));
  list.replaceChildren(...[
    h("div", { class: "sidehead" }, h("h3", {}, "Profile"), h("button", { class: "ghost small", onclick: () => openProfile(sel) }, "Profile settings")),
    h("div", { class: "pickwrap" }, pick, menu),
    h("div", { class: "sidehead" }, h("h3", {}, "Saves"), h("small", {}, String(sel.saves.length))),
    autoToggle(sel),
    !sel.saves.length && h("div", { class: "nosaves" }, "No saves"),
saveRows(sel)].flat().filter(Boolean));
}

addEventListener("load", () => { if (profilesCache.length) renderProfiles(); }); // money needs the settings script, which loads after this one

async function scan() {
  renderFolders();
  profilesCache = await invoke("scan_profiles");
  renderProfiles();
}

async function openSave(p, s, btn) {
  if (pending.size && !confirm(tr("Discard unsaved changes?"))) return;
  try {
    const data = await invoke("load_save", { dir: s.dir });
    invoke("warm_map", { game: p.game }).catch(() => {});
    cur = { dir: s.dir, game: p.game, profile: p, data };
    marketCache = null;
    clearPending();
    document.querySelectorAll(".save.on").forEach((e) => e.classList.remove("on"));
    btn.classList.add("on");
    show("editor");
    $("crumb").textContent = `${p.game} · ${p.name} · ${fmtWhen(s.saved_at || s.modified, true)}`;
    $("title").textContent = saveTitle(s);
    render();
  } catch (e) {
    if (String(e).startsWith("BSII") && confirm(tr("This save uses the binary format, which the editor cannot read yet.\n\nSwitch the game to readable saves? Close the game first, then save once in the game and open the new save here."))) {
      try { await invoke("fix_save_format", { game: p.game }); toast("Done. Save again in the game, then rescan."); } catch (err) { toast(String(err), true); }
      return;
    }
    toast(String(e), true);
  }
}

// ---------- profile page ----------
async function openProfile(p) {
  if (pending.size && !confirm(tr("Discard unsaved changes?"))) return;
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
      h("span", { class: "dim" }, p.game + " " + tr("profile")),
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
      ),
      h("div", { class: "cards" }, await settingsCard(p))
    );
    show("pview");
  } catch (e) {
    toast(String(e), true);
  }
}

// ---------- coaches ----------
const COACH_SKILL_NAMES = { long_duty: "Longer duties", tight_schedule: "Demanding timetables", satisfaction_decrease: "Premium service", low_acceleration: "Cushioned journey", satisfaction_increase: "Passenger favourite", ecodriving: "Ecodriving" };

function coachTab() {
  const c = cur.data.coach;
  if (!c) return h("p", { class: "dim" }, "This save has no coach career. Coaches came with a newer version of the game.");
  const draw = () => render();
  const queued = (key) => pending.get(key)?.value;
  const number = (key, action, base, disabled) => {
    const input = h("input", { type: "number", min: 0, value: queued(key) ?? base, disabled, oninput: () => {
      if (input.value === "" || +input.value === base) unqueue(key); else queue(key, { do: action, value: Math.max(0, Math.round(+input.value)) });
    } });
    return input;
  };
  const toggle = (key, label, doneLabel, done) => {
    const on = pending.has(key);
    return h("button", { class: on ? "ghost" : "", disabled: !on && done, title: !on && done ? doneLabel : "", onclick: () => { if (on) unqueue(key); else queue(key, { do: key }); draw(); } }, on ? "Undo" : label);
  };
  const level = (k, base) => queued("coach_skill:" + k) ?? base;
  const setLevel = (k, base, v) => { if (v === base) unqueue("coach_skill:" + k); else queue("coach_skill:" + k, { do: "set_coach_skill", key: k, value: v }); };
  const skills = c.skills.map(([k, base]) => h("div", { class: "coachskill" }, h("span", {}, COACH_SKILL_NAMES[k] || k),
    h("div", { class: "seg" }, [0, 1, 2, 3].map((v) => h("button", { class: "segb" + (level(k, base) === v ? " on" : ""), onclick: () => { setLevel(k, base, v); draw(); } }, String(v))))));
  const passengers = c.services.reduce((n, s) => n + s.passengers, 0);
  const happy = c.services.length ? c.services.reduce((n, s) => n + s.satisfaction, 0) / c.services.length : 0;
  const fact = (k, v) => h("div", { class: "fact" }, h("span", {}, k), h("b", {}, v));
  const city = (id) => (id ? cityNm(id, id.replace(/_/g, " ").replace(/^\w/, (ch) => ch.toUpperCase())) : "?");

  return h("div", {},
    note("Your coach driving career. Nothing changes until you press Save changes. New and not yet checked in the game, so try it on a copy of your save."),
    h("div", { class: "cards wide" },
      h("div", { class: "card" }, h("span", {}, "Coach experience"), number("coach_xp", "set_coach_xp", c.experience), h("small", { class: "dim" }, "Experience points of the coach career, separate from your truck driver.")),
      h("div", { class: "card" }, h("span", {}, "Coach skills"), skills,
        h("div", { class: "row tight" }, h("button", { class: "ghost", disabled: c.skills.every(([k, b]) => level(k, b) === 3), onclick: () => { c.skills.forEach(([k, b]) => setLevel(k, b, 3)); draw(); } }, "Max all"))),
      h("div", { class: "card" }, h("span", {}, "Services"),
        fact("Services driven", fmt(c.services.length)), fact("Average satisfaction", c.services.length ? pct(happy) + "%" : "—"),
        fact("Bus stops found", `${pending.has("discover_bus_stops") ? c.stops_total : c.stops_found} / ${c.stops_total}`),
        h("label", { class: "inline" }, "Passengers carried ", number("coach_passengers", "set_coach_passengers", passengers, !c.services.length)),
        h("label", { class: "inline" }, "Coach distance (km) ", number("coach_distance", "set_coach_distance", c.distance_km)),
        h("div", { class: "row tight" },
          toggle("discover_bus_stops", "Discover all bus stops", "Every bus stop is already found", c.stops_found >= c.stops_total),
          toggle("perfect_coach_satisfaction", "Make every passenger happy", "No service to improve", c.services.every((s) => s.satisfaction >= 1))))),
    h("h3", {}, ic("route", 15), "New coach job"),
    note("Make your own coach job: choose where it starts and the stops in order. A job can have up to 10 stops."),
    coachJobMaker(),
    h("h3", {}, ic("route", 15), "Service log", h("small", { class: "count" }, String(c.services.length))),
    c.services.length ? h("table", {},
      h("thead", {}, h("tr", {}, ...["From", "To", "Passengers", "Satisfaction", "Distance", "Pay", "XP"].map((x) => h("th", {}, x)))),
      h("tbody", {}, c.services.slice(0, 200).map((s) => h("tr", {}, h("td", { class: "name" }, city(s.from_city)), h("td", {}, city(s.to_city)), h("td", {}, fmt(s.passengers)),
        h("td", {}, pct(pending.has("perfect_coach_satisfaction") ? 1 : s.satisfaction) + "%"), h("td", {}, fmtDist(s.km)), h("td", {}, fmt(s.reward)), h("td", {}, fmt(s.xp)))))) : h("p", { class: "dim" }, "No coach service driven yet."));
}

// Coach job maker: pick the stops in order, like building a truck job
const COACH_MAX_STOPS = 10; // with the start; longer jobs can crash the game
const cj = { dir: "", start: "", stops: [], tourist: false, departure: "08:00", hours: 72, jobs: [] };

function coachJobMaker() {
  const box = h("div", {}, h("p", { class: "dim loading" }, "Reading the bus stops…"));
  const dir = cur.dir;
  if (cj.dir !== dir) Object.assign(cj, { dir, start: "", stops: [], jobs: [] });
  invoke("coach_stops", { dir }).then((all) => { if (cur && cur.dir === dir) drawCoachJobs(box, all); })
    .catch((e) => box.replaceChildren(h("p", { class: "explain warn" }, String(e))));
  return box;
}

function drawCoachJobs(box, all) {
  const cityName = (id) => cityNm(id, id.replace(/_/g, " ").replace(/^\w/, (ch) => ch.toUpperCase()));
  const byName = (a, b) => cityName(a).localeCompare(cityName(b));
  const starts = all.filter((s) => s.offers > 0);
  if (!starts.length) return box.replaceChildren(h("p", { class: "explain warn" }, "This save has no coach job offers yet. Open coach jobs in the game once, save, then come back."));
  // jobs queued earlier were dropped by Save or Undo
  cj.jobs = cj.jobs.filter((j) => pending.has(j.key));
  if (!starts.some((s) => s.city === cj.start)) cj.start = starts.map((s) => s.city).sort(byName)[0];
  const route = [cj.start, ...cj.stops];
  const full = route.length >= COACH_MAX_STOPS;
  const draw = () => drawCoachJobs(box, all);
  const select = (values, value, onpick, first) => {
    const s = h("select", { onchange: () => onpick(s.value) }, first ? h("option", { value: "" }, first) : null, values.map((c) => h("option", { value: c }, cityName(c))));
    s.value = value;
    return s;
  };
  const startSel = select(starts.map((s) => s.city).sort(byName), cj.start, (v) => { cj.start = v; cj.stops = cj.stops.filter((c) => c !== v); draw(); });
  const addSel = select(all.map((s) => s.city).filter((c) => !route.includes(c)).sort(byName), "", (v) => { if (v && !full) { cj.stops.push(v); draw(); } }, full ? "10 stops is the most a job can have" : "Add the next stop…");
  addSel.disabled = full;
  const time = h("input", { type: "time", value: cj.departure, oninput: () => (cj.departure = time.value || "08:00") });
  const hours = h("input", { type: "number", min: 1, max: 720, value: cj.hours, oninput: () => (cj.hours = Math.min(720, Math.max(1, +hours.value || 72))) });
  const kind = h("div", { class: "seg" }, [[false, "Regular"], [true, "Tourist"]].map(([v, label]) => h("button", { class: "segb" + (cj.tourist === v ? " on" : ""), onclick: () => { cj.tourist = v; draw(); } }, label)));

  const legsBox = h("div", {});
  let legs = null;
  const add = h("button", { disabled: true, onclick: () => {
    const offers = starts.find((s) => s.city === cj.start).offers;
    const slot = cj.jobs.filter((j) => j.start === cj.start).length;
    if (slot >= offers) return toast(t("{a} only has {b} offer slots", cityName(cj.start), offers), true);
    const [hh, mm] = cj.departure.split(":").map(Number), key = `coachjob:${cj.start}:${slot}`;
    queue(key, { do: "set_coach_job", start: cj.start, slot, tourist: cj.tourist, departure: hh * 60 + mm, hours: cj.hours, legs });
    cj.jobs.push({ key, start: cj.start, stops: [...route], km: legs.reduce((n, l) => n + l.km, 0), tourist: cj.tourist, departure: cj.departure });
    cj.stops = [];
    toast("Will be written when you save");
    draw();
  } }, "Add job to list");

  const stopRow = (city, i, leg) => h("li", {},
    h("b", {}, cityName(city)),
    h("small", { class: "dim" }, i === 0 ? "start" : leg ? `${fmtDist(leg.km)} · ${hm(leg.minutes)}${leg.estimated ? " · estimated" : ""}` : "…"),
    i === 0 ? null : h("button", { class: "x", title: "Remove", onclick: () => { cj.stops.splice(i - 1, 1); draw(); } }, "×"));
  const showRoute = () => legsBox.replaceChildren(h("ol", { class: "coachroute" }, route.map((c, i) => stopRow(c, i, legs && legs[i - 1]))),
    h("p", { class: "dim" }, `${route.length} / ${COACH_MAX_STOPS} stops` + (legs ? ` · ${fmtDist(legs.reduce((n, l) => n + l.km, 0))}` : "")));
  showRoute();
  if (route.length > 1) {
    const dir = cur.dir;
    invoke("coach_route", { dir, game: cur.game, stops: route }).then((got) => {
      if (!cur || cur.dir !== dir || !legsBox.isConnected) return;
      legs = got; add.disabled = false; showRoute();
    }).catch((e) => legsBox.append(h("p", { class: "explain warn" }, String(e))));
  }

  const list = cj.jobs.length ? h("table", {},
    h("thead", {}, h("tr", {}, ...["Route", "Stops", "Distance", "Departs", "Type", ""].map((x) => h("th", {}, x)))),
    h("tbody", {}, cj.jobs.map((j) => h("tr", {}, h("td", { class: "name" }, j.stops.map(cityName).join(" → ")), h("td", {}, String(j.stops.length)), h("td", {}, fmtDist(j.km)),
      h("td", {}, j.departure), h("td", {}, j.tourist ? "Tourist" : "Regular"),
      h("td", {}, h("button", { class: "x", title: "Remove", onclick: () => {
        // the other jobs of that stop move up, so slots stay 0, 1, 2…
        const same = cj.jobs.filter((x) => x.start === j.start);
        const actions = same.map((x) => pending.get(x.key));
        same.forEach((x) => unqueue(x.key));
        cj.jobs = cj.jobs.filter((x) => x !== j);
        same.map((x, i) => [x, actions[i]]).filter(([x]) => x !== j).forEach(([x, action], slot) => {
          x.key = `coachjob:${x.start}:${slot}`;
          queue(x.key, { ...action, slot });
        });
        draw();
      } }, "×")))))) : h("p", { class: "dim" }, "No jobs in the list yet.");

  box.replaceChildren(
    h("div", { class: "cards wide" },
      h("div", { class: "card" }, h("span", {}, "Start"), startSel, h("span", {}, "Next stops"), addSel, legsBox),
      h("div", { class: "card" }, h("span", {}, "Details"), kind,
        h("label", { class: "inline" }, "Departs at ", time),
        h("label", { class: "inline" }, "Expires in (hours) ", hours),
        h("small", { class: "dim" }, "The job replaces one of the offers at the start stop. In the game, open coach jobs at that city."),
        h("div", { class: "row tight" }, add, h("button", { class: "ghost", disabled: !cj.stops.length, onclick: () => { cj.stops = []; draw(); } }, "Clear stops")))),
    list);
}

// ---------- tabs ----------
const TAB_IC = { profile: "user", trucks: "truck", coaches: "bus", garages: "garage", cities: "pin", teleport: "flag", drivers: "people", cargo: "box", freight: "route", backups: "backup" };
const TABS = { profile: "Profile", trucks: "Vehicles", coaches: "Coaches", garages: "Garages", cities: "Cities", teleport: "Teleport", drivers: "Drivers", cargo: "Cargo market", freight: "Freight market", backups: "Backups" };

async function render() {
  onPending = null;
  $("tabs").replaceChildren(
    ...Object.entries(TABS).map(([k, label]) => h("button", { class: "tab" + (k === tab ? " on" : ""), onclick: () => { tab = k; render(); } }, ic(TAB_IC[k], 15), label, (k === "backups" || k === "teleport" || k === "coaches") && newTag()))
  );
  const panel = $("panel");
  panel.replaceChildren(await { profile: profileTab, trucks: trucksTab, coaches: coachTab, garages: garagesTab, cities: citiesTab, teleport: teleportTab, drivers: driversTab, cargo: cargoTab, freight: freightTab, backups: backupsTab }[tab]());
}

function field(label, input, hint) {
  return h("label", { class: "card" }, h("span", {}, label), input, hint && h("small", {}, hint));
}

// ---- Profile ----
const newTag = () => h("span", { class: "newtag" }, "NEW");
let pendingXp = null;

async function profileTab() {
  const o = cur.data.overview;
  const steps = o.level_steps;
  const xpNow = () => (pendingXp !== null ? pendingXp : o.xp);

  // --- company card: photo, name, money, HQ, loan ---
  const avatar = h("div", { class: "avatar" });
  avatar.innerHTML = AVATAR_PLACEHOLDER;
  invoke("get_avatar", { path: cur.profile.path }).then((url) => { if (url) { avatar.innerHTML = ""; avatar.append(h("img", { src: url, alt: "Profile photo" })); } });
  const file = h("input", { type: "file", accept: "image/*", hidden: true, onchange: async () => {
    const f = file.files[0]; if (!f) return;
    try {
      const bmp = await createImageBitmap(f);
      const c = document.createElement("canvas"); c.width = c.height = 128;
      const side = Math.min(bmp.width, bmp.height);
      c.getContext("2d").drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, 128, 128);
      const b64 = c.toDataURL("image/png").split(",")[1];
      await invoke("set_avatar", { path: cur.profile.path, pngBase64: b64 });
      avatar.innerHTML = ""; avatar.append(h("img", { src: c.toDataURL("image/png"), alt: "Profile photo" }));
      toast("Profile photo saved");
    } catch (e) { toast(String(e), true); }
  } });
  const info = await invoke("profile_info", { path: cur.profile.path }).catch(() => ({ company: "" }));
  const company = h("input", { value: info.company, maxLength: 20 });
  const preview = h("small", {}, fmtMoney(o.money));
  const money = h("input", { type: "number", min: 0, step: 1000, value: o.money, oninput: () => { queue("money", { do: "set_money", value: num(money) }); preview.textContent = fmtMoney(num(money)); } });
  const owned = cur.data.garages.filter((g) => g.status);
  const hqSel = h("select", { onchange: () => queue("hq", { do: "set_hq", city: hqSel.value }) },
    owned.map((g) => h("option", { value: g.id.split(".").pop(), selected: g.id.split(".").pop() === o.hq_city }, cityNm(g.id.split(".").pop(), g.city))));
  const loan = h("input", { type: "number", min: 0, step: 10000, value: o.loan_limit, oninput: () => queue("loan", { do: "set_loan_limit", value: num(loan) }) });
  const stat = (icon, label, control, hint) => h("label", { class: "stat" }, h("span", { class: "statlabel" }, ic(icon, 14), label), control, hint && h("small", {}, hint));
  const companyCard = h("div", { class: "banner" },
    h("div", { class: "avwrap" }, avatar, file, h("button", { class: "ghost small", onclick: () => file.click() }, ic("plus", 13), "Change photo ", newTag())),
    h("div", { class: "bmain" },
      h("div", { class: "bname" },
        h("span", { class: "dlabel" }, "Company name"),
        h("div", { class: "bnamerow" }, company,
          h("button", { class: "small", onclick: async () => { try { await invoke("set_company", { path: cur.profile.path, name: company.value }); toast("Company name saved"); } catch (e) { toast(String(e), true); } } }, ic("save", 13), "Save name")),
        h("span", { class: "bsub" }, gameIcon(cur.game), " ", cur.profile.name)),
      h("div", { class: "stats" },
        stat("star", "Account money", money, preview),
        stat("pin", "HQ city", hqSel, "Only cities where you own a garage"),
        stat("backup", "Loan limit", loan))));

  // --- level hero ---
  const hero = h("div", { class: "hero" });
  const xpInput = h("input", { type: "number", min: 0, value: xpNow(), oninput: () => setXp(num(xpInput), false) });
  xpInput.className = "xpin";
  const setXp = (xp, syncInput = true) => {
    pendingXp = Math.max(0, Math.round(xp));
    queue("xp", { do: "set_xp", value: pendingXp });
    if (syncInput) xpInput.value = pendingXp;
    drawHero();
  };
  const lvlBtn = (label, to) => { const target = xpTopOf(steps, Math.max(0, Math.min(150, to()))); return h("button", { class: "ghost", disabled: target === xpNow(), title: target === xpNow() ? "Already there" : "", onclick: () => setXp(target) }, label); };
  function drawHero() {
    const xp = xpNow(), l = levelOf(steps, xp), [, name, color] = levelTitle(l);
    const a = xpStart(steps, l), b = a + stepOf(steps, l);
    hero.replaceChildren(
      h("div", { class: "lvl", style: `color:${color}` }, String(l)),
      h("div", { class: "lvlmain" },
        h("div", { class: "lvlname", style: `color:${color}` }, name),
        h("div", { class: "lvlbar" }, h("i", { style: `width:${Math.min(100, ((xp - a) / (b - a)) * 100)}%;background:${color}` })),
        h("small", {}, `${fmt(xp)} XP · next level at ${fmt(b)}`)),
      h("label", { class: "xpfield" }, h("span", {}, "Exact XP"), xpInput),
      h("div", { class: "lvlbtns" },
        lvlBtn("MIN", () => 0), lvlBtn("−10", () => l - 10), lvlBtn("−1", () => l - 1), lvlBtn("+1", () => l + 1), lvlBtn("+10", () => l + 10), lvlBtn("MAX", () => 150)));
  }
  drawHero();

  // --- skills with icons ---
  const skillRows = o.skills.map(([key, val]) => {
    const q = () => { const p = pending.get("skill:" + key); return p ? p.value : val; };
    const row = h("div", { class: "skillrow" });
    const draw = () => {
      const v = q();
      row.replaceChildren(
        h("div", { class: "skillicon" }, skillIcon(key)),
        h("div", { class: "skillbody" },
          h("div", { class: "skilltitle" }, SKILLS[key], h("small", {}, key === "adr" ? ` ${[...v.toString(2)].filter((c) => c === "1").length} / 6` : ` ${v} / 6`)),
          key === "adr"
            ? h("div", { class: "tiles" }, ADR_CLASSES.map((c, i) => h("button", { class: "tile" + (v & (1 << i) ? " on" : ""), title: c.name, onclick: () => { queue("skill:" + key, { do: "set_skill", key, value: v ^ (1 << i) }); draw(); } }, adrTile(c, v & (1 << i)))))
            : h("div", { class: "pips" }, [1, 2, 3, 4, 5, 6].map((n) => h("button", { class: "pip" + (n <= v ? " on" : ""), title: "Level " + n, onclick: () => { queue("skill:" + key, { do: "set_skill", key, value: v === n ? n - 1 : n }); draw(); } })))));
    };
    draw();
    return row;
  });
  const skillsMaxed = () => o.skills.every(([key, val]) => (pending.get("skill:" + key)?.value ?? val) >= (key === "adr" ? 63 : 6));
  const maxAll = h("button", { class: "ghost small", disabled: skillsMaxed(), title: skillsMaxed() ? "All skills are already at the maximum" : "", onclick: () => { o.skills.forEach(([key]) => queue("skill:" + key, { do: "set_skill", key, value: key === "adr" ? 63 : 6 })); toast("All skills set to max (save to apply)"); render(); } }, "Max all skills");
  onPending = () => { const m = skillsMaxed(); maxAll.disabled = m; maxAll.title = m ? "All skills are already at the maximum" : ""; };

  // --- saved colors ---
  const colors = (pending.get("colors")?.colors || o.colors).slice();
  const grid = h("div", { class: "cgroups" });
  const share = h("div", { class: "row tight" });
  const picked = new Set();
  let useBtn, emptyBtn, delBtn;
  const pushColors = () => { queue("colors", { do: "set_colors", colors: colors.slice() }); picked.clear(); drawColors(); };
  const syncPicked = () => { const n = picked.size; emptyBtn.disabled = delBtn.disabled = !n; emptyBtn.firstChild.textContent = delBtn.firstChild.textContent = ""; emptyBtn.replaceChildren(`${tr("Empty selected")}${n ? ` (${n})` : ""}`); delBtn.replaceChildren(`${tr("Delete selected")}${n ? ` (${n})` : ""}`); };
  function drawColors() {
    const sw = colors.map((c, i) => {
      const pick = h("input", { type: "color", value: c || "#000000", oninput: () => { colors[i] = pick.value; queue("colors", { do: "set_colors", colors: colors.slice() }); box.style.background = pick.value; box.classList.remove("empty"); } });
      const chk = h("input", { type: "checkbox", class: "chk swchk", title: "Select this slot", checked: picked.has(i), onchange: () => { chk.checked ? picked.add(i) : picked.delete(i); syncPicked(); } });
      const box = h("label", { class: "swatch" + (c ? "" : " empty"), style: c ? `background:${c}` : "", title: c || "Empty slot: click to choose a color" }, pick,
        c && h("button", { class: "swx", title: "Empty this slot", onclick: (e) => { e.preventDefault(); colors[i] = null; pushColors(); } }, "×"));
      return h("div", { class: "swcell" }, h("span", { class: "swno" }, String(i + 1)), chk, box);
    });
    const groups = [];
    for (let i = 0; i < sw.length; i += 4) groups.push(h("div", { class: "cgroup" }, h("div", { class: "dlabel" }, `${tr("Group")} ${i / 4 + 1}`), h("div", { class: "swrow" }, sw.slice(i, i + 4))));
    grid.replaceChildren(...groups);
    if (emptyBtn) syncPicked();
  }
  const paste = h("textarea", { class: "paste", placeholder: "Paste colors here, like #ff0000, #00ff00, -  (a dash is an empty slot)", hidden: true });
  share.append(
    h("button", { class: "ghost small", onclick: () => { colors.push(null); pushColors(); } }, "+ slot"),
    h("button", { class: "ghost small", onclick: () => { colors.forEach((_, i) => picked.add(i)); drawColors(); } }, "Select all"),
    emptyBtn = h("button", { class: "ghost small", disabled: true, onclick: () => { picked.forEach((i) => (colors[i] = null)); pushColors(); } }, "Empty selected"),
    delBtn = h("button", { class: "ghost small", disabled: true, onclick: () => { const keep = colors.filter((_, i) => !picked.has(i)); colors.splice(0, colors.length, ...keep); pushColors(); } }, "Delete selected"),
    h("button", { class: "ghost small", onclick: async () => { try { await navigator.clipboard.writeText(colors.map((c) => c || "-").join(", ")); toast("Colors copied"); } catch { paste.hidden = false; paste.value = colors.map((c) => c || "-").join(", "); paste.select(); } } }, "Copy colors ", newTag()),
    h("button", { class: "ghost small", onclick: () => { paste.hidden = !paste.hidden; useBtn.hidden = paste.hidden; paste.focus(); } }, "Paste colors ", newTag()),
    useBtn = h("button", { class: "small", hidden: true, onclick: () => {
      if (paste.hidden) return;
      const parsed = paste.value.split(/[\s,;]+/).filter(Boolean).map((t) => (/^#[0-9a-f]{6}$/i.test(t) ? t.toLowerCase() : null));
      if (!parsed.length) return toast("No colors found in that text", true);
      colors.splice(0, colors.length, ...parsed.slice(0, 64)); paste.hidden = true; pushColors(); toast("Colors pasted (save to apply)");
    } }, "Use pasted colors"));
  drawColors();

  return h("div", {},
    companyCard,
    h("h3", {}, "Level"), hero,
    h("h3", {}, "Skills", maxAll), h("div", { class: "skills" }, skillRows),
    h("h3", {}, "Your saved colors ", newTag()), h("p", { class: "explain" }, "The paint colors saved in your profile. Click a swatch to change it. Copy and paste moves colors between profiles."),
    grid, share, paste);
}

// ---- shared bits ----
function seg(items, value, onpick) {
  return h("div", { class: "seg" }, items.map(([k, label]) => h("button", { class: "segb" + (k === value ? " on" : ""), onclick: () => onpick(k) }, label)));
}
const badge = (text, cls) => h("span", { class: "badge " + (cls || "") }, text);
const note = (text) => h("p", { class: "explain" }, text);

// ---- Trucks ----
const pct = (v) => Math.round(v * 100);
const WRENCH = '<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.4-.6-.6-2.4z"/></svg>';
const barTone = (v, good) => { const p = pct(v); return good ? (p < 25 ? "bad" : p < 60 ? "mid" : "ok") : p > 50 ? "bad" : p > 20 ? "mid" : "ok"; };

let vehView = "all", vehSort = "name", vehFind = "";
// name, trailer type or licence plate; spaces and dashes do not matter, so "gspc160" finds "GSP C160"
const squash = (s) => String(s || "").toLowerCase().replace(/[\s-]+/g, "");
const vehMatches = (v, find) => !squash(find) || [v.name, v.detail, v.plate].some((s) => squash(s).includes(squash(find)));
const wearOf = (v) => Math.max(v.engine, v.transmission, v.cabin, v.chassis, v.wheels, v.cargo_damage || 0);

// Every card registers a sync() so a click can update bars and buttons in place (the bars slide to the new value)
const cardSyncs = new Set();
let syncGlobal = () => {};
const syncCards = () => { cardSyncs.forEach((f) => f()); syncGlobal(); };

function trucksTab() {
  cardSyncs.clear();
  const all = cur.data.vehicles;
  if (!all.length) return h("p", { class: "dim" }, "No trucks or trailers found in this save.");
  const sorts = { name: (a, b) => a.name.localeCompare(b.name), wear: (a, b) => wearOf(b) - wearOf(a), odometer: (a, b) => b.odometer - a.odometer };
  const group = (v) => (v.bus ? "bus" : v.kind);
  const list = all.filter((v) => vehView === "all" || group(v) === vehView)
    .sort((x, y) => (["truck", "bus", "trailer"].indexOf(group(x)) - ["truck", "bus", "trailer"].indexOf(group(y))) || (y.current ? 1 : 0) - (x.current ? 1 : 0) || sorts[vehSort](x, y));
  const count = (k) => all.filter((v) => k === "all" || group(v) === k).length;
  const sortSel = h("select", { onchange: () => { vehSort = sortSel.value; render(); } },
    [["name", "Sort: name"], ["wear", "Sort: most worn"], ["odometer", "Sort: most driven"]].map(([k, l]) => h("option", { value: k, selected: k === vehSort }, l)));
  const repairAllBtn = h("button", { onclick: () => { if (pending.has("repair_all")) unqueue("repair_all"); else queue("repair_all", { do: "repair_all" }); syncCards(); } });
  // one refuel per vehicle with a part-empty tank, so each card shows it and can undo its own
  const thirsty = all.filter((v) => v.fuel != null && v.fuel < 0.995);
  const fuelQueued = () => thirsty.length > 0 && thirsty.every((v) => pending.has("refuel:" + v.id));
  const fuelAllBtn = h("button", { onclick: () => {
    const undo = fuelQueued();
    for (const v of thirsty) if (undo) pending.delete("refuel:" + v.id); else queue("refuel:" + v.id, { do: "refuel", id: v.id });
    refreshApply(); syncCards();
  } });
  syncGlobal = () => {
    fuelAllBtn.replaceChildren(...(fuelQueued() ? ["Undo refuel everything"] : ["Refuel everything ", newTag()]));
    fuelAllBtn.className = fuelQueued() ? "ghost" : "";
    fuelAllBtn.disabled = !thirsty.length;
    fuelAllBtn.title = fuelAllBtn.disabled ? "Every tank is already full" : "";
    const queued = pending.has("repair_all");
    repairAllBtn.replaceChildren(...(queued ? ["Undo repair everything"] : ["Repair everything ", newTag()]));
    repairAllBtn.className = queued ? "ghost" : "";
    repairAllBtn.disabled = !queued && all.every((v) => wearOf(v) < 0.005);
    repairAllBtn.title = repairAllBtn.disabled ? "Nothing is worn" : "";
  };
  // cards are built once; searching only shows and hides them, so the search box keeps the cursor
  const sections = [];
  const section = (kind, label) => {
    const items = list.filter((v) => group(v) === kind);
    if (!items.length) return [];
    const count = h("small", { class: "count" }), cards = items.map((v) => [v, vehicleCard(v)]);
    const head = h("h3", {}, ic(kind === "trailer" ? "box" : kind, 15), label, count), box = h("div", { class: "cards wide" }, cards.map(([, el]) => el));
    sections.push({ cards, count, head, box });
    return [head, box];
  };
  const nothing = h("p", { class: "dim" }, "Nothing matches your search.");
  const grid = h("div", {}, ...section("truck", "Trucks"), ...section("bus", "Buses"), ...section("trailer", "Trailers"), nothing);
  const applyFind = () => {
    let total = 0;
    for (const { cards, count, head, box } of sections) {
      let shown = 0;
      for (const [v, el] of cards) { const hit = vehMatches(v, vehFind); el.style.display = hit ? "" : "none"; if (hit) shown++; }
      head.style.display = box.style.display = shown ? "" : "none";
      count.textContent = String(shown);
      total += shown;
    }
    nothing.style.display = total ? "none" : "";
  };
  const findBox = h("input", { type: "search", class: "search vehfind", placeholder: "Search name or license plate", value: vehFind, oninput: () => { vehFind = findBox.value; applyFind(); } });
  applyFind();
  syncCards();
  return h("div", {},
    note("Your company's trucks, buses and trailers. Click a wrench or Repair and the bar fills up to show the result. Nothing is final until you press Save changes, and Undo takes it back."),
    h("div", { class: "row" },
      seg([["all", `All (${count("all")})`], ["truck", `Trucks (${count("truck")})`], ["bus", `Buses (${count("bus")})`], ["trailer", `Trailers (${count("trailer")})`]], vehView, (k) => { vehView = k; render(); }),
      sortSel, findBox, repairAllBtn, fuelAllBtn),
    grid);
}

// choose another owned garage with a free place for this vehicle
function garageMover(x) {
  const options = cur.data.garages.filter((g) => g.status && g.id !== x.garage_id && (x.kind === "truck" ? g.vehicles < g.capacity : g.trailers < g.capacity));
  const key = "move:" + x.id;
  const sel = h("select", { onchange: () => { if (sel.value) { queue(key, { do: "move_vehicle", id: x.id, garage: sel.value }); toast("Will move when you save"); } else unqueue(key); } },
    h("option", { value: "" }, pending.has(key) ? "Move cancelled? pick again" : "Move to another garage…"),
    options.map((g) => h("option", { value: g.id }, `${cityNm(g.id.split(".").pop(), g.city)}  (${x.kind === "truck" ? g.vehicles : g.trailers}/${g.capacity})`)));
  if (pending.has(key)) sel.value = pending.get(key).garage;
  return h("div", { class: "mover" }, sel);
}

function vehicleCard(x) {
  const bars = [];
  const queuedPart = (p) => pending.has(`part:${x.id}:${p}`) || pending.has(`repair:${x.id}`) || pending.has("repair_all");
  const fueled = () => pending.has(`refuel:${x.id}`);
  const isCurrent = () => x.current || pending.get("current:" + x.kind)?.id === x.id;
  const ownKeys = () => [...pending.keys()].filter((k) => k.startsWith(`part:${x.id}:`) || k === `repair:${x.id}` || k === `refuel:${x.id}` || (k === "current:" + x.kind && pending.get(k).id === x.id));

  const mkBar = (label, base, opts) => {
    const fill = h("u", {}), val = h("b", {});
    const fix = opts.part ? h("button", { class: "wrench", title: "Repair " + label.toLowerCase(), onclick: () => { queue(`part:${x.id}:${opts.part}`, { do: "repair_part", id: x.id, part: opts.part }); syncCards(); } }) : null;
    if (fix) fix.innerHTML = WRENCH;
    bars.push({ fill, val, fix, base, ...opts });
    return h("div", { class: "bar" }, h("span", {}, label), h("i", {}, fill), val, fix || h("span"));
  };
  const eff = (b) => (b.part ? (queuedPart(b.part) ? 0 : b.base) : fueled() ? 1 : b.base);

  const trk = x.kind !== "trailer", coachBus = x.kind === "coach";
  const barEls = [
    trk && mkBar("Engine", x.engine, { part: "engine" }), trk && mkBar("Transmission", x.transmission, { part: "transmission" }), trk && mkBar("Cabin", x.cabin, { part: "cabin" }),
  ];
  const cargoBar = !trk && mkBar("Cargo damage", x.cargo_damage || 0, { part: "cargo" });
  const bodyBar = mkBar(trk ? "Chassis" : "Body", x.chassis, { part: trk ? "chassis" : "body" });
  const wheelBar = mkBar("Wheels", x.wheels, { part: "wheels" });
  const fuelBar = x.fuel != null && mkBar("Fuel", x.fuel, { good: true });

  // the plate: its text, and optionally a text colour and a plate colour, shown as it is typed
  const queuedPlate = pending.get("plate:" + x.id);
  let ink = (queuedPlate ? queuedPlate.color : x.plate_color) || "", fill = (queuedPlate ? queuedPlate.fill : x.plate_fill) || "";
  const plate = h("input", { class: "platetext", value: queuedPlate ? queuedPlate.text : x.plate, maxLength: 12, oninput: () => setPlate() });
  const inkBox = h("input", { type: "color", value: ink || "#000000", oninput: () => { ink = inkBox.value; setPlate(); } });
  const fillBox = h("input", { type: "color", value: fill || "#ffffff", oninput: () => { fill = fillBox.value; setPlate(); } });
  const plainBtn = h("button", { class: "ghost small", onclick: () => { ink = fill = ""; inkBox.value = "#000000"; fillBox.value = "#ffffff"; setPlate(); } }, "Default colors");
  const paintPlate = () => {
    plate.style.setProperty("color", ink || (fill ? "#000000" : ""), "important");
    plate.style.setProperty("background", fill, "important");
    plate.classList.toggle("painted", !!(ink || fill));
    plainBtn.disabled = !ink && !fill;
  };
  const setPlate = () => { queue("plate:" + x.id, { do: "set_plate", id: x.id, text: plate.value, color: ink || null, fill: fill || null }); paintPlate(); };
  paintPlate();
  const plateColors = h("div", { class: "platecolors" }, h("label", {}, inkBox, "Text color"), h("label", {}, fillBox, "Plate color"), plainBtn);
  const fact = (k, v, dim) => h("div", { class: "fact" }, h("span", {}, k), h("b", { class: dim ? "dim" : "" }, v));

  const repairBtn = h("button", { class: "ghost", onclick: () => { queue("repair:" + x.id, { do: "repair", id: x.id }); syncCards(); } }, ic("wrench", 14), "Repair all parts");
  const fuelBtn = fuelBar && h("button", { class: "ghost", onclick: () => { queue("refuel:" + x.id, { do: "refuel", id: x.id }); syncCards(); } }, ic("fuel", 14), "Fill tank");
  const curBtn = h("button", { class: "ghost", onclick: () => { queue("current:" + x.kind, { do: "set_current", id: x.id }); syncCards(); } }, "Set as current");
  const undo = h("button", { class: "ghost undo", title: "Take back the unsaved changes on this card", onclick: () => { ownKeys().forEach((k) => pending.delete(k)); refreshApply(); syncCards(); } }, "Undo");
  const badgeBox = h("div", {});

  const sync = () => {
    for (const b of bars) {
      const v = eff(b), changed = Math.abs(v - b.base) > 0.0049;
      b.fill.style.width = Math.min(100, pct(v)) + "%";
      b.fill.className = barTone(v, b.good) + (changed ? " pend" : "");
      b.val.textContent = pct(v) + "%";
      if (b.fix) { b.fix.disabled = v < 0.005; b.fix.title = v < 0.005 ? "Nothing to repair" : "Repair " + b.fix.title.replace(/^Repair /, ""); }
    }
    const wear = bars.filter((b) => b.part);
    repairBtn.disabled = wear.every((b) => eff(b) < 0.005);
    repairBtn.title = repairBtn.disabled ? "Nothing to repair" : "";
    if (fuelBtn) { fuelBtn.disabled = eff(bars.find((b) => b.good)) >= 0.995; fuelBtn.title = fuelBtn.disabled ? "The tank is already full" : ""; }
    curBtn.disabled = isCurrent();
    curBtn.textContent = tr(x.current ? "Current" : isCurrent() ? "Will be current" : "Set as current");
    undo.hidden = ownKeys().length === 0;
    badgeBox.replaceChildren(...[isCurrent() && badge(x.current ? "Current" : "Current (unsaved)", "hq"), badge(x.bus ? "Bus" : trk ? "Truck" : "Trailer", trk ? "truck" : "trailer")].filter(Boolean));
  };
  cardSyncs.add(sync);

  const logo = trk ? logoTile("brand", truckBrand(x.name), x.name.split(" ")[0]) : brandTile(x.name.split(" ")[0]);
  // a bus whose maker has no logo in the game shows a bus instead of two letters
  if (x.bus && !logo.classList.contains("haslogo")) logo.replaceChildren(ic("bus", 18));
  const card = h("div", { class: "card veh vband " + x.kind },
    h("div", { class: "vhead" },
      h("div", { class: "vtitle" }, logo, h("div", {}, h("b", { class: "vname" }, x.name), x.detail && h("small", { class: "block" }, x.detail))), badgeBox),
    h("div", { class: "vbody" },
    h("div", { class: "facts" },
      !coachBus && fact("Stored in", x.garage ? t("{a} garage", cityNm((x.garage_id || "").split(".").pop(), x.garage)) : "Not in a garage", !x.garage),
      !coachBus && fact("Driver", x.driver || "Nobody", !x.driver),
      fact("Driven", fmtDist(x.odometer))),
    !trk && h("div", { class: "fact" }, h("span", {}, "Carrying"), h("b", { class: x.cargo || x.cargo_mass ? "" : "dim" }, x.cargo ? `${x.cargo}${x.cargo_mass ? " · " + fmt(Math.round(x.cargo_mass)) + " kg" : ""}` : x.cargo_mass ? fmt(Math.round(x.cargo_mass)) + " kg" : "Empty")),
    h("div", { class: "bars" }, [...barEls, cargoBar, bodyBar, wheelBar, fuelBar].filter(Boolean)),
    coachBus ? null : garageMover(x),
    h("div", { class: "card" }, h("span", {}, "License plate"), plate, plateColors),
    h("div", { class: "row tight" }, repairBtn, fuelBtn, coachBus ? null : curBtn,
      trk && h("button", { class: "ghost", title: "See every part, swap or remove tuning, copy this truck's setup to another truck", onclick: () => openParts(x) }, "Parts & tuning ", newTag()),
      h("button", { class: "ghost", title: "Copy this paint job so you can paste it on another truck or trailer", onclick: async () => {
        try { await navigator.clipboard.writeText(await invoke("copy_paint", { dir: cur.dir, id: x.id })); toast("Paint copied"); } catch (e) { toast(String(e), true); }
      } }, "Copy paint"),
      h("button", { class: "ghost", onclick: async () => {
        try {
          const data = await navigator.clipboard.readText();
          queue("paint:" + x.id, { do: "paste_paint", id: x.id, data });
          toast("Paint will be pasted when you save");
        } catch (e) { toast("Could not read the clipboard: " + e, true); }
      } }, "Paste paint"),
      undo)));
  return card;
}

// ---- Teleport ----
function teleportTab() {
  // show the tab at once; reading the map the first time takes a few seconds
  const box = h("div", {}, h("p", { class: "dim loading" }, "Reading the map from your game…"));
  const dir = cur.dir;
  Promise.all([invoke("teleport_info", { dir, game: cur.game }), invoke("get_cities", { dir, game: cur.game }).catch(() => [])])
    .then(([info, cities]) => { if (cur && cur.dir === dir) fillTeleport(box, info, new Map(cities.map((c) => [c.id, c.country]))); })
    .catch((e) => box.replaceChildren(h("p", { class: "explain warn" }, String(e))));
  return box;
}
let tpCity = "", tpKind = "city", tpCompany = "";
const TP_KINDS = [["city", "pin", "City"], ["company", "box", "Company"], ["garage", "garage", "Garage"]];
function fillTeleport(box, { state, places, map_error }, countries) {
  const pretty = (id) => id.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
  const cityName = (id) => cityNm(id, pretty(id));
  const companyName = (p) => companyNm(p.company, p.name);
  const cities = [...new Set(places.map((p) => p.city))].sort((a, b) => cityName(a).localeCompare(cityName(b)));
  if (!cities.includes(tpCity)) tpCity = cities.includes(cur.data.overview.hq_city) ? cur.data.overview.hq_city : cities[0] || "";
  const flag = (city) => (countries.get(city) ? flagIcon(countries.get(city)) : ic("pin", 15));

  // city picker: a button that opens a searchable list with the country flag in front of every city
  const cityPick = () => {
    const menu = h("div", { class: "pmenu citymenu", hidden: true });
    const list = h("div", { class: "citylist" });
    const search = h("input", { type: "search", class: "search", placeholder: "Search city or country", oninput: () => fill() });
    const fill = () => {
      const f = search.value.trim().toLowerCase();
      list.replaceChildren(...cities.filter((c) => !f || cityName(c).toLowerCase().includes(f) || countryName(countries.get(c) || "").toLowerCase().includes(f)).map((c) =>
        h("button", { class: "pitem" + (c === tpCity ? " on" : ""), onclick: () => { tpCity = c; tpCompany = ""; draw(); } },
          h("span", { class: "plabel" }, flag(c), h("span", {}, cityName(c))), h("small", {}, countries.get(c) ? countryName(countries.get(c)) : ""))));
    };
    menu.addEventListener("click", (e) => e.stopPropagation());
    menu.append(search, list);
    const open = h("button", { class: "pick", onclick: (e) => { e.stopPropagation(); menu.hidden = !menu.hidden; if (!menu.hidden) { fill(); search.focus(); } } },
      h("span", { class: "plabel" }, flag(tpCity), h("b", { class: "pname" }, cityName(tpCity)), h("small", { class: "dim" }, countries.get(tpCity) ? countryName(countries.get(tpCity)) : "")), h("span", { class: "chev" }, "▾"));
    return h("div", { class: "pickwrap" }, open, menu);
  };

  const draw = () => {
    const here = places.filter((p) => p.city === tpCity);
    const of = (kind) => here.filter((p) => p.kind === kind);
    const companies = of("company").sort((a, b) => companyName(a).localeCompare(companyName(b)));
    if (!of(tpKind).length) tpKind = TP_KINDS.find(([k]) => of(k).length)?.[0] || "city";
    if (!companies.some((p) => p.company === tpCompany)) tpCompany = companies[0]?.company || "";
    const target = tpKind === "company" ? companies.find((p) => p.company === tpCompany) : of(tpKind)[0];
    const what = (p) => (p.kind === "company" ? companyName(p) : p.kind === "garage" ? tr("Garage") : tr("City"));
    const moved = pending.get("move_truck")?.placement, quick = pending.has("quick_travel");
    const queuedPlace = moved ? places.find((p) => p.placement === moved && p.kind === tpKind) || places.find((p) => p.placement === moved) : null;
    const blocked = state.blocked || (state.trailer_attached ? "A trailer is attached. Drop it in the game and save first." : "");

    const kinds = h("div", { class: "kinds" }, TP_KINDS.map(([k, icon, label]) =>
      h("button", { class: "kind k-" + k + (k === tpKind ? " on" : ""), disabled: !of(k).length, title: of(k).length ? "" : "Not available in this city", onclick: () => { tpKind = k; draw(); } },
        ic(icon, 20), h("span", {}, label), k === "company" ? h("small", {}, String(of(k).length)) : null)));
    const detail = tpKind === "company"
      ? h("div", { class: "cotiles" }, companies.map((p) => h("button", { class: "cotile" + (p.company === tpCompany ? " on" : ""), onclick: () => { tpCompany = p.company; draw(); } }, logoTile("company", p.company, companyName(p), 30), h("span", {}, companyName(p)))))
      : h("p", { class: "dim" }, tpKind === "garage" ? "Puts your truck at the garage of this city." : "Puts your truck at the yard nearest to the middle of this city.");

    const go = h("button", { disabled: !!blocked || !target, title: blocked, onclick: () => {
      unqueue("quick_travel"); queue("move_truck", { do: "move_truck", placement: target.placement }); toast("Will teleport when you save"); draw();
    } }, ic("flag", 14), target ? `${tr("Teleport to")} ${tpKind === "company" ? companyName(target) : tpKind === "garage" ? tr("the garage") : cityName(tpCity)}` : tr("Teleport here"));
    const undo = moved ? h("button", { class: "ghost", onclick: () => { unqueue("move_truck"); draw(); } }, "Undo") : null;
    const quickBtn = h("button", { class: "ghost", disabled: !!state.blocked || (!quick && (!state.can_quick_travel || state.quick_travel_asked)), onclick: () => {
      if (quick) unqueue("quick_travel"); else { unqueue("move_truck"); queue("quick_travel", { do: "quick_travel" }); toast("Quick travel will be asked for when you save"); }
      draw();
    } }, quick ? "Undo" : state.quick_travel_asked ? "Already asked for" : "Ask for quick travel");

    box.replaceChildren(...[
      blocked && h("p", { class: "explain warn" }, blocked),
      map_error ? h("p", { class: "explain warn" }, map_error) : h("div", { class: "unlockbox tpbox" },
        h("div", { class: "dlabel" }, "Teleport"),
        h("div", { class: "tpfield" }, h("span", {}, "City"), cityPick()),
        h("div", { class: "tpfield" }, h("span", {}, "Where in the city"), kinds),
        detail,
        h("div", { class: "row tight" }, go, undo),
        queuedPlace && h("small", { class: "pendingnote" }, `${tr("Will move to")} ${what(queuedPlace)}, ${cityName(queuedPlace.city)} · ${tr("not saved yet")}`),
        h("small", { class: "dim" }, "Read from your installed game. Try it on a copy of your save first.")),
      h("div", { class: "unlockbox tpbox" },
        h("div", { class: "dlabel" }, "Or let the game ask you"),
        h("div", { class: "unlockrow" }, h("small", { class: "dim" }, "Free quick travel when this save loads: you pick a visited city in the game."), quickBtn))].filter(Boolean));
  };
  draw();
}

// ---- Cities ----
let cityView = "visited", cityFilter = "", cityCountry = "", cityLimit = 100;
const cityEdits = new Map(); // city id -> wanted visited state (only differences from the save)

function syncCityEdits() {
  const yes = [], no = [];
  for (const [id, v] of cityEdits) (v ? yes : no).push(id);
  const actions = [];
  if (yes.length) actions.push({ do: "set_visited", ids: yes, visited: true });
  if (no.length) actions.push({ do: "set_visited", ids: no, visited: false });
  if (actions.length) queue("cities", actions); else unqueue("cities");
}

// Mark truck dealers and recruitment agencies as discovered, so you need not drive to each one
function unlockPanel() {
  const o = cur.data.overview;
  const box = h("div", { class: "unlockbox" });
  const draw = () => {
    const row = (key, label, button, have) => {
      const queued = pending.has("unlock:" + key);
      const done = have >= o.city_total;
      const btn = h("button", { class: queued ? "ghost" : "", disabled: !queued && done, title: done && !queued ? "Already discovered in every city" : "", onclick: () => {
        if (queued) unqueue("unlock:" + key);
        else { queue("unlock:" + key, { do: "unlock_places", dealers: key === "dealers", recruitment: key === "recruitment" }); toast("Will be unlocked when you save"); }
        draw();
      } }, queued ? "Undo" : button);
      return h("div", { class: "unlockrow" },
        h("div", {}, h("b", {}, label), h("small", { class: queued ? "pendingnote block" : "dim block" }, `${queued ? o.city_total : Math.min(have, o.city_total)} / ${o.city_total} ${tr("cities")}${queued ? " · " + tr("not saved yet") : ""}`)),
        btn);
    };
    box.replaceChildren(
      h("div", { class: "dlabel" }, "Dealers and recruitment ", newTag()),
      row("dealers", "Truck dealers", "Unlock all dealers", o.dealers_unlocked),
      row("recruitment", "Recruitment agencies", "Unlock all agencies", o.recruitment_unlocked),
      h("small", { class: "dim" }, "The game still opens online buying only after you have bought five trucks."));
  };
  draw();
  return box;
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
    const hq = cur.data.overview.hq_city;
    return list.filter((c) => (cityView === "all" || (cityView === "visited") === c.visited) && (!cityCountry || c.country === cityCountry)
      && (!f || c.name.toLowerCase().includes(f) || cityNm(c.id, c.name).toLowerCase().includes(f) || c.country.toLowerCase().includes(f) || countryName(c.country).toLowerCase().includes(f) || c.code.toLowerCase() === f))
      .sort((x, y) => (y.id === hq) - (x.id === hq) || x.name.localeCompare(y.name));
  };
  const draw = () => {
    const rows = shown();
    const nv = list.filter(eff).length;
    info.textContent = tr(`${nv} visited of ${list.length} cities`);
    segBox.replaceChildren(seg([["visited", `Visited (${list.filter((c) => c.visited).length})`], ["new", `Not visited (${list.filter((c) => !c.visited).length})`], ["all", `All (${list.length})`]], cityView, (k) => { cityView = k; draw(); }));
    const hqId = cur.data.overview.hq_city;
    body.replaceChildren(...rows.slice(0, cityLimit).map((c) => h("tr", { class: c.id === hqId ? "hqrow" : "" },
      h("td", {}, h("input", { type: "checkbox", class: "chk", checked: eff(c), onchange: (e) => { setVisit(c, e.target.checked); syncCityEdits(); draw(); } })),
      h("td", { class: "name" }, cityNm(c.id, c.name), c.id === hqId && badge("HQ", "hq")),
      h("td", {}, countryTag(c.country)),
      h("td", { class: "dim right", title: "How many times the game counts you as having visited this city" }, c.count > 0 ? `${c.count} ${tr(c.count === 1 ? "visit" : "visits")}` : ""))));
    if (rows.length > cityLimit) body.append(h("tr", {}, h("td"), h("td", { colSpan: 3 }, h("button", { class: "ghost small", onclick: () => { cityLimit += 200; draw(); } }, `${tr("Show more")} (${rows.length - cityLimit} ${tr("left")})`), " ", h("button", { class: "ghost small", onclick: () => { cityLimit = 1e9; draw(); } }, "Show all"))));
    if (!rows.length) body.append(h("tr", {}, h("td"), h("td", { class: "dim", colSpan: 4 }, "No cities match.")));
    if (typeof visitBtn !== "undefined") { visitBtn.disabled = rows.every(eff); unvisitBtn.disabled = !rows.some(eff); }
  };
  const all = (v) => () => { shown().forEach((c) => setVisit(c, v)); syncCityEdits(); draw(); toast(v ? `Marked ${shown().length} cities as visited` : `Marked ${shown().length} cities as not visited`); };
  const visitBtn = h("button", { onclick: all(true) }, "Visit all shown"), unvisitBtn = h("button", { class: "ghost", onclick: all(false) }, "Unvisit all shown");
  const search = h("input", { type: "search", class: "search", placeholder: "Search city or country", value: cityFilter, oninput: () => { cityFilter = search.value; cityLimit = 100; draw(); } });
  const countries = [...new Set(list.map((c) => c.country))].sort((x, y) => countryName(x).localeCompare(countryName(y)));
  const countrySel = h("select", { onchange: () => { cityCountry = countrySel.value; cityLimit = 100; draw(); } },
    h("option", { value: "" }, "All countries"), countries.map((c) => h("option", { value: c, selected: c === cityCountry }, countryName(c))));
  draw();
  visitBtn.disabled = shown().every(eff); unvisitBtn.disabled = !shown().some(eff);
  return h("div", {},
    note("A ticked city counts as visited, which unlocks it on your map. The tool lists every city of the game, not only the ones you have been to."),
    unlockPanel(),
    h("div", { class: "row" }, segBox, countrySel, search),
    h("div", { class: "row" }, visitBtn, unvisitBtn, info),
    h("table", {}, body));
}

// ---- Garages ----
const GARAGE_SIZES = [[0, "Not owned"], [6, "Tiny"], [2, "Small"], [3, "Large"]];
let grgView = "owned", grgFilter = "", grgCountry = "";

function garagesTab() {
  const g = cur.data.garages;
  const status = (x) => (pending.has("garage:" + x.id) ? pending.get("garage:" + x.id).status : x.status);
  const body = h("tbody", {});
  const segBox = h("div", {});
  const draw = () => {
    const f = grgFilter.toLowerCase();
    const rows = g.filter((x) => (grgView === "all" || (grgView === "owned") === (x.status !== 0)) && (!grgCountry || x.country === grgCountry) && (!f || x.city.toLowerCase().includes(f) || cityNm(x.id.split(".").pop(), x.city).toLowerCase().includes(f) || countryName(x.country).toLowerCase().includes(f) || x.code.toLowerCase() === f))
      .sort((p, q) => (q.hq - p.hq) || ((q.vehicles + q.drivers + q.trailers > 0) - (p.vehicles + p.drivers + p.trailers > 0)) || p.city.localeCompare(q.city));
    segBox.replaceChildren(seg([["owned", `Owned (${g.filter((x) => x.status).length})`], ["not", `Not owned (${g.filter((x) => !x.status).length})`], ["all", `All (${g.length})`]], grgView, (k) => { grgView = k; draw(); }));
    body.replaceChildren(...rows.map((x) => {
      const sel = h("select", { onchange: () => { const s = +sel.value; if (s === x.status) unqueue("garage:" + x.id); else queue("garage:" + x.id, { do: "set_garage_size", id: x.id, status: s }); draw(); } },
        GARAGE_SIZES.map(([s, n]) => h("option", { value: s, selected: s === status(x) }, n)));
      const changed = status(x) !== x.status;
      return h("tr", { class: (changed ? "changed " : "") + (x.hq ? "hqrow" : "") },
        h("td", { class: "name" }, cityNm(x.id.split(".").pop(), x.city), x.hq && badge("HQ", "hq")),
        h("td", {}, countryTag(x.country)),
        h("td", { class: "dim" }, x.status ? `${tr("Trucks")} ${x.vehicles}/${x.capacity} · ${tr("Drivers")} ${x.drivers}/${x.capacity} · ${tr("Trailers")} ${x.trailers}` : "—"),
        h("td", {}, sel));
    }));
    if (!rows.length) body.append(h("tr", {}, h("td", { class: "dim", colSpan: 4 }, "No garages match.")));
  };
  const queueAll = (pick, to, msg) => () => { g.filter(pick).forEach((x) => queue("garage:" + x.id, { do: "set_garage_size", id: x.id, status: to })); toast(msg); render(); };
  const search = h("input", { type: "search", class: "search", placeholder: "Search city or code", value: grgFilter, oninput: () => { grgFilter = search.value; draw(); } });
  const gCountries = [...new Set(g.map((x) => x.country).filter(Boolean))].sort((p, q) => countryName(p).localeCompare(countryName(q)));
  const gSel = h("select", { onchange: () => { grgCountry = gSel.value; draw(); } }, h("option", { value: "" }, "All countries"), gCountries.map((c) => h("option", { value: c, selected: c === grgCountry }, countryName(c))));
  draw();
  return h("div", {},
    note("Pick a size to buy, upgrade, downgrade or sell a garage. Making one smaller or selling it only works while the slots that would disappear are empty. The HQ cannot be sold."),
    h("div", { class: "row" }, segBox, gSel, search),
    h("div", { class: "row" },
      h("button", { disabled: !g.some((x) => !status(x)), title: g.some((x) => !status(x)) ? "" : "You own every garage", onclick: queueAll((x) => !status(x), 3, "Buying every garage as Large") }, "Buy all missing (Large) ", newTag()),
      h("button", { class: "ghost", disabled: !g.some((x) => status(x) && status(x) !== 3), title: g.some((x) => status(x) && status(x) !== 3) ? "" : "Every owned garage is already large", onclick: queueAll((x) => status(x) && status(x) !== 3, 3, "Upgrading every garage to Large") }, "Upgrade all to Large ", newTag())),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "City"), h("th", {}, "Country"), h("th", {}, "Contents"), h("th", {}, "Size"))), body));
}

// ---- Drivers ----
let drvPage = 0, drvFilter = "", drvView = null;
function driversTab() {
  const d = cur.data.drivers;
  const count = (st) => d.filter((x) => x.status === st).length;
  if (drvView === null) drvView = count("hired") ? "hired" : count("offer") ? "offer" : "pool";
  const PER = 20;
  const body = h("tbody", {});
  const pager = h("span", { class: "dim" });
  const segBox = h("div", {});
  const level = (val, isAdr) => (isAdr ? [...val.toString(2)].filter((c) => c === "1").length : Math.min(6, val));
  // free driver slots per garage, counting hires that are waiting to be saved
  const freeSlots = () => cur.data.garages.filter((g) => g.status).map((g) => ({ ...g, free: g.capacity - g.drivers - [...pending.values()].flat().filter((a) => a.do === "hire_driver" && a.garage === g.id).length })).filter((g) => g.free > 0);
  const action = (x) => {
    const hireQ = pending.get("hire:" + x.id), fireQ = pending.get("fire:" + x.id);
    if (hireQ) {
      const g = cur.data.garages.find((y) => y.id === hireQ.garage);
      return h("span", { class: "pendingnote" }, t("Will be hired in {a}", g ? cityNm(g.id.split(".").pop(), g.city) : ""), h("button", { class: "x", title: "Cancel", onclick: () => { unqueue("hire:" + x.id); draw(); } }, "×"));
    }
    if (fireQ) return h("span", { class: "pendingnote" }, "Will be dismissed", h("button", { class: "x", title: "Cancel", onclick: () => { unqueue("fire:" + x.id); draw(); } }, "×"));
    if (x.hired) return h("button", { class: "ghost small", onclick: () => { queue("fire:" + x.id, { do: "fire_driver", id: x.id }); draw(); } }, "Dismiss");
    const slots = freeSlots();
    const sel = h("select", { onchange: () => { if (sel.value) { queue("hire:" + x.id, { do: "hire_driver", id: x.id, garage: sel.value }); draw(); } } },
      h("option", { value: "" }, slots.length ? "Hire in…" : "No free slot"),
      slots.map((g) => h("option", { value: g.id }, t("{a} ({b} free)", cityNm(g.id.split(".").pop(), g.city), g.free))));
    sel.disabled = !slots.length;
    return sel;
  };
  const draw = () => {
    const f = drvFilter.toLowerCase();
    const list = d.filter((x) => (drvView === "all" || x.status === drvView) && (!f || x.name.toLowerCase().includes(f) || x.home.toLowerCase().includes(f)));
    const pages = Math.max(1, Math.ceil(list.length / PER));
    drvPage = Math.min(drvPage, pages - 1);
    pager.textContent = tr(`${list.length} drivers · page ${drvPage + 1} of ${pages}`);
    segBox.replaceChildren(seg([["hired", `Hired (${count("hired")})`], ["offer", `Offered by agencies (${count("offer")})`], ["pool", `Reserve (${count("pool")})`], ["all", `All (${d.length})`]], drvView, (k) => { drvView = k; drvPage = 0; draw(); }));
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
      }),
      h("td", {}, action(x)))));
    if (!list.length) body.append(h("tr", {}, h("td", { class: "dim", colSpan: 10 }, drvView === "hired" ? "You have not hired any drivers yet. Pick one from the agencies or the reserve." : "No drivers match.")));
  };
  const search = h("input", { type: "search", class: "search", placeholder: "Search name or home city", value: drvFilter, oninput: () => { drvFilter = search.value; drvPage = 0; draw(); } });
  const step = (n) => () => { drvPage = Math.max(0, drvPage + n); draw(); };
  draw();
  return h("div", {},
    note("Drivers you have hired work for your company. The agencies offer some drivers, and the rest wait in a reserve. You can hire any of them into a garage with a free driver slot, dismiss hired ones, and change anyone's skills. Your own skills are on the Profile tab."),
    h("p", { class: "explain warn" }, newTag(), " Hiring and dismissing follow how the game stores drivers, but have not been tried in the game yet. Try it on a copy of your save first."),
    h("div", { class: "row" }, segBox, search),
    h("div", { class: "row" },
      h("button", { disabled: pending.has("drivers_max") || d.every((x) => x.skills.every(([k, v]) => v >= (k === "adr" ? 63 : 6))), title: "Sets every driver's skills to the maximum", onclick: () => { queue("drivers_max", { do: "max_all_drivers" }); toast("All drivers set to max skills"); render(); } }, "Max all drivers ", newTag()),
      h("button", { class: "ghost", onclick: step(-1) }, "‹"), h("button", { class: "ghost", onclick: step(1) }, "›"), pager),
    h("table", {}, h("thead", {}, h("tr", {}, h("th", {}, "Name"), h("th", {}, "Home"), h("th", {}, "Truck"), ...Object.values(SKILLS).map((n) => h("th", { title: n }, n.split(" ")[0])), h("th", {}, "Hire"))), body));
}

async function backupsTab() {
  const list = await invoke("list_backups", { dir: cur.dir });
  if (!list.length) return h("p", { class: "dim" }, "No backups yet. One is made automatically each time you save.");
  return h("table", {}, h("tbody", {}, list.map((n) => {
    const ts = +n.split("-").pop();
    return h("tr", {}, h("td", {}, new Date(ts > 1e12 ? ts : ts * 1000).toLocaleString()),
      h("td", {}, h("button", { class: "ghost", onclick: async () => {
        if (!confirm(tr("Restore this backup? Your current save is kept as a new backup."))) return;
        try {
          await invoke("restore_backup", { dir: cur.dir, name: n });
          cur.data = await invoke("load_save", { dir: cur.dir });
          marketCache = null;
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
    marketCache = null;
    clearPending();
    toast("Saved. A backup was kept next to the save.");
    render();
  } catch (e) {
    toast(String(e), true);
  }
};

setLang(initialLang(), false).then(() => scan()).then(() => new Promise((r) => (document.readyState === "complete" ? r() : addEventListener("load", r)))).then(async () => {
  // screenshots with the sample data: ?shot=<tab> opens the first save on that tab; shot=settings / help opens that dialog
  const shot = window.__TAURI__.mock && new URLSearchParams(location.search).get("shot");
  if (!shot) return;
  $("ver").textContent = "v0.9.3"; document.querySelector(".wctl").hidden = false;
  const th = new URLSearchParams(location.search).get("theme");
  if (th) setTheme(th);
  if (shot === "home") return;
  const p = profilesCache.find((x) => x.saves.length);
  await openSave(p, p.saves[0], document.createElement("button"));
  await new Promise((r) => setTimeout(r, 700)); // let the save finish its first render
  if (TABS[shot]) { tab = shot; await render(); }
  else if (shot === "settings") openSettings();
  else if (shot === "help") openHelp();
  else if (shot === "update") { offerUpdate("1.0.0", false, SAMPLE_NOTES); $("update").click(); }
  else if (shot === "parts") { tab = "trucks"; await render(); openParts(cur.data.vehicles.find((v) => v.kind === "truck")); }
});

// ---------- updates ----------
const SAMPLE_NOTES = ["- A pop-up now tells you when a new version is ready.", "- One Check for updates button in Settings.", "- Small fixes."].join("\n");
// A button appears in the top bar when a newer release exists. It opens a small dialog, then downloads, installs and restarts.
function offerUpdate(v, preview = false, notes = "") {
  const b = $("update");
  b.hidden = false;
  b.replaceChildren(ic("refresh", 14), `${tr("Update to")} ${v}`);
  b.classList.add("has-update");
  const openIt = () => {
    if (document.getElementById("modal")) return;
    const close = () => document.getElementById("modal")?.remove();
    const status = h("p", { class: "dim" }, "");
    const bar = h("div", { class: "upbar", hidden: true }, h("i", {}));
    const go = h("button", { onclick: async () => {
      go.disabled = true; later.disabled = true; bar.hidden = false;
      status.replaceChildren(tr("Downloading and installing… the program restarts by itself when it is done."));
      if (preview) { setTimeout(() => { bar.hidden = true; status.replaceChildren("Preview only: nothing was downloaded or installed."); go.disabled = false; later.disabled = false; }, 3500); return; }
      try { await invoke("install_update"); } catch (e) { status.replaceChildren(String(e)); bar.hidden = true; go.disabled = false; later.disabled = false; }
    } }, ic("check", 14), "Update and restart");
    const later = h("button", { class: "ghost", onclick: close }, "Later");
    const skip = h("button", { class: "ghost", title: "Do not show this pop-up again for this version. The button in the top bar stays.", onclick: () => { try { localStorage.setItem("tse-skip", v); } catch {} close(); } }, "Skip this version");
    document.body.append(h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
      dlg("Update available", `TruckWright ${v}`, [
        notes.trim() && h("div", { class: "dsec" },
          h("div", { class: "dlabel" }, "What's new"),
          h("ul", { class: "notes" }, notes.split(/\r?\n/).map((l) => l.trim()).filter(Boolean).map((l) => h("li", {}, l.replace(/^[-*]\s+/, "").replace(/\*\*/g, ""))))),
        h("div", { class: "dsec" },
          h("div", { class: "dlabel" }, "What happens"),
          h("p", {}, `${tr("You have version")} ${$("ver").textContent.replace(/^v/, "") || "?"}. ${tr("Version")} ${v} ${tr("is ready.")}`),
          h("p", { class: "dim" }, "The update is downloaded, checked against the project's signature, installed, and the program restarts. Your saves and settings are not touched."),
          h("p", {}, h("a", { href: "#", class: "ext", onclick: (e) => { e.preventDefault(); invoke("open_link", { url: "https://github.com/JeelDadhania/Truck-Save-Editor/releases/latest" }).catch((err) => toast(String(err), true)); } }, "See all releases"))),
        status, bar], close, { foot: [skip, later, go] })));
  };
  b.onclick = openIt;
  // pop the dialog up by itself once the window is ready, unless this version was skipped
  if (!preview && localStorage.getItem("tse-skip") !== v) setTimeout(openIt, 300);
  if (preview) openIt();
}
const UPDATE_EVERY = 3 * 60 * 1000, UPDATE_GAP = 60 * 1000, UPDATE_RETRY = [5000, 15000, 30000];
let lastLook = 0, offeredVersion = null;
let failedLooks = 0;
async function lookForUpdate() {
  if (JSON.parse(localStorage.getItem("tse-settings") || "{}").autoCheck === false) return;
  if (Date.now() - lastLook < UPDATE_GAP) return; // switching windows must not ask GitHub again and again
  lastLook = Date.now();
  const began = performance.now(), took = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;
  try {
    const u = await rawInvoke("check_update");
    // written to the log, so a late notice can be explained afterwards
    logEvent("info", `update check: ${u ? u.version + " is available" : "up to date"} (${took()})`);
    failedLooks = 0;
    if (u && u.version !== offeredVersion) { offeredVersion = u.version; offerUpdate(u.version, false, u.notes); }
  } catch (e) {
    // offline, or the network is not up yet right after start: try again shortly, then at the usual pace
    logEvent("warn", `update check failed after ${took()}: ${e}`);
    const wait = UPDATE_RETRY[failedLooks++];
    if (wait) setTimeout(() => { lastLook = 0; lookForUpdate(); }, wait);
  }
}

if (!window.__TAURI__.mock) {
  window.__TAURI__.app?.getVersion().then((v) => ($("ver").textContent = "v" + v));
  // look at start, then every few minutes and when the window is used again, so a release that appears while
  // the program is open is not missed until the next start
  lookForUpdate();
  setInterval(lookForUpdate, UPDATE_EVERY);
  addEventListener("focus", lookForUpdate);
  addEventListener("online", () => { lastLook = 0; lookForUpdate(); });
} else if (new URLSearchParams(location.search).get("update")) {
  // preview of the update flow with sample data
  setTimeout(() => { $("ver").textContent = "v0.9.1"; offerUpdate(new URLSearchParams(location.search).get("update"), false, SAMPLE_NOTES); }, 300);
}

// ---------- header tools (the old tool's Open Folder and Decrypt) ----------
$("openf").onclick = () => cur && invoke("open_folder", { path: cur.dir }).catch((e) => toast(String(e), true));
$("decrypt").onclick = async () => {
  if (!cur) return;
  try { toast("Readable copy saved: " + (await invoke("export_readable", { dir: cur.dir }))); } catch (e) { toast(String(e), true); }
};
// Development builds only: Ctrl+Shift+U shows the update pop-up with a made-up version, so it can be looked at without a release.
invoke("is_debug").then((dev) => {
  if (dev) addEventListener("keydown", (e) => { if (e.ctrlKey && e.shiftKey && e.code === "KeyU") offerUpdate("9.9.9", true, SAMPLE_NOTES); });
}).catch(() => {});
