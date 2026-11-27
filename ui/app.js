const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);
const LABELS = { adr: "ADR", long_dist: "Long distance", heavy: "High value cargo", fragile: "Fragile cargo", urgent: "Just-in-time delivery", mechanical: "Ecodriving" };
let current = null; // save folder currently open

function toast(msg, err) {
  const t = $("toast");
  t.textContent = msg;
  t.className = "show" + (err ? " err" : "");
  clearTimeout(toast.t);
  toast.t = setTimeout(() => (t.className = ""), 4000);
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

async function scan() {
  const list = $("profiles");
  list.replaceChildren();
  const profiles = await invoke("scan_profiles");
  if (!profiles.length) list.append(el("p", "tag", "No profiles found"));
  for (const p of profiles) {
    const box = el("div", "profile");
    const head = el("div", null, p.name);
    head.append(el("span", "tag", p.game));
    box.append(head);
    if (!p.saves.length) box.append(el("div", "save", "No saves"));
    for (const s of p.saves) {
      const b = el("button", "save", s.name);
      b.onclick = () => open(p, s, b);
      box.append(b);
    }
    list.append(box);
  }
}

async function open(p, s, btn) {
  try {
    const d = await invoke("load_save", { dir: s.dir });
    current = s.dir;
    document.querySelectorAll(".save.on").forEach((e) => e.classList.remove("on"));
    btn.classList.add("on");
    $("empty").hidden = true;
    $("editor").hidden = false;
    $("crumb").textContent = `${p.game} · ${p.name}`;
    $("title").textContent = s.name;
    $("money").value = d.overview.money;
    $("xp").value = d.overview.xp;
    const box = $("skills");
    box.replaceChildren();
    for (const [k, v] of d.overview.skills) {
      const l = el("label", "card");
      const i = el("input");
      i.type = "number"; i.min = 0; i.value = v; i.dataset.key = k;
      l.append(el("span", null, LABELS[k] || k), i);
      box.append(l);
    }
  } catch (e) {
    toast(String(e), true);
  }
}

$("apply").onclick = async () => {
  if (!current) return;
  const actions = [
    { do: "set_money", value: Math.round(+$("money").value) || 0 },
    { do: "set_xp", value: Math.round(+$("xp").value) || 0 },
    ...[...document.querySelectorAll("#skills input")].map((i) => ({ do: "set_skill", key: i.dataset.key, value: Math.round(+i.value) || 0 })),
  ];
  try {
    await invoke("apply_edits", { dir: current, actions });
    toast("Saved. A backup was kept next to the save.");
  } catch (e) {
    toast(String(e), true);
  }
};

$("rescan").onclick = scan;
scan();
