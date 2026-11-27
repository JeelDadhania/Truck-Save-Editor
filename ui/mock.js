// Sample backend so the UI can be previewed in a normal browser. Not used inside the real app.
if (!window.__TAURI__) {
  const db = {
    overview: { money: 1250000, xp: 48200, loan_limit: 1500000, total_distance: 84210,
      skills: [["adr", 7], ["long_dist", 4], ["heavy", 3], ["fragile", 5], ["urgent", 2], ["mechanical", 6]] },
    vehicles: [
      { id: "t1", kind: "truck", plate: "GJ 05 AB 1234", current: true, fuel: 0.42, engine: 0.18, transmission: 0.1, cabin: 0.25, chassis: 0.3, odometer: 123456 },
      { id: "t2", kind: "truck", plate: "HELLO", current: false, fuel: 0.9, engine: 0.02, transmission: 0.0, cabin: 0.0, chassis: 0.05, odometer: 5120 },
      { id: "tr1", kind: "trailer", plate: "TR 4412", current: true, fuel: null, engine: 0, transmission: 0, cabin: 0, chassis: 0.22, odometer: 90210 },
    ],
    garages: [
      { id: "g1", city: "berlin", status: 3, size: "Large" }, { id: "g2", city: "paris", status: 2, size: "Small" },
      { id: "g3", city: "rome", status: 6, size: "Tiny" }, { id: "g4", city: "madrid", status: 0, size: "Not owned" },
    ],
    drivers: Array.from({ length: 60 }, (_, i) => ({
      id: "d" + i, home: ["berlin", "paris", "roma", "madrid", "warszawa", "praha"][i % 6],
      skills: [["adr", i % 3 ? 0 : 7], ["long_dist", i % 7], ["heavy", i % 5], ["fragile", 0], ["urgent", i % 4], ["mechanical", i % 6]],
    })),
    backups: ["game.sii.backup-1795793000", "game.sii.backup-1795790000"],
  };
  const names = "Berlin,Paris,Roma,Madrid,Amsterdam,Vienna,Prague,Warsaw,Lisbon,Oslo,Stockholm,Helsinki,Dublin,Brussels,Bern,Athens,Sofia,Budapest,Zagreb,Riga".split(",");
  db.cities = names.map((n, i) => ({ id: n.toLowerCase(), name: n, country: ["germany", "france", "italy", "spain"][i % 4], game: "ETS2", visited: i % 3 === 0, count: i % 3 === 0 ? 2 : 0 }));
  const size = { 0: "Not owned", 6: "Tiny", 2: "Small", 3: "Large" };
  const folders = [];
  const handlers = {
    get_folders: () => structuredClone(folders),
    add_folder: ({ path, game }) => { folders.push({ path, game }); },
    remove_folder: ({ path }) => { folders.splice(folders.findIndex((f) => f.path === path), 1); },
    scan_profiles: () => [...folders.map((f, i) => ({ game: f.game, name: "Backup Profile " + (i + 1), path: f.path, steam: false, custom: true, saves: [{ dir: "s1", name: "autosave", modified: Date.now() / 1000 - 600 }] })), { game: "ETS2", name: "Sample Driver", path: "x", steam: true, custom: false, saves: [{ dir: "s1", name: "quicksave", modified: Date.now() / 1000 - 7200 }, { dir: "s2", name: "autosave", modified: Date.now() / 1000 - 90000 }] }],
    load_save: () => structuredClone({ overview: db.overview, vehicles: db.vehicles, garages: db.garages, drivers: db.drivers }),
    get_cities: () => structuredClone(db.cities),
    profile_info: () => ({ name: "Sample Driver", company: "Sample Logistics", creation_time: 1700000000 }),
    rename_profile: () => "x", clone_profile: () => "x", set_company: () => null,
    fix_save_format: () => 'config.cfg',
    list_backups: () => db.backups,
    restore_backup: () => null,
    apply_edits: ({ actions }) => {
      for (const a of actions) {
        const v = db.vehicles.find((x) => x.id === a.id);
        if (a.do === "set_money") db.overview.money = a.value;
        else if (a.do === "set_xp") db.overview.xp = a.value;
        else if (a.do === "set_loan_limit") db.overview.loan_limit = a.value;
        else if (a.do === "set_skill") db.overview.skills.find((s) => s[0] === a.key)[1] = a.value;
        else if (a.do === "repair_all") db.vehicles.forEach((x) => Object.assign(x, { engine: 0, transmission: 0, cabin: 0, chassis: 0 }));
        else if (a.do === "repair" && v) Object.assign(v, { engine: 0, transmission: 0, cabin: 0, chassis: 0 });
        else if (a.do === "refuel" && v) v.fuel = 1;
        else if (a.do === "set_plate" && v) v.plate = a.text;
        else if (a.do === "set_visited") db.cities.filter((c) => a.ids.includes(c.id)).forEach((c) => (c.visited = a.visited));
        else if (a.do === "set_visited_all") db.cities.forEach((c) => (c.visited = a.visited));
        else if (a.do === "upgrade_garage") { const g = db.garages.find((x) => x.id === a.id); g.status = a.status; g.size = size[a.status]; }
        else if (a.do === "max_all_drivers") db.drivers.forEach((d) => d.skills.forEach((k) => (k[1] = k[0] === "adr" ? 63 : 6)));
        else if (a.do === "set_driver_skill") db.drivers.find((x) => x.id === a.id).skills.find((s) => s[0] === a.key)[1] = a.value;
      }
      db.backups.unshift("game.sii.backup-" + Date.now());
      return handlers.load_save();
    },
  };
  window.__TAURI__ = { dialog: { open: async () => 'Z:/Backups/ETS2 profiles' }, core: { invoke: async (cmd, args) => handlers[cmd](args) }, mock: true };
}
