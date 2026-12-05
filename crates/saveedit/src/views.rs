//! Readable listings (cities, garages, drivers, vehicles) and the edits that go with them.

use super::*;
use std::collections::HashMap;
use std::sync::OnceLock;

// ---------- names ----------

/// (id, display name, country, game, country code); game is ETS2, ATS or MOD.
fn city_db() -> &'static Vec<[&'static str; 5]> {
    static DB: OnceLock<Vec<[&'static str; 5]>> = OnceLock::new();
    DB.get_or_init(|| {
        include_str!("../data/cities.csv")
            .lines()
            .filter_map(|l| {
                let mut p = l.split(';');
                Some([p.next()?, p.next()?, p.next()?, p.next()?, p.next().unwrap_or("")])
            })
            .collect()
    })
}

fn city_lookup(id: &str) -> Option<&'static [&'static str; 5]> {
    static MAP: OnceLock<HashMap<&'static str, &'static [&'static str; 5]>> = OnceLock::new();
    MAP.get_or_init(|| city_db().iter().map(|c| (c[0], c)).collect()).get(id).copied()
}

fn title(s: &str) -> String {
    s.split(['_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn city_code(id: &str) -> String {
    city_lookup(id).map_or(String::new(), |c| c[4].to_string())
}

pub fn city_name(id: &str) -> String {
    let id = id.trim_matches('"');
    city_lookup(id).map_or_else(|| title(id), |c| c[1].to_string())
}

fn driver_names(game: &str) -> &'static HashMap<String, String> {
    static ETS2: OnceLock<HashMap<String, String>> = OnceLock::new();
    static ATS: OnceLock<HashMap<String, String>> = OnceLock::new();
    let (cell, text) = if game == "ATS" {
        (&ATS, include_str!("../data/driver_names_ats.csv"))
    } else {
        (&ETS2, include_str!("../data/driver_names_ets2.csv"))
    };
    cell.get_or_init(|| text.lines().filter_map(|l| l.split_once(';')).map(|(k, v)| (k.to_string(), v.trim().trim_start_matches('+').to_string())).collect())
}

fn brand_name(b: &str) -> String {
    match b {
        "daf" => "DAF".into(),
        "man" => "MAN".into(),
        "mercedes" => "Mercedes-Benz".into(),
        "iveco" => "Iveco".into(),
        "renault" => "Renault".into(),
        "scs" => "SCS".into(),
        "schwmuller" => "Schwarzmüller".into(),
        "kassbohrer" | "kassboh" => "Kässbohrer".into(),
        "intnational" | "international" => "International".into(),
        other => title(other),
    }
}

fn model_name(m: &str) -> String {
    m.split('_')
        .map(|t| match t {
            "hiway" => "Hi-Way".into(),
            "sway" => "S-Way".into(),
            t if t.starts_with("euro") && t.len() > 4 => format!("Euro {}", &t[4..]),
            t if t.chars().all(|c| c.is_ascii_digit()) => t.to_string(),
            t if t.chars().any(|c| c.is_ascii_digit()) && t.chars().any(|c| c.is_ascii_alphabetic()) => {
                if t.len() <= 5 {
                    t.to_uppercase()
                } else {
                    let i = t.find(|c: char| c.is_ascii_digit()).unwrap();
                    format!("{} {}", title(&t[..i]), &t[i..])
                }
            }
            t if t.len() <= 3 => t.to_uppercase(),
            t => title(t),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "scania.r_2016" -> "Scania R 2016"
pub fn vehicle_name(key: &str) -> String {
    let (b, m) = key.split_once('.').unwrap_or((key, ""));
    format!("{} {}", brand_name(b), model_name(m)).trim().to_string()
}

fn body_name(b: &str) -> String {
    match b {
        "container" => "Container carrier".into(),
        "curtainside" => "Curtainsider".into(),
        "dryvan" => "Dry freighter".into(),
        "flatbed" => "Flatbed".into(),
        "insulated" => "Insulated".into(),
        "log" => "Log".into(),
        "refrigerated" => "Refrigerated".into(),
        other => title(other),
    }
}

// ---------- levels ----------

/// XP needed to go up each of the first 30 levels (later levels repeat the last step).
pub fn level_steps(game: &str) -> Vec<i64> {
    if game == "ATS" {
        vec![200, 500, 700, 900, 1100, 1300, 1500, 1700, 1900, 2100, 2300, 2500, 2700, 2900, 3100, 3300, 3500, 3700, 4000, 4300, 4600, 4900, 5200, 5500, 5800, 6100, 6400, 6700, 7000, 7300]
    } else {
        vec![200, 500, 700, 900, 1000, 1100, 1300, 1600, 1700, 2100, 2300, 2600, 2700, 2900, 3000, 3100, 3400, 3700, 4000, 4300, 4600, 4700, 4900, 5200, 5700, 5900, 6000, 6200, 6600, 6800]
    }
}

fn step(steps: &[i64], i: usize) -> i64 {
    steps.get(i).copied().unwrap_or_else(|| *steps.last().unwrap_or(&1))
}

/// The level reached with `xp`.
pub fn level_of(steps: &[i64], xp: i64) -> i64 {
    let (mut level, mut total) = (0usize, 0i64);
    loop {
        total += step(steps, level);
        if xp < total {
            return level as i64;
        }
        level += 1;
    }
}

/// XP for the top of `level`, the value the game shows as "almost next level" (same rule as the old tool).
pub fn xp_for_level(steps: &[i64], level: i64) -> i64 {
    let level = level.max(0) as usize;
    (0..=level).map(|i| step(steps, i)).sum::<i64>() - 1
}

pub fn level_name(level: i64) -> &'static str {
    const NAMES: [(i64, &str); 10] = [(0, "Newbie"), (5, "Enthusiast"), (10, "Workhorse"), (15, "Entrepreneur"), (20, "Master"), (25, "Instructor"), (30, "Elite"), (40, "King of the Road"), (50, "Legend"), (100, "Divine Champion")];
    NAMES.iter().rev().find(|(l, _)| *l <= level).map_or("Newbie", |n| n.1)
}

// ---------- cities ----------

#[derive(Debug, Serialize, Clone)]
pub struct CityInfo {
    pub id: String,
    pub name: String,
    pub country: String,
    pub code: String,
    pub game: String,
    pub visited: bool,
    pub count: i64,
}

impl Save {
    /// Every city of `game` ("ETS2" / "ATS") sorted by name, plus every city the save marks visited.
    pub fn cities(&self, game: &str) -> Vec<CityInfo> {
        let Ok(eco) = self.economy() else { return vec![] };
        let ids = eco.array("visited_cities");
        let counts = eco.array("visited_cities_count");
        let visit = |id: &str| -> (bool, i64) {
            ids.iter().position(|i| *i == id).map_or((false, 0), |at| (true, counts.get(at).and_then(|v| v.parse().ok()).unwrap_or(0)))
        };
        let mut out: Vec<CityInfo> = city_db()
            .iter()
            .filter(|c| c[3] == game)
            .map(|c| {
                let (visited, count) = visit(c[0]);
                CityInfo { id: c[0].into(), name: c[1].into(), country: c[2].replace('_', " "), code: c[4].into(), game: c[3].into(), visited, count }
            })
            .collect();
        // visited cities that are not in this game's list (mod cities, other map) still show up
        for id in &ids {
            if !out.iter().any(|c| c.id == *id) {
                let (visited, count) = visit(id);
                let known = city_lookup(id);
                out.push(CityInfo {
                    id: id.to_string(),
                    name: city_name(id),
                    country: known.map_or(String::new(), |c| c[2].replace('_', " ")),
                    code: known.map_or(String::new(), |c| c[4].into()),
                    game: known.map_or("MOD".into(), |c| c[3].into()),
                    visited,
                    count,
                });
            }
        }
        out.sort_by_key(|c| c.name.to_lowercase());
        out
    }

    /// Mark cities visited or not. Keeps the id and count arrays in step.
    pub fn set_visited(&mut self, ids: &[String], visited: bool) -> Result<()> {
        let eco = self.economy_mut()?;
        let mut cities = array_owned(eco, "visited_cities");
        let mut counts = array_owned(eco, "visited_cities_count");
        counts.resize(cities.len(), "1".into());
        for id in ids {
            let at = cities.iter().position(|c| c == id);
            match (at, visited) {
                (None, true) => {
                    cities.push(id.clone());
                    counts.push("1".into());
                }
                (Some(i), false) => {
                    cities.remove(i);
                    counts.remove(i);
                }
                _ => {}
            }
        }
        set_array(eco, "visited_cities", &cities);
        set_array(eco, "visited_cities_count", &counts);
        Ok(())
    }

    /// Every city this save knows: where it has companies or garages, plus the ones already visited.
    pub(crate) fn save_cities(&self) -> Vec<String> {
        let mut cities: std::collections::BTreeSet<String> = self
            .0
            .units
            .iter()
            .filter(|u| u.class == "company" || u.class == "garage")
            .filter_map(|u| u.name.rsplit('.').next())
            .filter(|c| !c.is_empty())
            .map(String::from)
            .collect();
        if let Ok(eco) = self.economy() {
            cities.extend(eco.array("visited_cities").into_iter().map(String::from));
        }
        cities.into_iter().collect()
    }

    /// Mark truck dealers and/or recruitment agencies as discovered in every city, keeping the ones already found.
    pub fn unlock_places(&mut self, dealers: bool, recruitment: bool) -> Result<()> {
        let cities = self.save_cities();
        if cities.is_empty() {
            return Err("this save lists no cities".into());
        }
        let eco = self.economy_mut()?;
        for (wanted, key) in [(dealers, "unlocked_dealers"), (recruitment, "unlocked_recruitments")] {
            if !wanted {
                continue;
            }
            let mut list = array_owned(eco, key);
            let new: Vec<String> = cities.iter().filter(|c| !list.contains(c)).cloned().collect();
            list.extend(new);
            set_array(eco, key, &list);
        }
        Ok(())
    }

    pub fn set_visited_all(&mut self, game: &str, visited: bool) -> Result<()> {
        let ids: Vec<String> = city_db().iter().filter(|c| c[3] == game).map(|c| c[0].to_string()).collect();
        self.set_visited(&ids, visited)
    }
}

// ---------- garages ----------

#[derive(Debug, Serialize, Clone)]
pub struct GarageInfo {
    pub id: String,
    pub city: String,
    pub code: String,
    pub country: String,
    pub hq: bool,
    pub status: i64,
    pub size: &'static str,
    pub capacity: usize,
    pub vehicles: usize,
    pub drivers: usize,
    pub trailers: usize,
}

fn used(list: &[&str]) -> usize {
    list.iter().filter(|x| **x != "null").count()
}

impl Save {
    pub fn garages(&self) -> Vec<GarageInfo> {
        let Ok(eco) = self.economy() else { return vec![] };
        let hq = self.player().and_then(|p| p.get("hq_city")).unwrap_or("").to_string();
        let mut out: Vec<GarageInfo> = eco
            .array("garages")
            .iter()
            .filter_map(|id| {
                let g = self.0.unit_by_name(id)?;
                let status = g.get_i64("status").unwrap_or(0);
                let city = g.name.rsplit('.').next().unwrap_or(&g.name);
                Some(GarageInfo {
                    id: id.to_string(),
                    city: city_name(city),
                    code: city_lookup(city).map_or(String::new(), |c| c[4].into()),
                    country: city_lookup(city).map_or(String::new(), |c| c[2].replace('_', " ")),
                    hq: city == hq,
                    status,
                    size: garage_size(status),
                    capacity: garage_capacity(status).unwrap_or(0),
                    vehicles: used(&g.array("vehicles")),
                    drivers: used(&g.array("drivers")),
                    trailers: used(&g.array("trailers")),
                })
            })
            .collect();
        out.sort_by_key(|g| g.city.to_lowercase());
        out
    }

    /// Buy, upgrade, downgrade or sell. 0 = not owned, 6 = tiny, 2 = small, 3 = large.
    /// Shrinking is refused while vehicles or drivers sit in the slots that would disappear.
    pub fn set_garage_size(&mut self, id: &str, status: i64) -> Result<()> {
        let cap = garage_capacity(status).ok_or("unknown garage size")?;
        let hq = self.player().and_then(|p| p.get("hq_city")).unwrap_or("").to_string();
        let g = self.named_mut(id)?;
        let city = city_name(g.name.rsplit('.').next().unwrap_or(&g.name));
        let old = g.get_i64("status").unwrap_or(0);
        if old == status {
            return Ok(());
        }
        if status == 0 && g.name.rsplit('.').next() == Some(hq.as_str()) {
            return Err(format!("{city} is your headquarters and cannot be sold"));
        }
        if status == 0 && used(&g.array("trailers")) > 0 {
            return Err(format!("{city} still stores trailers; move them out before selling"));
        }
        let mut lists = vec![];
        for (key, what) in [("vehicles", "vehicles"), ("drivers", "drivers")] {
            let mut a = array_owned(g, key);
            if cap < a.len() {
                let stuck = a[cap..].iter().filter(|x| *x != "null").count();
                if stuck > 0 {
                    return Err(format!("{city}: {stuck} {what} would be lost by this change; move them out first"));
                }
                a.truncate(cap);
            } else {
                a.resize(cap, "null".into());
            }
            lists.push((key, a));
        }
        for (key, a) in lists {
            set_array(g, key, &a);
        }
        g.set("status", status);
        Ok(())
    }
}

// ---------- drivers ----------

#[derive(Debug, Serialize, Clone)]
pub struct DriverInfo {
    pub id: String,
    pub name: String,
    pub home: String,
    pub hired: bool,
    /// "hired", "offer" (shown by recruitment agencies) or "pool" (reserve)
    pub status: &'static str,
    pub truck: Option<String>,
    /// city of the garage this driver works from (empty when not in a garage)
    pub garage: String,
    pub skills: Vec<(String, i64)>,
}

impl Save {
    /// Which game a save belongs to, judged by the cities of its garages.
    pub(crate) fn game_tag(&self) -> &'static str {
        let (mut us, mut eu) = (0, 0);
        for g in self.0.units.iter().filter(|u| u.class == "garage") {
            match city_lookup(g.name.rsplit('.').next().unwrap_or("")).map(|c| c[3]) {
                Some("ATS") => us += 1,
                Some("ETS2") => eu += 1,
                _ => {}
            }
        }
        if us > eu { "ATS" } else { "ETS2" }
    }

    /// Hired drivers first, then the pool of drivers that can be hired.
    pub fn drivers(&self) -> Vec<DriverInfo> {
        let hired: Vec<&str> = self.player().map(|p| p.array("drivers")).unwrap_or_default();
        let offered: Vec<&str> = self.economy().map(|e| e.array("drivers_offer")).unwrap_or_default();
        let names = driver_names(self.game_tag());
        let mut garage_of: HashMap<String, String> = HashMap::new();
        for g in self.0.units.iter().filter(|u| u.class == "garage") {
            let city = city_name(g.name.rsplit('.').next().unwrap_or(&g.name));
            for d in g.array("drivers") {
                if d != "null" {
                    garage_of.insert(d.to_string(), city.clone());
                }
            }
        }
        let mut out: Vec<DriverInfo> = self
            .0
            .units
            .iter()
            .filter(|u| u.class == "driver_ai")
            .map(|u| {
                let truck = ["assigned_truck", "adopted_truck"]
                    .iter()
                    .filter_map(|k| u.get(k))
                    .find(|v| *v != "null")
                    .and_then(|id| self.vehicle_key(id))
                    .map(|k| vehicle_name(&k));
                DriverInfo {
                    id: u.name.clone(),
                    name: names.get(&u.name).cloned().unwrap_or_else(|| format!("Driver {}", u.name.rsplit('.').next().unwrap_or(""))),
                    home: match u.get("hometown") {
                        Some(h) if h != "\"\"" && !h.is_empty() => city_name(h),
                        _ => String::new(),
                    },
                    hired: hired.contains(&u.name.as_str()),
                    status: if hired.contains(&u.name.as_str()) { "hired" } else if offered.contains(&u.name.as_str()) { "offer" } else { "pool" },
                    truck,
                    garage: garage_of.get(&u.name).cloned().unwrap_or_default(),
                    skills: SKILLS.iter().map(|k| (k.to_string(), u.get_i64(k).unwrap_or(0))).collect(),
                }
            })
            .collect();
        let rank = |x: &DriverInfo| match x.status { "hired" => 0, "offer" => 1, _ => 2 };
        out.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.cmp(&b.name)));
        out
    }
}

// ---------- vehicles ----------

#[derive(Debug, Serialize, Clone)]
pub struct VehicleInfo {
    pub id: String,
    pub kind: &'static str, // "truck" | "coach" | "trailer"
    /// An owned coach, or a bus mod that the game keeps among the trucks.
    pub bus: bool,
    pub name: String,
    pub detail: String,
    pub plate: String,
    /// "#rrggbb" when the plate has its own text or background colour
    pub plate_color: Option<String>,
    pub plate_fill: Option<String>,
    pub current: bool,
    pub garage: Option<String>,
    pub garage_id: Option<String>,
    pub driver: Option<String>,
    pub fuel: Option<f32>,
    pub engine: f32,
    pub transmission: f32,
    pub cabin: f32,
    pub chassis: f32,
    pub wheels: f32,
    /// Trailers: damage to the cargo, what is loaded and how heavy it is.
    pub cargo_damage: f32,
    pub cargo: Option<String>,
    pub cargo_mass: f32,
    pub odometer: i64,
}

// ponytail: bus mods are told apart by their model name only; add a word here when one is missed
fn is_bus_model(key: &str) -> bool {
    let key = key.to_lowercase();
    ["bus", "coach", "setra", "neoplan", "marcopolo", "irizar", "vanhool"].iter().any(|w| key.contains(w))
}

impl Save {
    /// The model key ("scania.r_2016") read from the vehicle's parts list.
    pub(crate) fn vehicle_key(&self, id: &str) -> Option<String> {
        let u = self.0.unit_by_name(id)?;
        u.array("accessories").iter().find_map(|a| {
            let path = sii::unquote(self.0.unit_by_name(a)?.get("data_path")?);
            let rest = path.strip_prefix("/def/vehicle/truck/").or_else(|| path.strip_prefix("/def/vehicle/trailer_owned/")).or_else(|| path.strip_prefix("/def/vehicle/bus/"))?;
            rest.strip_suffix("/data.sii").map(String::from)
        })
    }

    /// What a trailer is carrying, from your current job or the job of the driver who pulls it.
    fn trailer_cargo(&self, id: &str) -> Option<String> {
        let job_cargo = |job: &str| -> Option<String> {
            let c = self.0.unit_by_name(job)?.get("cargo")?;
            (c != "null" && !c.is_empty()).then(|| market::cargo_display(c))
        };
        if let Some(p) = self.player() {
            if ["assigned_trailer", "my_trailer"].iter().any(|k| p.get(k) == Some(id)) {
                if let Some(c) = p.get("current_job").and_then(job_cargo) {
                    return Some(c);
                }
            }
        }
        self.0.units.iter().filter(|d| d.class == "driver_ai" && ["assigned_trailer", "adopted_trailer"].iter().any(|k| d.get(k) == Some(id))).find_map(|d| d.get("driver_job").and_then(job_cargo))
    }

    fn vehicle_info(&self, id: &str, kind: &'static str) -> Option<VehicleInfo> {
        let u = self.0.unit_by_name(id)?;
        let f = |k: &str| u.get(k).map(parse_f32).unwrap_or(0.0);
        let p = self.player();
        let is = |k: &str| p.and_then(|p| p.get(k)) == Some(id);
        // where it is stored
        let home = self.0.units.iter().filter(|g| g.class == "garage").find(|g| g.array("vehicles").contains(&id) || g.array("trailers").contains(&id));
        let garage = home.map(|g| city_name(g.name.rsplit('.').next().unwrap_or(&g.name)));
        let garage_id = home.map(|g| g.name.clone());
        // who drives it
        let driver = if is("my_truck") || is("assigned_truck") || is("my_trailer") || is("assigned_trailer") {
            Some("You".to_string())
        } else {
            let names = driver_names(self.game_tag());
            self.0.units.iter().filter(|d| d.class == "driver_ai").find(|d| {
                ["assigned_truck", "adopted_truck", "assigned_trailer", "adopted_trailer"].iter().any(|k| d.get(k) == Some(id))
            }).map(|d| names.get(&d.name).cloned().unwrap_or_else(|| d.name.clone()))
        };
        let key = self.vehicle_key(id);
        let bus = kind == "coach" || kind == "truck" && key.as_deref().is_some_and(is_bus_model);
        let name = key.map_or_else(|| if kind == "truck" { "Truck".into() } else { "Trailer".into() }, |k| vehicle_name(&k));
        let detail = if kind == "trailer" {
            u.get("trailer_definition")
                .and_then(|d| self.0.unit_by_name(d))
                .map(|d| format!("{}, {} axles", body_name(d.get("body_type").unwrap_or("")), d.get("axles").unwrap_or("?")))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let raw_plate = sii::unquote(u.get("license_plate").unwrap_or(""));
        let (plate_color, plate_fill) = crate::plate_colors(&raw_plate);
        Some(VehicleInfo {
            id: id.into(),
            kind,
            bus,
            name,
            detail,
            plate: plain_plate(&raw_plate),
            plate_color,
            plate_fill,
            current: is("my_truck") || is("my_trailer") || is("assigned_truck") || is("assigned_trailer"),
            garage,
            garage_id,
            driver,
            fuel: u.get("fuel_relative").map(parse_f32),
            engine: f("engine_wear"),
            transmission: f("transmission_wear"),
            cabin: f("cabin_wear"),
            chassis: if kind == "trailer" { f("trailer_body_wear").max(f("chassis_wear")) } else { f("chassis_wear") },
            wheels: {
                let w: Vec<f32> = u.array("wheels_wear").into_iter().map(parse_f32).collect();
                if w.is_empty() { 0.0 } else { w.iter().sum::<f32>() / w.len() as f32 }
            },
            cargo_damage: f("cargo_damage"),
            cargo: if kind == "trailer" { self.trailer_cargo(id) } else { None },
            cargo_mass: f("cargo_mass"),
            odometer: u.get_i64("odometer").unwrap_or(0),
        })
    }

    /// The player's own trucks and trailers (not offers on the used market).
    pub fn vehicles(&self) -> Vec<VehicleInfo> {
        let Some(p) = self.player() else { return vec![] };
        let mut out: Vec<VehicleInfo> = p.array("trucks").iter().filter_map(|id| self.vehicle_info(id, "truck")).collect();
        if out.is_empty() {
            out.extend(p.get("my_truck").and_then(|id| self.vehicle_info(id, "truck")));
        }
        out.extend(p.array("buses").iter().filter_map(|id| self.vehicle_info(id, "coach")));
        out.extend(p.array("trailers").iter().filter_map(|id| self.vehicle_info(id, "trailer")));
        out
    }
}

impl Save {
    /// Reset one part: engine, transmission, cabin, chassis, body (trailers), wheels or cargo (damage).
    pub fn repair_part(&mut self, id: &str, part: &str) -> Result<()> {
        let key = match part {
            "engine" => "engine_wear",
            "transmission" => "transmission_wear",
            "cabin" => "cabin_wear",
            "chassis" => "chassis_wear",
            "body" => "trailer_body_wear",
            "wheels" => "wheels_wear",
            "cargo" => "cargo_damage",
            _ => return Err(format!("unknown part {part}")),
        };
        let u = self.named_mut(id)?;
        let indexed = format!("{key}[");
        let is_array = u.props.iter().any(|(k, _)| k.starts_with(&indexed));
        for (k, v) in u.props.iter_mut() {
            if (k == key && !is_array) || k.starts_with(&indexed) {
                *v = "0".into();
            }
        }
        Ok(())
    }

    /// Make one of your trucks or trailers the current one (what the old tool calls "switch current").
    pub fn set_current(&mut self, id: &str) -> Result<()> {
        let (key, list) = match self.0.unit_by_name(id).map(|u| u.class.as_str()) {
            Some("vehicle") => ("assigned_truck", "trucks"),
            Some("trailer") => ("assigned_trailer", "trailers"),
            _ => return Err("that is not a truck or trailer".into()),
        };
        if !self.player().is_some_and(|p| p.array(list).contains(&id)) {
            return Err("that vehicle is not one of your company's".into());
        }
        let p = self.economy()?.get("player").map(String::from).ok_or("save has no player")?;
        self.named_mut(&p)?.set(key, id);
        Ok(())
    }

    /// Move the company headquarters to a garage you own.
    pub fn set_hq(&mut self, city: &str) -> Result<()> {
        let g = self.0.unit_by_name(&format!("garage.{city}")).ok_or("no such garage")?;
        if g.get_i64("status").unwrap_or(0) == 0 {
            return Err(format!("you do not own a garage in {}; buy it first", city_name(city)));
        }
        let p = self.economy()?.get("player").map(String::from).ok_or("save has no player")?;
        self.named_mut(&p)?.set("hq_city", city);
        Ok(())
    }
}

impl Save {
    /// Hire a driver (from the agencies' offer or the reserve pool) into a free driver slot of one of your garages.
    pub fn hire_driver(&mut self, id: &str, garage: &str) -> Result<()> {
        if self.0.unit_by_name(id).map(|u| u.class.as_str()) != Some("driver_ai") {
            return Err("that is not a driver you can hire".into());
        }
        let p = self.economy()?.get("player").map(String::from).ok_or("save has no player")?;
        if self.0.unit_by_name(&p).is_some_and(|p| p.array("drivers").contains(&id)) {
            return Err("that driver already works for you".into());
        }
        let g = self.0.unit_by_name(garage).filter(|g| g.class == "garage").ok_or("no such garage")?;
        let city_id = g.name.rsplit('.').next().unwrap_or("").to_string();
        let city = city_name(&city_id);
        if g.get_i64("status").unwrap_or(0) == 0 {
            return Err(format!("you do not own a garage in {city}"));
        }
        let slots = array_owned(g, "drivers");
        let slot = slots.iter().position(|x| x == "null").ok_or_else(|| format!("the garage in {city} has no free driver slot"))?;
        // all checks passed: now change things
        for key in ["drivers_offer", "driver_pool"] {
            let e = self.economy_mut()?;
            let mut a = array_owned(e, key);
            if let Some(i) = a.iter().position(|x| x == id) {
                a.remove(i);
                set_array(e, key, &a);
            }
        }
        let pl = self.named_mut(&p)?;
        let mut hired = array_owned(pl, "drivers");
        hired.push(id.to_string());
        set_array(pl, "drivers", &hired);
        let g = self.named_mut(garage)?;
        let mut slots = array_owned(g, "drivers");
        slots[slot] = id.to_string();
        set_array(g, "drivers", &slots);
        let d = self.named_mut(id)?;
        d.set("hometown", &city_id);
        d.set("current_city", &city_id);
        Ok(())
    }

    /// Dismiss a hired driver: back to the reserve pool, out of the garage slot, no truck.
    pub fn fire_driver(&mut self, id: &str) -> Result<()> {
        if self.0.unit_by_name(id).map(|u| u.class.as_str()) != Some("driver_ai") {
            return Err("you cannot dismiss yourself".into());
        }
        let p = self.economy()?.get("player").map(String::from).ok_or("save has no player")?;
        if !self.0.unit_by_name(&p).is_some_and(|p| p.array("drivers").contains(&id)) {
            return Err("that driver does not work for you".into());
        }
        let pl = self.named_mut(&p)?;
        let mut hired = array_owned(pl, "drivers");
        hired.retain(|x| x != id);
        set_array(pl, "drivers", &hired);
        for g in self.0.units.iter_mut().filter(|g| g.class == "garage") {
            let mut a = array_owned(g, "drivers");
            if let Some(i) = a.iter().position(|x| x == id) {
                a[i] = "null".into();
                set_array(g, "drivers", &a);
            }
        }
        let d = self.named_mut(id)?;
        d.set("hometown", "\"\"");
        d.set("current_city", "\"\"");
        for k in ["assigned_truck", "adopted_truck", "assigned_trailer", "adopted_trailer"] {
            d.set(k, "null");
        }
        let e = self.economy_mut()?;
        let mut pool = array_owned(e, "driver_pool");
        pool.push(id.to_string());
        set_array(e, "driver_pool", &pool);
        Ok(())
    }
}

const PAINT_KEYS: [&str; 6] = ["mask_r_color", "mask_g_color", "mask_b_color", "flake_color", "flip_color", "base_color"];
const PAINT_TAG: &str = "TSE-PAINT1:";

#[derive(Serialize, Deserialize)]
struct Paint {
    model: String,
    path: String,
    colors: Vec<(String, String)>,
}

impl Save {
    fn paint_id(&self, id: &str) -> Option<String> {
        let u = self.0.unit_by_name(id)?;
        u.array("accessories").into_iter().find(|a| self.0.unit_by_name(a).is_some_and(|x| x.class == "vehicle_paint_job_accessory")).map(String::from)
    }

    /// The paint job as text you can paste onto another truck or trailer (the old tool's "copy paint settings").
    pub fn copy_paint(&self, id: &str) -> Result<String> {
        let pid = self.paint_id(id).ok_or("this vehicle has no paint job")?;
        let u = self.0.unit_by_name(&pid).unwrap();
        let paint = Paint {
            model: self.vehicle_key(id).unwrap_or_default(),
            path: u.get("data_path").unwrap_or("").to_string(),
            colors: PAINT_KEYS.iter().filter_map(|k| u.get(k).map(|v| (k.to_string(), v.to_string()))).collect(),
        };
        Ok(format!("{PAINT_TAG}{}", serde_json::to_string(&paint).map_err(|e| e.to_string())?))
    }

    /// Colors always transfer; the paint file only when it is the same model.
    pub fn paste_paint(&mut self, id: &str, data: &str) -> Result<()> {
        let json = data.trim().strip_prefix(PAINT_TAG).ok_or("that is not copied paint data")?;
        let paint: Paint = serde_json::from_str(json).map_err(|_| "the paint data is damaged".to_string())?;
        let pid = self.paint_id(id).ok_or("this vehicle has no paint job")?;
        let same_model = self.vehicle_key(id).is_some_and(|m| m == paint.model);
        let u = self.named_mut(&pid)?;
        for (k, v) in &paint.colors {
            if PAINT_KEYS.contains(&k.as_str()) {
                u.set(k, v);
            }
        }
        if same_model && !paint.path.is_empty() {
            u.set("data_path", &paint.path);
        }
        Ok(())
    }

    /// Store a vehicle in another garage you own. Trucks take a free slot; trailers join the list.
    pub fn move_vehicle(&mut self, id: &str, to: &str) -> Result<()> {
        let key = match self.0.unit_by_name(id).map(|u| u.class.as_str()) {
            Some("vehicle") => "vehicles",
            Some("trailer") => "trailers",
            _ => return Err("that is not a truck or trailer".into()),
        };
        let target = self.0.unit_by_name(to).filter(|g| g.class == "garage").ok_or("no such garage")?;
        let status = target.get_i64("status").unwrap_or(0);
        let cap = garage_capacity(status).unwrap_or(0);
        let city = city_name(target.name.rsplit('.').next().unwrap_or(""));
        if status == 0 {
            return Err(format!("you do not own a garage in {city}"));
        }
        if target.array(key).contains(&id) {
            return Ok(());
        }
        let full = if key == "vehicles" { !target.array(key).contains(&"null") } else { target.array(key).len() >= cap };
        if full {
            return Err(format!("the garage in {city} is full"));
        }
        // leave the old garage, then take a slot in the new one
        for g in self.0.units.iter_mut().filter(|g| g.class == "garage") {
            let mut a = array_owned(g, key);
            if let Some(i) = a.iter().position(|x| x == id) {
                if key == "vehicles" { a[i] = "null".into() } else { a.remove(i); }
                set_array(g, key, &a);
            }
        }
        let g = self.named_mut(to)?;
        let mut a = array_owned(g, key);
        match a.iter().position(|x| x == "null").filter(|_| key == "vehicles") {
            Some(i) => a[i] = id.to_string(),
            None => a.push(id.to_string()),
        }
        set_array(g, key, &a);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_readable() {
        assert_eq!(vehicle_name("scania.r_2016"), "Scania R 2016");
        assert_eq!(vehicle_name("man.tgx_2020"), "MAN TGX 2020");
        assert_eq!(vehicle_name("volvo.fh_2024"), "Volvo FH 2024");
        assert_eq!(vehicle_name("iveco.hiway"), "Iveco Hi-Way");
        assert_eq!(vehicle_name("iveco.sway"), "Iveco S-Way");
        assert_eq!(vehicle_name("mercedes.actros2014"), "Mercedes-Benz Actros 2014");
        assert_eq!(vehicle_name("man.tgx_euro6"), "MAN TGX Euro 6");
        assert_eq!(vehicle_name("krone.dryliner"), "Krone Dryliner");
        assert_eq!(vehicle_name("kenworth.t680"), "Kenworth T680");
        assert_eq!(city_name("duisburg"), "Duisburg");
        assert_eq!(city_name("some_new_city"), "Some New City");
    }

    #[test]
    fn driver_name_table_loads() {
        assert_eq!(driver_names("ETS2").get("driver.0").map(String::as_str), Some("Bronislaw E."));
    }
}
