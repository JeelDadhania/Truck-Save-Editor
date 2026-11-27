// ---- Truck parts editor: see every part, swap or remove tuning, copy a setup to another truck ----
async function openParts(x) {
  let v;
  try { v = await invoke("get_parts", { dir: cur.dir, id: x.id }); } catch (e) { return toast(String(e), true); }
  const key = (kind, a) => `${kind}:${x.id}:${a}`;
  const close = () => { document.getElementById("modal")?.remove(); render(); };
  const body = h("div", { class: "partsbody" });

  const money = (n) => (n ? fmtMoney(n) : "");
  const optLabel = (o) => `${o.name}${o.seen > 1 ? ` · on ${o.seen} trucks` : ""}${o.value ? ` · ${money(o.value)}` : ""}`;
  const installed = new Set(v.parts.map((p) => p.slot));

  // what is waiting to be saved for this truck
  const removed = (p) => pending.has(key("partrm", p.id));
  const chosen = (slot) => pending.get(key("partset", slot))?.path;

  function row(p) {
    const gone = removed(p);
    const picked = chosen(p.slot);
    const opts = v.options[p.slot] || [];
    let control = null;
    if (p.swappable && !gone && opts.length > 1) {
      const sel = h("select", { onchange: () => {
        if (sel.value === p.path) unqueue(key("partset", p.slot)); else queue(key("partset", p.slot), { do: "set_part", id: x.id, slot: p.slot, path: sel.value });
        draw();
      } }, opts.map((o) => h("option", { value: o.path, selected: o.path === (picked || p.path) }, optLabel(o))));
      control = sel;
    }
    return h("div", { class: "partrow" + (gone ? " gone" : "") + (picked && picked !== p.path ? " changed" : "") },
      h("div", { class: "pslot" }, p.slot_name),
      h("div", { class: "pname" }, control || h("span", {}, p.name, p.value ? h("small", { class: "dim" }, "  " + money(p.value)) : "")),
      p.removable && (gone
        ? h("button", { class: "ghost small", onclick: () => { unqueue(key("partrm", p.id)); draw(); } }, "Undo")
        : h("button", { class: "ghost small", onclick: () => { queue(key("partrm", p.id), { do: "remove_part", id: x.id, part: p.id }); unqueue(key("partset", p.slot)); draw(); } }, "Remove")));
  }

  function addRow() {
    // slots other trucks of this model have, that this truck does not (or whose part is being removed)
    const free = Object.keys(v.options).filter((s) => s.startsWith("accessory/") && (!installed.has(s) || v.parts.some((p) => p.slot === s && removed(p))));
    if (!free.length) return h("p", { class: "dim" }, "Every tuning slot that other trucks of this model use is already filled.");
    const slotSel = h("select", {}, free.map((s) => h("option", { value: s }, slotTitleJs(s))));
    const partSel = h("select", {});
    const fill = () => partSel.replaceChildren(...v.options[slotSel.value].map((o) => h("option", { value: o.path }, optLabel(o))));
    slotSel.onchange = fill; fill();
    return h("div", { class: "addpart" }, slotSel, partSel,
      h("button", { class: "small", onclick: () => { queue(key("partset", slotSel.value), { do: "set_part", id: x.id, slot: slotSel.value, path: partSel.value }); toast("Part will be added when you save"); draw(); } }, "Add part"));
  }

  function draw() {
    const by = (g) => v.parts.filter((p) => p.group === g);
    const sec = (title, parts, hint) => parts.length ? h("section", {}, h("h3", {}, title, hint && h("small", { class: "dim" }, "  " + hint)), parts.map(row)) : null;
    body.replaceChildren(
      sec("Engine, transmission and lights", by("core"), "Engine and transmission can be swapped"),
      sec(`Tuning parts (${by("tuning").length})`, by("tuning")),
      h("section", {}, h("h3", {}, "Add a part"), addRow()),
      sec("Wheels and tyres", by("wheels"), "Changed as a set, so copy a whole setup to change them"),
      sec("Paint", by("paint")),
      sec("Other", by("other")));
    count.textContent = [...pending.keys()].filter((k) => k.startsWith("partrm:" + x.id) || k.startsWith("partset:" + x.id)).length + " part changes waiting";
  }

  const count = h("span", { class: "dim" });
  const copyBtn = h("button", { class: "ghost", onclick: async () => {
    try { await navigator.clipboard.writeText(await invoke("copy_parts", { dir: cur.dir, id: x.id })); toast("Truck setup copied. Open another truck of the same model and paste it."); } catch (e) { toast(String(e), true); }
  } }, "Copy this truck's setup");
  const paste = (scope, label, title) => h("button", { class: "ghost", title, onclick: async () => {
    try {
      const data = await navigator.clipboard.readText();
      queue(key("partspaste", scope), { do: "paste_parts", id: x.id, data, scope });
      toast(`${label} will be pasted when you save`);
      draw();
    } catch (e) { toast("Could not read the clipboard: " + e, true); }
  } }, label);

  const modal = h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    h("div", { class: "dialog wide" },
      h("div", { class: "vhead" }, h("div", {}, h("h2", {}, v.model_name), h("small", { class: "dim" }, `${x.plate || "no plate"} · ${v.parts.length} parts`)), h("button", { class: "ghost", onclick: close }, "Close")),
      h("p", { class: "explain" }, "Swap or remove parts here, or copy this truck's whole setup onto another truck of the same model, even in another save. Nothing changes until you press Save changes."),
      h("div", { class: "row tight" }, copyBtn,
        paste("whole", "Paste whole setup", "Replaces engine, transmission, chassis, cabin, wheels, tuning and paint with the copied truck's"),
        paste("tuning", "Paste tuning only", "Replaces only the tuning parts. Needs the same chassis and cabin"), count),
      body));
  document.body.append(modal);
  draw();
}

// readable slot name for the "add part" list (same idea as the backend's)
function slotTitleJs(slot) {
  const map = { f: "Front", r: "Rear", s: "Side", l: "Left", chs: "chassis", cab: "cab", wnd: "window", trlr: "trailer", bck: "back", bgr: "background", glss: "glass", intlight: "interior light", codrv: "Co-driver", drv: "Driver", hndl: "handle", mid: "middle" };
  const s = slot.split("/").pop().split("_").map((t) => map[t] ?? t).join(" ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}
