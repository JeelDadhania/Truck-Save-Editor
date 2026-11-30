// ---- Profile settings (copy / export / import) and the Help window ----

// ---------- profile settings: the old tool's "import / export settings" ----------
const SETTING_LABELS = { "config.cfg": "Game options", "config_local.cfg": "Local options (this computer)", "controls.sii": "Controls" };
const settingLabel = (f) => tr(SETTING_LABELS[f.name] || "") || (f.name.startsWith("gearbox_") ? tr("Shifter layout:") + " " + f.name.slice(8, -4).replace(/_/g, " ") : f.name);

async function settingsCard(p) {
  const files = await invoke("settings_files", { path: p.path }).catch(() => []);
  const boxes = files.map((f) => ({ f, c: h("input", { type: "checkbox", class: "chk", checked: true }) }));
  const picked = () => boxes.filter((b) => b.c.checked).map((b) => b.f.name);
  const others = (typeof profilesCache !== "undefined" ? profilesCache : []).filter((x) => x.path !== p.path && x.game === p.game);
  const target = h("select", {}, h("option", { value: "" }, others.length ? "Copy to profile…" : "No other profile"), others.map((x) => h("option", { value: x.path }, x.name)));
  target.disabled = !others.length;
  const act = async (fn, okText) => { try { const n = await fn(); toast(`${tr(okText)} (${n} file${n === 1 ? "" : "s"}). ${tr("Old files were kept as backups.")}`); } catch (e) { toast(String(e), true); } };
  const copyBtn = h("button", { onclick: () => {
    if (!picked().length) return toast("Tick at least one file", true);
    if (!target.value) return toast("Choose the profile to copy to", true);
    if (!confirm(tr(`Replace these settings in the other profile?\n\n${picked().join("\n")}\n\nClose the game first. The old files are kept as backups.`))) return;
    act(() => invoke("copy_settings", { from: p.path, to: target.value, names: picked() }), "Settings copied");
  } }, "Copy");
  const exportBtn = h("button", { class: "ghost", onclick: async () => {
    if (!picked().length) return toast("Tick at least one file", true);
    const zip = await window.__TAURI__.dialog.save({ title: "Save settings as a zip file", defaultPath: `${p.name}-settings.zip`, filters: [{ name: "Zip file", extensions: ["zip"] }] });
    if (zip) act(() => invoke("export_settings", { path: p.path, names: picked(), zip }), "Settings exported");
  } }, "Export to a file…");
  const importBtn = h("button", { class: "ghost", onclick: async () => {
    const zip = await window.__TAURI__.dialog.open({ title: "Choose a settings zip file", filters: [{ name: "Zip file", extensions: ["zip"] }] });
    if (!zip) return;
    try { importDialog(p, zip, await invoke("zip_settings", { zip })); } catch (e) { toast(String(e), true); }
  } }, "Import from a file…");
  return h("div", { class: "card wide2" }, h("span", {}, "Settings and controls"),
    files.length ? h("div", { class: "setfiles" }, boxes.map((b) => h("label", { class: "inline" }, b.c, ` ${settingLabel(b.f)}`))) : h("small", { class: "dim" }, "This profile has no settings files yet."),
    h("div", { class: "row tight" }, target, copyBtn),
    h("div", { class: "row tight" }, exportBtn, importBtn),
    h("small", { class: "dim" }, "Copy your controls and options to another profile, or move them to another computer with a zip file."));
}

function importDialog(p, zip, found) {
  if (!found.length) return toast("That zip file has no settings files in it", true);
  const boxes = found.map((f) => ({ f, c: h("input", { type: "checkbox", class: "chk", checked: true }) }));
  const close = () => document.getElementById("modal")?.remove();
  document.body.append(h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    dlg("Import settings", `${tr("Into profile")} ${p.name}`, [
      h("p", { class: "dim" }, tr("Close the game first. Existing files are kept as backups.")),
      dsec("Files to import", h("div", { class: "setfiles" }, boxes.map((b) => h("label", { class: "inline" }, b.c, ` ${settingLabel(b.f)}`))))],
      close, { foot: [
        h("button", { onclick: async () => {
          const names = boxes.filter((b) => b.c.checked).map((b) => b.f.name);
          if (!names.length) return toast("Tick at least one file", true);
          try { const n = await invoke("import_settings", { zip, to: p.path, names }); close(); toast(`${tr("Imported")} ${n} ${tr(n === 1 ? "file" : "files")}. ${tr("Old files were kept as backups.")}`); } catch (e) { toast(String(e), true); }
        } }, "Import"),
        h("button", { class: "ghost", onclick: close }, "Cancel")] })));
}

// ---------- Help: About, how to use, updates ----------
const LINKS = {
  project: "https://github.com/JeelDadhania/Truck-Save-Editor",
  issues: "https://github.com/JeelDadhania/Truck-Save-Editor/issues",
  original: "https://github.com/LIPtoH/TS-SE-Tool",
  scs: "https://forum.scssoft.com",
  artcraft: "https://github.com/storytold/craft-launcher",
  newissue: "https://github.com/JeelDadhania/Truck-Save-Editor/issues/new",
};

function openHelp(startTab = "about") {
  let tab = startTab;
  const close = () => document.getElementById("modal")?.remove();
  const body = h("div", { class: "helpbody" });
  const link = (label, key) => h("a", { href: "#", class: "ext", onclick: (e) => { e.preventDefault(); invoke("open_link", { url: LINKS[key] }).catch((err) => toast(String(err), true)); } }, label);
  const version = () => (window.__TAURI__.app?.getVersion ? window.__TAURI__.app.getVersion() : Promise.resolve("preview"));

  const pages = {
    about: async () => h("div", {},
      h("h2", {}, "Truck Save Editor"),
      h("p", { class: "dim" }, tr("Version") + " " + (await version())),
      h("p", {}, "A fast, modern save editor for Euro Truck Simulator 2 and American Truck Simulator."),
      h("p", { class: "dim" }, "Licensed under the Apache License 2.0."),
      h("div", { class: "linklist" }, link("Project page", "project"), link("Report a problem", "issues"), link("SCS Software forum", "scs")),
      h("h3", {}, "Credits"),
      h("p", {}, "Inspired by TS SE Tool by LIPtoH, which many drivers have used for years. This is a new program written from scratch. It shares no code with the original, and uses its list of city and cargo names."),
      h("div", { class: "linklist" }, link("Original TS SE Tool", "original")),
      h("p", {}, "The look of the interface is inspired by ArtCraft Launcher. No code or artwork from it is used here."),
      h("div", { class: "linklist" }, link("ArtCraft Launcher", "artcraft")),
      h("p", { class: "dim" }, "Euro Truck Simulator 2 and American Truck Simulator are trademarks of SCS Software. This program is not affiliated with or endorsed by SCS Software.")),
    howto: async () => h("div", {},
      h("h2", {}, "How to use"),
      h("ol", { class: "steps" },
        h("li", {}, "Close the game. Saves cannot be edited safely while it is running."),
        h("li", {}, "Pick a profile and a save on the left. Profiles in your Documents folder are found automatically. Use Add folder for any other location."),
        h("li", {}, "Change things on the tabs. Every change is only a preview, shown with a stripe, until you press Save changes."),
        h("li", {}, "Use Undo, Put back or Take back if you change your mind."),
        h("li", {}, "Press Save changes. A backup of the save is made first. The Backups tab restores any earlier version."),
        h("li", {}, "Start the game and load the edited save.")),
      h("h3", {}, "Good to know"),
      h("ul", { class: "steps" },
        h("li", {}, "Hiring and dismissing drivers has not been checked in the game yet. Try it on a copy of your save."),
        h("li", {}, "Swapping truck parts offers the parts found on other trucks of the same model in your save. To bring in other parts, copy a whole setup from another save."),
        h("li", {}, "With Steam Cloud on, the cloud copy can overwrite your edits. Turn Steam Cloud off for the game first."),
        h("li", {}, "Readable copy writes a plain text version of the save next to it, for checking what is inside."))),
    updates: async () => {
      const out = h("p", { class: "dim" }, "");
      const btn = h("button", {}, "Check for updates");
      const run = async () => {
        btn.disabled = true; out.className = "dim"; out.replaceChildren(tr("Checking…"));
        try {
          if (!window.__TAURI__.mock) {
            const v = await invoke("check_update");
            if (v) {
              out.className = ""; out.replaceChildren(`${tr("Version")} ${v} ${tr("is available.")} `, h("button", { class: "small", onclick: async () => { out.replaceChildren(tr("Installing…")); try { await invoke("install_update"); } catch (e) { out.replaceChildren(String(e)); } } }, "Install and restart"));
            } else { out.replaceChildren(tr("You have the latest version.")); }
          } else out.replaceChildren(tr("You have the latest version."));
        } catch (e) { out.className = "dim"; out.replaceChildren(tr("Could not check for updates. Check your internet connection and try again.") + " (" + String(e).slice(0, 120) + ")"); }
        btn.disabled = false;
      };
      btn.onclick = run;
      return h("div", {}, h("h2", {}, "Updates"), h("p", {}, tr("You are using version") + " " + (await version()) + ". " + tr("The program also checks by itself when it starts.")), btn, out);
    },
  };

  pages.report = async () => {
    const box = h("pre", { class: "logbox" }, tr("Loading…"));
    let text = "";
    try { text = await invoke("read_log"); box.textContent = text; } catch (e) { box.textContent = String(e); }
    const copy = async () => { try { await navigator.clipboard.writeText(text); toast("Report copied. Paste it into the problem report."); } catch { toast("Could not copy. Select the text and copy it.", true); } };
    return h("div", {},
      h("h2", {}, "Report a problem"),
      h("p", {}, "If something goes wrong, the program writes what happened to a small log file on this computer. Nothing is sent anywhere by itself. Copy the report and paste it into a new problem report on the project page."),
      h("p", { class: "dim" }, "The report holds the version, your Windows type, and the last lines of the log. It does not hold your saves, and your Windows user name is removed from paths."),
      h("div", { class: "row tight" },
        h("button", { onclick: copy }, "Copy report"),
        h("button", { class: "ghost", onclick: async () => { await copy(); invoke("open_link", { url: LINKS.newissue }).catch((e) => toast(String(e), true)); } }, "Copy and open problem page"),
        h("button", { class: "ghost", onclick: () => invoke("open_log_folder").catch((e) => toast(String(e), true)) }, "Open log folder")),
      box);
  };
  const tabs = h("nav", { class: "helptabs" });
  async function draw() {
    tabs.replaceChildren(...[["about", "About"], ["howto", "How to use"], ["updates", "Updates"], ["report", "Report a problem"]].map(([k, l]) => h("button", { class: "tab" + (k === tab ? " on" : ""), onclick: () => { tab = k; draw(); } }, l)));
    body.replaceChildren(await pages[tab]());
  }
  document.body.append(h("div", { id: "modal", onclick: (e) => e.target.id === "modal" && close() },
    dlg("Help", "About, how to use, updates", [body], close, { wide: true, headExtra: tabs })));
  draw();
}
