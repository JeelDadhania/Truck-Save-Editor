// ---- Truck parts editor: see every part, swap or remove tuning, copy a setup to another truck ----
// Everything here is a preview: changes wait in the queue until you press Save changes, and can be undone.
async function openParts(x) {
  let v;
  try { v = await invoke("get_parts", { dir: cur.dir, id: x.id }); } catch (e) { return toast(String(e), true); }
  const key = (kind, a) => `${kind}:${x.id}:${a}`;
  const close = () => { document.getElementById("modal")?.remove(); render(); };
  const body = h("div", { class: "partsbody" });

  const money = (n) => (n ? fmtMoney(n) : "");
  const optLabel = (o) => `${o.name}${o.seen > 1 ? ` · ${t("on {a} trucks", o.seen)}` : ""}${o.value ? ` · ${money(o.value)}` : ""}`;
  const installed = new Set(v.parts.map((p) => p.slot));
  const optionAt = (slot, path) => (v.options[slot] || []).find((o) => o.path === path);

  // what is waiting to be saved for this truck
  const removed = (p) => pending.has(key("partrm", p.id));
  const chosen = (slot) => pending.get(key("partset", slot))?.path;
  const pasted = () => ["whole", "tuning"].find((s) => pending.has(key("partspaste", s)));
  const ownEdits = () => [...pending.keys()].filter((k) => k.startsWith(`partrm:${x.id}:`) || k.startsWith(`partset:${x.id}:`));

  function row(p) {
    const gone = removed(p), picked = chosen(p.slot), locked = !!pasted();
    const opts = v.options[p.slot] || [];
    const pickedName = picked && picked !== p.path ? optionAt(p.slot, picked)?.name : null;
    let control = null;
    if (p.swappable && !gone && !locked && opts.length > 1) {
      const sel = h("select", { onchange: () => {
        if (sel.value === p.path) unqueue(key("partset", p.slot)); else queue(key("partset", p.slot), { do: "set_part", id: x.id, slot: p.slot, path: sel.value });
        draw();
      } }, opts.map((o) => h("option", { value: o.path, selected: o.path === (picked || p.path) }, optLabel(o))));
      control = sel;
    }
    const label = pickedName ? h("span", {}, pickedName, h("small", { class: "dim" }, "  " + t("(was {a})", p.name))) : h("span", {}, p.name, p.value ? h("small", { class: "dim" }, "  " + money(p.value)) : "");
    return h("div", { class: "partrow" + (gone ? " gone" : "") + (pickedName ? " changed" : "") },
      h("div", { class: "pslot" }, p.slot_name),
      h("div", { class: "pname" }, control || label),
      p.removable && !locked && (gone
        ? h("button", { class: "ghost small", onclick: () => { unqueue(key("partrm", p.id)); draw(); } }, "Put back")
        : h("button", { class: "ghost small", onclick: () => { queue(key("partrm", p.id), { do: "remove_part", id: x.id, part: p.id }); unqueue(key("partset", p.slot)); draw(); } }, "Remove")));
  }

  // parts that will be added into slots that are empty now
  function addedRows() {
    return Object.keys(v.options).filter((s) => !installed.has(s) && pending.has(key("partset", s))).map((slot) => {
      const o = optionAt(slot, pending.get(key("partset", slot)).path);
      return h("div", { class: "partrow changed" }, h("div", { class: "pslot" }, slotTitleJs(slot)), h("div", { class: "pname" }, (o?.name || "New part"), h("small", { class: "dim" }, "  will be added")),
        h("button", { class: "ghost small", onclick: () => { unqueue(key("partset", slot)); draw(); } }, "Take back"));
    });
  }

  function addRow() {
    if (pasted()) return null;
    // slots other trucks of this model have, that this truck does not (or whose part you are removing) and that are not already being filled
    const free = Object.keys(v.options).filter((s) => s.startsWith("accessory/") && !pending.has(key("partset", s)) && (!installed.has(s) || v.parts.some((p) => p.slot === s && removed(p))));
    if (!free.length) return h("p", { class: "dim" }, "Every tuning slot that other trucks of this model use is filled.");
    const slotSel = h("select", {}, free.map((s) => h("option", { value: s }, slotTitleJs(s) + (installed.has(s) ? "  " + tr("(removed)") : ""))));
    const partSel = h("select", {});
    const fill = () => partSel.replaceChildren(...v.options[slotSel.value].map((o) => h("option", { value: o.path }, optLabel(o))));
    slotSel.onchange = fill; fill();
    return h("div", { class: "addpart" }, slotSel, partSel,
      h("button", { class: "small", onclick: () => {
        const slot = slotSel.value, path = partSel.value;
        const old = v.parts.find((p) => p.slot === slot && removed(p));
        if (old) {
          unqueue(key("partrm", old.id)); // removed, then added back or replaced: one clean change
          if (old.path !== path) queue(key("partset", slot), { do: "set_part", id: x.id, slot, path });
        } else queue(key("partset", slot), { do: "set_part", id: x.id, slot, path });
        draw();
      } }, "Add part"));
  }

  function draw() {
    const by = (g) => v.parts.filter((p) => p.group === g);
    const sec = (title, parts, hint, extra) => (parts.length || (extra && extra.length)) ? h("section", {}, h("h3", {}, title, hint && h("small", { class: "dim" }, "  " + hint)), parts.map(row), extra || []) : null;
    const pa = pasted();
    body.replaceChildren(...[
      pa && h("div", { class: "pastebanner" },
        h("span", {}, pa === "whole" ? "The copied setup will replace this truck's parts (everything except the model). " : "The copied tuning will replace this truck's tuning parts. "),
        h("button", { class: "ghost small", onclick: () => { unqueue(key("partspaste", pa)); draw(); } }, "Take back")),
      sec("Engine, transmission and lights", by("core"), "Engine and transmission can be swapped"),
      sec(`Tuning parts (${by("tuning").length})`, by("tuning"), null, addedRows()),
      h("section", {}, h("h3", {}, "Add a part"), addRow()),
      sec("Wheels and tyres", by("wheels"), "Changed as a set, so copy a whole setup to change them"),
      sec("Paint", by("paint")),
      sec("Other", by("other"))].filter(Boolean));
    const n = ownEdits().length + (pa ? 1 : 0);
    count.textContent = tr(n ? `${n} change${n > 1 ? "s" : ""} waiting for Save` : "No changes yet");
    resetBtn.hidden = n === 0;
    wholeBtn.disabled = !!pa; tuningBtn.disabled = !!pa;
  }

  const count = h("span", { class: "dim" });
  const resetBtn = h("button", { class: "ghost small undo", hidden: true, onclick: () => {
    [...pending.keys()].filter((k) => k.startsWith(`partrm:${x.id}:`) || k.startsWith(`partset:${x.id}:`) || k.startsWith(`partspaste:${x.id}:`)).forEach((k) => pending.delete(k));
    refreshApply(); draw();
  } }, "Undo all parts changes");
  const copyBtn = h("button", { class: "ghost", onclick: async () => {
    try { await navigator.clipboard.writeText(await invoke("copy_parts", { dir: cur.dir, id: x.id })); toast("Truck setup copied. Open another truck of the same model and paste it."); } catch (e) { toast(String(e), true); }
  } }, "Copy this truck's setup");
  const paste = (scope, label, title) => h("button", { class: "ghost", title, onclick: async () => {
    try {
      const data = await navigator.clipboard.readText();
      ownEdits().forEach((k) => pending.delete(k)); // a paste replaces earlier single-part edits
      queue(key("partspaste", scope), { do: "paste_parts", id: x.id, data, scope });
      draw();
    } catch (e) { toast("Could not read the clipboard: " + e, true); }
  } }, label);
  const wholeBtn = paste("whole", "Paste whole setup", "Replaces engine, transmission, chassis, cabin, wheels, tuning and paint with the copied truck's");
  const tuningBtn = paste("tuning", "Paste tuning only", "Replaces only the tuning parts. Needs the same chassis and cabin");

  const modal = h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    h("div", { class: "dialog wide" },
      h("div", { class: "vhead" }, h("div", {}, h("h2", {}, v.model_name), h("small", { class: "dim" }, `${x.plate || tr("no plate")} · ${v.parts.length} ${tr("parts")}`)), h("button", { class: "ghost", onclick: close }, "Close")),
      h("p", { class: "explain" }, "Swap or remove parts, or copy this truck's whole setup onto another truck of the same model, even in another save. Changes are only a preview until you press Save changes. Removed something by mistake? Use Put back."),
      h("div", { class: "row tight" }, copyBtn, wholeBtn, tuningBtn, count, resetBtn),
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
