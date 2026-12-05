// Sample backend so the UI can be previewed in a normal browser. Not used inside the real app.
if (!window.__TAURI__) {
  const wear = (e, t, c, ch) => ({ engine: e, transmission: t, cabin: c, chassis: ch });
  const db = {
    overview: { dealers_unlocked: 2, recruitment_unlocked: 0, city_total: 23, money: 1250000, xp: 48200, loan_limit: 1500000, total_distance: 84210, hq_city: "duisburg", colors: ["#ba3c3c", "#3c82ba", "#ffffff", null, "#2fb36d", null],
      level_steps: [200, 500, 700, 900, 1000, 1100, 1300, 1600, 1700, 2100, 2300, 2600, 2700, 2900, 3000, 3100, 3400, 3700, 4000, 4300, 4600, 4700, 4900, 5200, 5700, 5900, 6000, 6200, 6600, 6800],
      skills: [["adr", 21], ["long_dist", 4], ["heavy", 3], ["fragile", 5], ["urgent", 2], ["mechanical", 6]] },
    vehicles: [
      { id: "t1", kind: "truck", name: "Scania R 2016", detail: "", plate: "DU BU 232", current: false, garage: "Duisburg", garage_id: "garage.duisburg", driver: null, fuel: 0.99, odometer: 20926, wheels: 0.4, ...wear(0.18, 0.1, 0.25, 0.3) },
      { id: "t2", kind: "truck", name: "Volvo FH 2024", detail: "", plate: "KS KG 79", current: false, garage: "Berlin", garage_id: "garage.berlin", driver: "Adam F.", fuel: 0.72, odometer: 799, wheels: 0.05, ...wear(0.02, 0, 0, 0.05) },
      { id: "b1", kind: "truck", bus: true, name: "Bollore Bluebus", detail: "", plate: "KB BS 10", current: false, garage: "Berlin", garage_id: "garage.berlin", driver: null, fuel: 0.6, odometer: 120, wheels: 0, ...wear(0, 0, 0, 0) },
      { id: "c1", kind: "coach", bus: true, name: "MAN Lions 24", detail: "", plate: "KB MN 24", current: false, garage: null, garage_id: null, driver: null, fuel: 0.4, odometer: 812, wheels: 0.1, ...wear(0.05, 0.1, 0.02, 0) },
      { id: "tr1", kind: "trailer", name: "Krone Dryliner", detail: "Dry freighter, 3 axles", plate: "KS TJ 110", cargo: "Acid", cargo_mass: 18400, cargo_damage: 0.12, current: false, garage: "Duisburg", garage_id: "garage.duisburg", driver: null, fuel: null, odometer: 1112, wheels: 0.1, ...wear(0, 0, 0, 0.22) },
      { id: "tr2", kind: "trailer", name: "Krone Coolliner", detail: "Refrigerated, 3 axles", plate: "DU PU 937", cargo: null, cargo_mass: 0, cargo_damage: 0, current: false, garage: null, driver: null, fuel: null, odometer: 0, wheels: 0, ...wear(0, 0, 0, 0) },
    ],
    garages: [
      { id: "garage.berlin", country: "germany", city: "Berlin", code: "D", hq: false, status: 3, size: "Large", capacity: 5, vehicles: 1, drivers: 1, trailers: 0 },
      { id: "garage.duisburg", country: "germany", city: "Duisburg", code: "D", hq: true, status: 3, size: "Large", capacity: 5, vehicles: 1, drivers: 0, trailers: 2 },
      { id: "garage.paris", country: "france", city: "Paris", code: "F", hq: false, status: 2, size: "Small", capacity: 3, vehicles: 0, drivers: 0, trailers: 0 },
      { id: "garage.roma", country: "italy", city: "Roma", code: "I", hq: false, status: 6, size: "Tiny", capacity: 1, vehicles: 0, drivers: 0, trailers: 0 },
      { id: "garage.madrid", country: "spain", city: "Madrid", code: "E", hq: false, status: 0, size: "Not owned", capacity: 0, vehicles: 0, drivers: 0, trailers: 0 },
    ],
    coach: { experience: 2400, distance_km: 812, stops_found: 41, stops_total: 267,
      skills: ["long_duty", "tight_schedule", "satisfaction_decrease", "low_acceleration", "satisfaction_increase", "ecodriving"].map((k, i) => [k, i % 3]),
      services: [{ from_city: "berlin", to_city: "paris", passengers: 38, satisfaction: 0.82, km: 520, reward: 4100, xp: 380 }, { from_city: "duisburg", to_city: "berlin", passengers: 21, satisfaction: 1, km: 292, reward: 1900, xp: 210 }] },
    drivers: Array.from({ length: 60 }, (_, i) => ({
      id: "driver." + i, name: ["Adam F.", "Agnes D.", "Bronislaw E.", "Ian P.", "Cameron S.", "Richard O."][i % 6] + (i > 5 ? " " + i : ""),
      home: i % 3 ? ["Berlin", "Paris", "Roma", "Madrid"][i % 4] : "", hired: i === 1, status: i === 1 ? "hired" : i % 5 === 0 ? "offer" : "pool", truck: i === 1 ? "Volvo FH 2024" : null,
      skills: [["adr", i % 3 ? 0 : 7], ["long_dist", i % 7], ["heavy", i % 5], ["fragile", 0], ["urgent", i % 4], ["mechanical", i % 6]],
    })),
    backups: ["game.sii.backup-1795793000", "game.sii.backup-1795790000"],
  };
  const raw = "Berlin:D:germany,Paris:F:france,Roma:I:italy,Madrid:E:spain,Amsterdam:NL:netherlands,Wien:A:austria,Praha:CZ:czech,Warszawa:PL:poland,Lisboa:P:portugal,Oslo:N:norway,Stockholm:S:sweden,Helsinki:FIN:finland,Dublin:IRL:ireland,Bruxelles:B:belgium,Bern:CH:switzerland,Athina:GR:greece,Sofia:BG:bulgaria,Budapest:H:hungary,Zagreb:HR:croatia,Riga:LV:latvia,Aberdeen:GB:uk,Birmingham:GB:uk,Bratislava:SK:slovakia".split(",");
  db.cities = raw.map((r, i) => { const [name, code, country] = r.split(":"); return { id: name.toLowerCase(), name, code, country, game: "ETS2", visited: i % 3 === 0, count: i % 3 === 0 ? 2 + i : 0 }; });

  // sample market data
  const mcos = [["ns_oil", "NS Oil", "berlin", "Berlin", "D", 4], ["kaarfor", "Kaarfor", "paris", "Paris", "F", 3], ["trameri", "Trameri", "roma", "Roma", "I", 3], ["quarry", "Quarry", "berlin", "Berlin", "D", 2]];
  const mcargo = [["cargo.acid", "Acid", [["trailer.scs_tank", "trailer_def.scs.tank.single_3", 2, "1", "volvo_fh", 9]]], ["cargo.barley", "Barley", [["trailer.scs_grain", "trailer_def.scs.grain.single_3", 3, "1", "man_tgx", 4], ["trailer.krone_dry", "trailer_def.krone.dryliner.single_3.dryvan", 2, "1", "daf_xf", 2]]], ["cargo.electronics", "Electronics", [["trailer.scs_box", "trailer_def.scs.box.single_3", 1, "1", "scania_r", 6]]]];
  const gt = 2493;
  db.market = {
    game_time: gt,
    companies: mcos.map(([key, name, cid, city, code, slots], i) => ({ id: `company.volatile.${key}.${cid}`, key, name, city_id: cid, city, code, slots,
      seeds: Array.from({ length: slots ? 10 : 0 }, (_, k) => gt + 200 + ((i * 37 + k * 91) % 1500)),
      offers: Array.from({ length: slots }, (_, s) => (s === slots - 1 ? { slot: s, empty: true, target: "", target_name: "", cargo_id: "null", cargo: "", urgency: 0, distance: 0, minutes_left: 0 }
        : { slot: s, empty: false, target: "kaarfor.paris", target_name: "Kaarfor (Paris)", cargo_id: "cargo.acid", cargo: "Acid", urgency: (s + i) % 3, distance: 400 + s * 211, minutes_left: 120 + s * 340 })) })),
    cargos: mcargo.map(([id, name, o]) => ({ id, name, options: o.map(([variant, definition, units, fill, truck, seen]) => ({ variant, definition, units, fill, truck, seen })) })),
    distances: [{ from_city: "berlin", to: "kaarfor.paris", km: 1050, ferry_time: 0, ferry_price: 0 }, { from_city: "berlin", to: "trameri.roma", km: 1520, ferry_time: 0, ferry_price: 0 }],
  };

  // sample truck parts
  const P = (id, group, slot, slot_name, name, value, removable, swappable) => ({ id, class: "x", group, slot, slot_name, name, path: "/p/" + slot + "/" + name.toLowerCase(), value, removable, swappable });
  db.parts = {
    model: "scania.r_2016", model_name: "Scania R 2016",
    parts: [P("p1", "model", "model", "Model", "Data", 0, false, false), P("p2", "core", "engine", "Engine", "Dc13 450", 25560, false, true), P("p3", "core", "transmission", "Transmission", "Opticruise", 18000, false, true), P("p4", "core", "chassis", "Chassis", "4x2", 57000, false, false),
      P("p5", "tuning", "accessory/f_bumper", "Front bumper", "Shape01 Aero", 1050, true, true), P("p6", "tuning", "accessory/r_mudflap", "Rear mudflap", "Stock", 225, true, true), P("p7", "tuning", "accessory/s_mirror", "Side mirror", "Shape1", 570, true, true),
      P("p8", "wheels", "wheel/r_hub", "Wheels: Rear hub", "Rear Hub 03", 975, false, false), P("p9", "paint", "paint_job", "Paint job", "Pt 07 D", 27000, false, false)],
    options: {
      engine: [["Dc13 450", 25560, 2], ["Dc16 730", 38000, 1]], transmission: [["Opticruise", 18000, 3]],
      "accessory/f_bumper": [["Shape01 Aero", 1050, 2], ["Shape02 Chrome", 1900, 1]], "accessory/r_mudflap": [["Stock", 225, 3]], "accessory/s_mirror": [["Shape1", 570, 2], ["Digital", 5700, 1]],
      "accessory/horn": [["Horn 05", 990, 1]], "accessory/sunshld": [["Shape1", 2520, 1]],
    },
  };
  Object.keys(db.parts.options).forEach((k) => { db.parts.options[k] = db.parts.options[k].map(([name, value, seen]) => ({ path: "/p/" + k + "/" + name.toLowerCase(), name, value, seen })); });
  const size = { 0: "Not owned", 6: "Tiny", 2: "Small", 3: "Large" };
  const cap = { 0: 0, 6: 1, 2: 3, 3: 5 };
  const folders = [];
  const handlers = {
    copy_paint: ({ id }) => 'TSE-PAINT1:{"model":"x","path":"","colors":[]}',
    get_parts: () => structuredClone(db.parts),
    copy_parts: () => 'TSE-TRUCK1:{"model":"scania.r_2016","parts":[]}',
    settings_files: () => [{ name: "config.cfg", size: 5000 }, { name: "config_local.cfg", size: 800 }, { name: "controls.sii", size: 12000 }, { name: "gearbox_scania_12.sii", size: 900 }],
    copy_settings: ({ names }) => names.length, export_settings: ({ names }) => names.length, zip_settings: () => [{ name: "controls.sii", size: 1 }, { name: "config.cfg", size: 1 }], import_settings: ({ names }) => names.length,
    open_link: () => null, check_update: () => null, install_update: () => new Promise(() => {}),
    log_event: () => null,
    is_debug: () => true,
    read_log: () => "TruckWright v0.9.0\nSystem: windows x86_64\n\n2026-11-30 10:12:03 UTC [INFO] started v0.9.0 on windows x86_64\n2026-11-30 10:12:41 UTC [INFO] opened a save: 4 trucks and trailers, 5 garages, 60 drivers\n2026-11-30 10:14:08 UTC [INFO] saved 2 edit(s): SetMoney, RepairPart",
    open_log_folder: () => null,
    teleport_info: () => ({ state: { blocked: "", can_quick_travel: true, quick_travel_asked: false, placement: "(1, 2, 3) (1; 0, 0, 0)", trailer_attached: false }, map_error: "",
      places: [{ city: "duisburg", kind: "city", company: "", name: "", placement: "(3, 3, 3) (1; 0, 0, 0)" }, { city: "duisburg", kind: "garage", company: "", name: "", placement: "(4, 5, 6) (1; 0, 0, 0)" }, { city: "duisburg", kind: "company", company: "kaarfor", name: "Kaarfor", placement: "(7, 8, 9) (1; 0, 0, 0)" }, { city: "duisburg", kind: "company", company: "cont_port", name: "Container port", placement: "(7, 7, 9) (1; 0, 0, 0)" }, { city: "berlin", kind: "company", company: "ns_oil", name: "NS Oil", placement: "(1, 1, 1) (1; 0, 0, 0)" }, { city: "berlin", kind: "city", company: "", name: "", placement: "(2, 2, 2) (1; 0, 0, 0)" }] }),
    logos: () => ({}),
    coach_stops: () => ["berlin", "duisburg", "paris", "lyon", "hamburg", "koln", "munchen", "praha", "wien", "brno", "graz", "linz"].map((city) => ({ city, offers: 10 })),
    coach_route: ({ stops }) => stops.slice(1).map((city, i) => ({ city, km: 200 + i * 15, minutes: 240, ferry: 0, base: 180, estimated: i % 2 === 1 })),
    map_points: () => ({}),
    custom_langs: () => [],
    read_custom_lang: () => "{}",
    make_blank_translation: ({ code }) => "C:/Users/me/AppData/Roaming/app/lang/" + code + ".json",
    get_market: () => structuredClone(db.market),
    get_avatar: () => null,
    set_avatar: () => null,
    open_folder: () => null,
    export_readable: () => "game.readable.txt",
    get_folders: () => structuredClone(folders),
    add_folder: ({ path, game }) => { folders.push({ path, game }); },
    remove_folder: ({ path }) => { folders.splice(folders.findIndex((f) => f.path === path), 1); },
    scan_profiles: () => [...folders.map((f, i) => ({ game: f.game, name: "Backup Profile " + (i + 1), path: f.path, steam: false, custom: true, saves: [{ dir: "s1", name: "autosave", kind: "autosave", title: "", modified: Date.now() / 1000 - 600 }] })),
      { game: "ETS2", name: "Sample Driver", path: "x", steam: true, custom: false, saves: [{ dir: "s1", name: "quicksave", kind: "quicksave", title: "", money: 1250000, xp: 48200, modified: Date.now() / 1000 - 7200 }, { dir: "s2", name: "3", kind: "manual", title: "Before the Calais job", money: 1190000, xp: 47000, modified: Date.now() / 1000 - 600, saved_at: Date.now() / 1000 - 40000 }, { dir: "s3", name: "autosave", kind: "autosave", title: "", money: 1250000, xp: 48200, modified: Date.now() / 1000 - 90000 }, { dir: "s4", name: "autosave_drive_2", kind: "autosave", title: "", money: 1243000, xp: 48100, modified: Date.now() / 1000 - 93000 }, { dir: "s5", name: "autosave_job_1", kind: "autosave", title: "", money: 1230000, xp: 47900, modified: Date.now() / 1000 - 99000 }] }],
    load_save: () => structuredClone({ overview: db.overview, vehicles: db.vehicles, garages: db.garages, drivers: db.drivers, coach: db.coach }),
    get_cities: () => structuredClone(db.cities).sort((a, b) => a.name.localeCompare(b.name)),
    profile_info: () => ({ name: "Sample Driver", company: "Sample Logistics", creation_time: 1700000000 }),
    rename_profile: () => "x", clone_profile: () => "x", set_company: () => null,
    fix_save_format: () => "config.cfg",
    list_backups: () => db.backups,
    restore_backup: () => null,
    apply_edits: ({ actions }) => {
      for (const a of actions) {
        const v = db.vehicles.find((x) => x.id === a.id);
        if (a.do === "set_money") db.overview.money = a.value;
        else if (a.do === "set_xp") db.overview.xp = a.value;
        else if (a.do === "set_loan_limit") db.overview.loan_limit = a.value;
        else if (a.do === "set_skill") db.overview.skills.find((s) => s[0] === a.key)[1] = a.value;
        else if (a.do === "set_cargo_seeds") a.companies.forEach((id) => { const c = db.market.companies.find((x) => x.id === id); c.seeds = a.mode === "reset" ? [] : Array.from({ length: 10 }, (_, k) => db.market.game_time + 180 + k * 120); });
        else if (a.do === "set_job") { const c = db.market.companies.find((x) => x.id === a.company); const cg = db.market.cargos.find((x) => x.id === a.cargo); Object.assign(c.offers[a.slot], { empty: false, target: a.target, target_name: a.target, cargo_id: a.cargo, cargo: cg ? cg.name : a.cargo, urgency: a.urgency, distance: a.distance, minutes_left: a.hours * 60 }); }
        else if (a.do === "paste_paint") { /* sample: nothing to change */ }
        else if (a.do === "unlock_places") { if (a.dealers) db.overview.dealers_unlocked = db.overview.city_total; if (a.recruitment) db.overview.recruitment_unlocked = db.overview.city_total; }
        else if (a.do === "move_vehicle") { const x = db.vehicles.find((y) => y.id === a.id); const g = db.garages.find((y) => y.id === a.garage); x.garage = g.city; x.garage_id = g.id; }
        else if (a.do === "hire_driver") { const d = db.drivers.find((x) => x.id === a.id); const g = db.garages.find((x) => x.id === a.garage); Object.assign(d, { hired: true, status: "hired", home: g.city }); g.drivers++; }
        else if (a.do === "fire_driver") { const d = db.drivers.find((x) => x.id === a.id); Object.assign(d, { hired: false, status: "pool", home: "", truck: null }); }
        else if (a.do === "remove_part") { db.parts.parts = db.parts.parts.filter((p) => p.id !== a.part); }
        else if (a.do === "set_part") { const o = db.parts.options[a.slot].find((q) => q.path === a.path); const i = db.parts.parts.findIndex((p) => p.slot === a.slot); const np = P("n" + Date.now(), "tuning", a.slot, a.slot, o.name, o.value, true, true); np.path = o.path; if (i >= 0) { np.group = db.parts.parts[i].group; np.removable = db.parts.parts[i].removable; np.slot_name = db.parts.parts[i].slot_name; db.parts.parts[i] = np; } else db.parts.parts.push(np); }
        else if (a.do === "paste_parts") { /* sample: nothing to change */ }
        else if (a.do === "set_hq") db.overview.hq_city = a.city;
        else if (a.do === "set_colors") db.overview.colors = a.colors;
        else if (a.do === "set_current") db.vehicles.forEach((x) => { if (x.kind === db.vehicles.find((y) => y.id === a.id).kind) x.current = x.id === a.id; });
        else if (a.do === "repair_part" && v) { const k = { body: "chassis", cargo: "cargo_damage" }[a.part] || a.part; v[k] = 0; }
        else if (a.do === "repair_all") db.vehicles.forEach((x) => Object.assign(x, wear(0, 0, 0, 0), { wheels: 0 }));
        else if (a.do === "repair" && v) Object.assign(v, wear(0, 0, 0, 0), { wheels: 0 });
        else if (a.do === "refuel" && v) v.fuel = 1;
        else if (a.do === "set_plate" && v) Object.assign(v, { plate: a.text, plate_color: a.color, plate_fill: a.fill });
        else if (a.do === "set_visited") db.cities.filter((c) => a.ids.includes(c.id)).forEach((c) => (c.visited = a.visited));
        else if (a.do === "set_garage_size") {
          const g = db.garages.find((x) => x.id === a.id);
          if (a.status === 0 && g.hq) throw new Error(g.city + " is your headquarters and cannot be sold");
          Object.assign(g, { status: a.status, size: size[a.status], capacity: cap[a.status] });
        } else if (a.do === "max_all_drivers") db.drivers.forEach((d) => d.skills.forEach((k) => (k[1] = k[0] === "adr" ? 63 : 6)));
        else if (a.do === "set_driver_skill") db.drivers.find((x) => x.id === a.id).skills.find((s) => s[0] === a.key)[1] = a.value;
      }
      db.backups.unshift("game.sii.backup-" + Date.now());
      return handlers.load_save();
    },
  };
  window.__TAURI__ = { dialog: { open: async () => "Z:/Backups/ETS2 profiles", save: async () => "Z:/x/settings.zip" }, core: { invoke: async (cmd, args) => handlers[cmd](args) }, mock: true };
}
