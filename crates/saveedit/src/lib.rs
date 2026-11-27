//! Typed edits on top of the generic `sii` model: money, skills, vehicles, garages, drivers.

use serde::{Deserialize, Serialize};
use sii::{Sii, Unit};

pub mod profile;

pub type Result<T> = std::result::Result<T, String>;

pub const SKILLS: [&str; 6] = ["adr", "long_dist", "heavy", "fragile", "urgent", "mechanical"];

/// Set `uset <key> "<value>"` in a game config.cfg text, adding the line if missing.
pub fn set_cfg_value(cfg: &str, key: &str, value: &str) -> String {
    let want = format!("uset {key} ");
    let line = format!("uset {key} \"{value}\"");
    let mut found = false;
    let mut lines: Vec<String> = cfg
        .lines()
        .map(|l| {
            if l.trim_start().starts_with(&want) {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        lines.push(line);
    }
    lines.join("
") + "
"
}

// ---------- value helpers ----------

/// Game floats are either plain (`0.5`, `3`) or `&` + 8 hex digits of the f32 bits.
pub fn parse_f32(s: &str) -> f32 {
    match s.strip_prefix('&') {
        Some(h) => u32::from_str_radix(h, 16).map(f32::from_bits).unwrap_or(0.0),
        None => s.parse().unwrap_or(0.0),
    }
}

pub fn fmt_f32(v: f32) -> String {
    if v.fract() == 0.0 && v.abs() < 1e9 {
        format!("{}", v as i64)
    } else {
        format!("&{:08x}", v.to_bits())
    }
}

/// Plate text without its country suffix and formatting tags (`<img ...>` etc become a space).
fn plain_plate(raw: &str) -> String {
    let text = raw.rsplit_once('|').map_or(raw, |x| x.0);
    let (mut out, mut in_tag) = (String::new(), false);
    for c in text.chars() {
        match c {
            '<' => {
                in_tag = true;
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// Rewrite `key: N` + `key[i]: v` in place (position of the count line is kept).
pub fn set_array(u: &mut Unit, key: &str, vals: &[String]) {
    let pre = format!("{key}[");
    let at = u.props.iter().position(|(k, _)| k == key || k.starts_with(&pre)).unwrap_or(u.props.len());
    u.props.retain(|(k, _)| k != key && !k.starts_with(&pre));
    let at = at.min(u.props.len());
    let mut new = vec![(key.to_string(), vals.len().to_string())];
    new.extend(vals.iter().enumerate().map(|(i, v)| (format!("{key}[{i}]"), v.clone())));
    u.props.splice(at..at, new);
}

fn array_owned(u: &Unit, key: &str) -> Vec<String> {
    u.array(key).into_iter().map(String::from).collect()
}

fn is_wear_key(k: &str) -> bool {
    k == "wear" || k.ends_with("_wear") || k.starts_with("wheels_wear[") || k == "cargo_damage"
}

// ---------- cities ----------

#[derive(Debug, Serialize, Clone)]
pub struct CityInfo {
    pub id: String,
    pub name: String,
    pub country: String,
    pub game: String,
    pub visited: bool,
    pub count: i64,
}

/// (id, display name, country, game) from the bundled list; game is ETS2, ATS or MOD.
fn city_db() -> &'static Vec<[&'static str; 4]> {
    static DB: std::sync::OnceLock<Vec<[&'static str; 4]>> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        include_str!("../data/cities.csv")
            .lines()
            .filter_map(|l| {
                let mut p = l.split(';');
                Some([p.next()?, p.next()?, p.next()?, p.next()?])
            })
            .collect()
    })
}

impl Save {
    /// Every known city of `game` ("ETS2" / "ATS"), plus any unknown city the save already lists.
    pub fn cities(&self, game: &str) -> Vec<CityInfo> {
        let eco = match self.economy() {
            Ok(e) => e,
            Err(_) => return vec![],
        };
        let ids = eco.array("visited_cities");
        let counts = eco.array("visited_cities_count");
        let mut seen: Vec<&str> = vec![];
        let mut out: Vec<CityInfo> = city_db()
            .iter()
            .filter(|c| c[3] == game)
            .map(|c| {
                seen.push(c[0]);
                let at = ids.iter().position(|i| *i == c[0]);
                CityInfo {
                    id: c[0].into(),
                    name: c[1].into(),
                    country: c[2].into(),
                    game: c[3].into(),
                    visited: at.is_some(),
                    count: at.and_then(|i| counts.get(i)).and_then(|v| v.parse().ok()).unwrap_or(0),
                }
            })
            .collect();
        for (i, id) in ids.iter().enumerate() {
            if !seen.contains(id) && !city_db().iter().any(|c| c[0] == *id) {
                out.push(CityInfo {
                    id: id.to_string(),
                    name: id.replace('_', " "),
                    country: String::new(),
                    game: "MOD".into(),
                    visited: true,
                    count: counts.get(i).and_then(|v| v.parse().ok()).unwrap_or(0),
                });
            }
        }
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

    pub fn set_visited_all(&mut self, game: &str, visited: bool) -> Result<()> {
        let ids: Vec<String> = city_db().iter().filter(|c| c[3] == game).map(|c| c[0].to_string()).collect();
        self.set_visited(&ids, visited)
    }
}

// ---------- model ----------

#[derive(Debug, Serialize, Clone)]
pub struct VehicleInfo {
    pub id: String,
    pub kind: &'static str, // "truck" | "trailer"
    pub plate: String,
    pub current: bool,
    pub fuel: Option<f32>,
    pub engine: f32,
    pub transmission: f32,
    pub cabin: f32,
    pub chassis: f32,
    pub odometer: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct GarageInfo {
    pub id: String,
    pub city: String,
    pub status: i64,
    pub size: &'static str,
}

#[derive(Debug, Serialize, Clone)]
pub struct DriverInfo {
    pub id: String,
    pub home: String,
    pub skills: Vec<(String, i64)>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Overview {
    pub money: i64,
    pub xp: i64,
    pub skills: Vec<(String, i64)>,
    pub loan_limit: i64,
    pub total_distance: i64,
}

/// A loaded save with typed operations.
pub struct Save(pub Sii);

impl Save {
    fn economy(&self) -> Result<&Unit> {
        self.0.unit("economy").ok_or_else(|| "save has no economy block".to_string())
    }
    fn economy_mut(&mut self) -> Result<&mut Unit> {
        self.0.unit_mut("economy").ok_or_else(|| "save has no economy block".to_string())
    }
    fn named_mut(&mut self, id: &str) -> Result<&mut Unit> {
        self.0.units.iter_mut().find(|u| u.name == id).ok_or_else(|| format!("block {id} not found"))
    }
    fn bank_name(&self) -> Result<String> {
        self.economy()?.get("bank").map(String::from).ok_or_else(|| "save has no bank".to_string())
    }
    fn player(&self) -> Option<&Unit> {
        let p = self.economy().ok()?.get("player")?;
        self.0.unit_by_name(p)
    }

    // ----- economy -----

    pub fn overview(&self) -> Result<Overview> {
        let eco = self.economy()?;
        let bank = self.0.unit_by_name(&self.bank_name()?);
        Ok(Overview {
            money: bank.and_then(|b| b.get_i64("money_account")).unwrap_or(0),
            xp: eco.get_i64("experience_points").unwrap_or(0),
            skills: SKILLS.iter().map(|k| (k.to_string(), eco.get_i64(k).unwrap_or(0))).collect(),
            loan_limit: bank.and_then(|b| b.get_i64("loan_limit")).unwrap_or(0),
            total_distance: eco.get_i64("total_distance").unwrap_or(0),
        })
    }

    pub fn set_money(&mut self, v: i64) -> Result<()> {
        let b = self.bank_name()?;
        self.named_mut(&b)?.set("money_account", v.max(0));
        Ok(())
    }

    pub fn set_loan_limit(&mut self, v: i64) -> Result<()> {
        let b = self.bank_name()?;
        self.named_mut(&b)?.set("loan_limit", v.max(0));
        Ok(())
    }

    pub fn set_xp(&mut self, v: i64) -> Result<()> {
        self.economy_mut()?.set("experience_points", v.max(0));
        Ok(())
    }

    /// Skill values are 0-6, except `adr` which is a bit mask (0-63).
    pub fn set_skill(&mut self, key: &str, v: i64) -> Result<()> {
        if !SKILLS.contains(&key) {
            return Err(format!("unknown skill {key}"));
        }
        let max = if key == "adr" { 63 } else { 6 };
        self.economy_mut()?.set(key, v.clamp(0, max));
        Ok(())
    }

    // ----- vehicles -----

    fn vehicle_info(&self, id: &str, kind: &'static str) -> Option<VehicleInfo> {
        let u = self.0.unit_by_name(id)?;
        let f = |k: &str| u.get(k).map(parse_f32).unwrap_or(0.0);
        let p = self.player();
        let cur = |k: &str| p.and_then(|p| p.get(k)) == Some(id);
        Some(VehicleInfo {
            id: id.into(),
            kind,
            plate: plain_plate(&sii::unquote(u.get("license_plate").unwrap_or(""))),
            current: cur("my_truck") || cur("my_trailer"),
            fuel: u.get("fuel_relative").map(parse_f32),
            engine: f("engine_wear"),
            transmission: f("transmission_wear"),
            cabin: f("cabin_wear"),
            chassis: f("chassis_wear"),
            odometer: u.get_i64("odometer").unwrap_or(0),
        })
    }

    /// The player's own trucks and trailers (not AI drivers' vehicles).
    pub fn vehicles(&self) -> Vec<VehicleInfo> {
        let Some(p) = self.player() else { return vec![] };
        let mut out: Vec<VehicleInfo> = p.array("trucks").iter().filter_map(|id| self.vehicle_info(id, "truck")).collect();
        if out.is_empty() {
            out.extend(p.get("my_truck").and_then(|id| self.vehicle_info(id, "truck")));
        }
        out.extend(p.array("trailers").iter().filter_map(|id| self.vehicle_info(id, "trailer")));
        out
    }

    /// Reset wear/damage of one vehicle and the parts attached to it.
    pub fn repair(&mut self, id: &str) -> Result<()> {
        let parts = array_owned(self.0.unit_by_name(id).ok_or("vehicle not found")?, "accessories");
        for name in std::iter::once(id.to_string()).chain(parts) {
            if let Ok(u) = self.named_mut(&name) {
                for (k, v) in u.props.iter_mut() {
                    if is_wear_key(k) {
                        *v = "0".into();
                    }
                }
            }
        }
        Ok(())
    }

    pub fn repair_all(&mut self) {
        for v in self.vehicles() {
            let _ = self.repair(&v.id);
        }
    }

    pub fn refuel(&mut self, id: &str) -> Result<()> {
        let u = self.named_mut(id)?;
        if u.get("fuel_relative").is_none() {
            return Err("this vehicle has no fuel tank".into());
        }
        u.set("fuel_relative", "1");
        Ok(())
    }

    /// Replaces the plate text (keeping the country). Special plate formatting is replaced by plain text.
    pub fn set_plate(&mut self, id: &str, text: &str) -> Result<()> {
        if text.contains('|') || text.contains('<') || text.contains('>') {
            return Err("plate cannot contain | < or >".into());
        }
        let u = self.named_mut(id)?;
        let old = sii::unquote(u.get("license_plate").ok_or("vehicle has no plate")?);
        let country = old.rsplit_once('|').map(|x| x.1).unwrap_or("");
        u.set("license_plate", sii::quote(&format!("{text}|{country}")));
        Ok(())
    }

    pub fn max_all_drivers(&mut self) {
        for u in self.0.units.iter_mut().filter(|u| u.class == "driver_ai") {
            for k in SKILLS {
                u.set(k, if k == "adr" { 63 } else { 6 });
            }
        }
    }

    // ----- garages -----

    pub fn garages(&self) -> Vec<GarageInfo> {
        let Ok(eco) = self.economy() else { return vec![] };
        eco.array("garages")
            .iter()
            .filter_map(|id| {
                let g = self.0.unit_by_name(id)?;
                let status = g.get_i64("status").unwrap_or(0);
                Some(GarageInfo {
                    id: id.to_string(),
                    city: g.name.rsplit('.').next().unwrap_or(&g.name).to_string(),
                    status,
                    size: garage_size(status),
                })
            })
            .collect()
    }

    /// Upgrade only (a smaller garage could orphan vehicles): 2 small, 3 large, 6 tiny.
    pub fn upgrade_garage(&mut self, id: &str, status: i64) -> Result<()> {
        let cap = garage_capacity(status).ok_or("unknown garage size")?;
        let g = self.named_mut(id)?;
        if cap <= garage_capacity(g.get_i64("status").unwrap_or(0)).unwrap_or(0) {
            return Err("garage is already that size or bigger".into());
        }
        // slots are padded with null; the trailers list is not slot-based
        for key in ["vehicles", "drivers"] {
            let mut a = array_owned(g, key);
            a.resize(cap, "null".into());
            set_array(g, key, &a);
        }
        g.set("status", status);
        Ok(())
    }

    // ----- drivers -----

    pub fn drivers(&self) -> Vec<DriverInfo> {
        self.0
            .units
            .iter()
            .filter(|u| u.class == "driver_ai")
            .map(|u| DriverInfo {
                id: u.name.clone(),
                home: u.get("hometown").unwrap_or("").replace('_', " "),
                skills: SKILLS.iter().map(|k| (k.to_string(), u.get_i64(k).unwrap_or(0))).collect(),
            })
            .collect()
    }

    pub fn set_driver_skill(&mut self, id: &str, key: &str, v: i64) -> Result<()> {
        if !SKILLS.contains(&key) {
            return Err(format!("unknown skill {key}"));
        }
        let max = if key == "adr" { 63 } else { 6 };
        self.named_mut(id)?.set(key, v.clamp(0, max));
        Ok(())
    }
}


/// One edit requested by the UI; a list of these is applied atomically.
#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Action {
    SetMoney { value: i64 },
    SetXp { value: i64 },
    SetLoanLimit { value: i64 },
    SetSkill { key: String, value: i64 },
    RepairAll,
    Repair { id: String },
    Refuel { id: String },
    SetPlate { id: String, text: String },
    UpgradeGarage { id: String, status: i64 },
    SetDriverSkill { id: String, key: String, value: i64 },
    MaxAllDrivers,
    SetVisited { ids: Vec<String>, visited: bool },
    SetVisitedAll { game: String, visited: bool },
}

impl Save {
    pub fn apply(&mut self, a: &Action) -> Result<()> {
        match a {
            Action::SetMoney { value } => self.set_money(*value),
            Action::SetXp { value } => self.set_xp(*value),
            Action::SetLoanLimit { value } => self.set_loan_limit(*value),
            Action::SetSkill { key, value } => self.set_skill(key, *value),
            Action::RepairAll => Ok(self.repair_all()),
            Action::Repair { id } => self.repair(id),
            Action::Refuel { id } => self.refuel(id),
            Action::SetPlate { id, text } => self.set_plate(id, text),
            Action::UpgradeGarage { id, status } => self.upgrade_garage(id, *status),
            Action::SetDriverSkill { id, key, value } => self.set_driver_skill(id, key, *value),
            Action::MaxAllDrivers => Ok(self.max_all_drivers()),
            Action::SetVisited { ids, visited } => self.set_visited(ids, *visited),
            Action::SetVisitedAll { game, visited } => self.set_visited_all(game, *visited),
        }
    }
}

fn garage_capacity(status: i64) -> Option<usize> {
    match status {
        0 => Some(0),
        6 => Some(1),
        2 => Some(3),
        3 => Some(5),
        _ => None,
    }
}

fn garage_size(status: i64) -> &'static str {
    match status {
        0 => "Not owned",
        6 => "Tiny",
        2 => "Small",
        3 => "Large",
        _ => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = r#"SiiNunit
{
economy : _nameless.eco {
 bank: _nameless.bank
 player: _nameless.pl
 experience_points: 100
 adr: 0
 long_dist: 1
 garages: 2
 garages[0]: garage.berlin
 garages[1]: garage.paris
 visited_cities: 2
 visited_cities[0]: berlin
 visited_cities[1]: paris
 visited_cities_count: 2
 visited_cities_count[0]: 3
 visited_cities_count[1]: 1
}
bank : _nameless.bank {
 money_account: 5000
 loan_limit: 100000
}
player : _nameless.pl {
 my_truck: _nameless.t1
 trucks: 1
 trucks[0]: _nameless.t1
 trailers: 1
 trailers[0]: _nameless.tr1
}
vehicle : _nameless.t1 {
 license_plate: "ABC 123|germany"
 fuel_relative: &3e800000
 engine_wear: &3dcccccd
 chassis_wear: 0.5
 odometer: 1234
 accessories: 1
 accessories[0]: _nameless.w1
}
vehicle_wheel_accessory : _nameless.w1 {
 wear: &3f000000
}
trailer : _nameless.tr1 {
 cargo_damage: &3e4ccccd
 trailer_body_wear: 0.2
}
garage : garage.berlin {
 status: 0
 vehicles: 0
 drivers: 0
 trailers: 0
}
garage : garage.paris {
 status: 2
 vehicles: 3
 vehicles[0]: null
 vehicles[1]: null
 vehicles[2]: null
 drivers: 0
 trailers: 0
}
driver_ai : _nameless.d1 {
 adr: 0
 heavy: 2
}
}
"#;

    fn save() -> Save {
        Save(sii::parse(S).unwrap())
    }

    #[test]
    fn floats() {
        assert_eq!(parse_f32("&3f000000"), 0.5);
        assert_eq!(fmt_f32(0.5), "&3f000000");
        assert_eq!(fmt_f32(1.0), "1");
        assert_eq!(parse_f32("3"), 3.0);
    }

    #[test]
    fn economy_edits() {
        let mut s = save();
        s.set_money(99).unwrap();
        s.set_xp(5000).unwrap();
        s.set_skill("heavy", 99).unwrap();
        s.set_loan_limit(1).unwrap();
        let o = s.overview().unwrap();
        assert_eq!((o.money, o.xp, o.loan_limit), (99, 5000, 1));
        assert_eq!(o.skills[2], ("heavy".into(), 6));
        assert!(s.set_skill("nope", 1).is_err());
    }

    #[test]
    fn vehicles_repair_fuel_plate() {
        let mut s = save();
        let v = s.vehicles();
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].plate.as_str(), v[0].current, v[0].odometer), ("ABC 123", true, 1234));
        assert!(v[0].engine > 0.0 && v[0].fuel.unwrap() < 1.0);
        s.repair_all();
        s.refuel("_nameless.t1").unwrap();
        s.set_plate("_nameless.t1", "HELLO").unwrap();
        let v = s.vehicles();
        assert_eq!((v[0].engine, v[0].chassis, v[1].chassis), (0.0, 0.0, 0.0));
        assert_eq!(v[0].fuel, Some(1.0));
        assert_eq!(v[0].plate, "HELLO");
        assert_eq!(s.0.unit_by_name("_nameless.t1").unwrap().get("license_plate"), Some("\"HELLO|germany\""));
        assert_eq!(s.0.unit_by_name("_nameless.w1").unwrap().get("wear"), Some("0"));
        assert_eq!(s.0.unit_by_name("_nameless.tr1").unwrap().get("cargo_damage"), Some("0"));
        assert!(s.refuel("_nameless.tr1").is_err());
        // survives a text round trip
        assert_eq!(sii::parse(&s.0.to_text()).unwrap(), s.0);
    }

    #[test]
    fn garages_upgrade() {
        let mut s = save();
        s.upgrade_garage("garage.berlin", 3).unwrap();
        s.upgrade_garage("garage.paris", 3).unwrap();
        assert!(s.upgrade_garage("garage.paris", 2).is_err());
        let g = s.0.unit_by_name("garage.paris").unwrap();
        assert_eq!(g.array("vehicles").len(), 5);
        assert_eq!(g.get("vehicles"), Some("5"));
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("drivers").len(), 5);
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("trailers").len(), 0, "trailers are not padded");
        assert!(s.garages().iter().all(|g| g.size == "Large"));
    }

    #[test]
    fn actions_from_json_shape() {
        let a: Action = serde_json::from_str(r#"{"do":"set_money","value":7}"#).unwrap();
        let mut s = save();
        s.apply(&a).unwrap();
        assert_eq!(s.overview().unwrap().money, 7);
        assert!(serde_json::from_str::<Action>(r#"{"do":"repair_all"}"#).is_ok());
    }

    #[test]
    fn cities() {
        let mut s = save();
        let all = s.cities("ETS2");
        assert!(all.len() > 600);
        assert_eq!(all.iter().filter(|c| c.visited).count(), 2);
        assert_eq!(all.iter().find(|c| c.id == "berlin").unwrap().count, 3);
        s.set_visited(&["roma".into()], true).unwrap();
        s.set_visited(&["paris".into()], false).unwrap();
        let e = s.0.unit("economy").unwrap();
        assert_eq!(e.array("visited_cities"), vec!["berlin", "roma"]);
        assert_eq!(e.array("visited_cities_count"), vec!["3", "1"]);
        s.set_visited_all("ETS2", true).unwrap();
        assert!(s.cities("ETS2").iter().all(|c| c.visited));
        assert!(s.cities("ATS").iter().all(|c| !c.visited));
        let n = s.0.unit("economy").unwrap().array("visited_cities").len();
        assert_eq!(s.0.unit("economy").unwrap().get_i64("visited_cities"), Some(n as i64));
        assert_eq!(s.0.unit("economy").unwrap().array("visited_cities_count").len(), n);
    }

    #[test]
    fn cfg_edit() {
        let c = "uset g_foo \"1\"
uset g_save_format \"1\"
";
        assert_eq!(set_cfg_value(c, "g_save_format", "2"), "uset g_foo \"1\"
uset g_save_format \"2\"
");
        assert!(set_cfg_value("uset a \"1\"", "g_save_format", "2").contains("uset g_save_format \"2\""));
    }

    #[test]
    fn plate_markup_is_hidden_and_replaced() {
        assert_eq!(plain_plate("DU<offset hshift=4><img src=/x.mat>BU 232|germany"), "DU BU 232");
        let mut s = save();
        s.0.unit_mut("vehicle").unwrap().set("license_plate", "\"DU<img src=/a.mat>BU 1|germany\"");
        assert_eq!(s.vehicles()[0].plate, "DU BU 1");
        s.set_plate("_nameless.t1", "HELLO").unwrap();
        assert_eq!(s.vehicles()[0].plate, "HELLO");
        assert_eq!(s.0.unit_by_name("_nameless.t1").unwrap().get("license_plate"), Some("\"HELLO|germany\""));
        assert!(s.set_plate("_nameless.t1", "a<b").is_err());
    }

    #[test]
    fn drivers() {
        let mut s = save();
        s.set_driver_skill("_nameless.d1", "adr", 63).unwrap();
        assert_eq!(s.drivers()[0].skills[0].1, 63);
        s.max_all_drivers();
        assert!(s.drivers()[0].skills.iter().skip(1).all(|k| k.1 == 6));
    }

    /// Runs only when TSE_REAL_SAVE points at a real game.sii; prints what the editor sees.
    #[test]
    fn real_save_if_provided() {
        let Ok(p) = std::env::var("TSE_REAL_SAVE") else { return };
        let mut s = Save(sii::read(&std::fs::read(p).unwrap()).unwrap());
        let o = s.overview().unwrap();
        println!("overview: {o:?}");
        for v in s.vehicles() {
            println!("vehicle: {v:?}");
        }
        let g = s.garages();
        println!("garages: {} (owned {})", g.len(), g.iter().filter(|x| x.status != 0).count());
        println!("drivers: {}", s.drivers().len());
        for st in [6, 2, 3] {
            if let Some(g) = s.garages().into_iter().find(|g| g.status == st) {
                let u = s.0.unit_by_name(&g.id).unwrap();
                let keys: Vec<String> = u.props.iter().filter(|(k, _)| !k.contains('[')).map(|(k, v)| format!("{k}={v}")).collect();
                println!("garage status {st} {}: {:?} vehicles-slots={}", g.city, keys, u.array("vehicles").len());
            }
        }
        println!("ets2 cities visited: {}", s.cities("ETS2").iter().filter(|c| c.visited).count());
        let mut shown = 0;
        for u in &s.0.units {
            for (k, v) in u.props.iter().filter(|(_, v)| v.contains(") (") && !v.starts_with("(0, 0, 0)")) {
                if shown < 6 {
                    println!("placement {} {} = {}", u.class, k, v);
                }
                shown += 1;
            }
        }
        println!("nonzero placements: {shown}");
        // edit + text round trip
        s.set_money(123_456_789).unwrap();
        s.repair_all();
        let back = Save(sii::parse(&s.0.to_text()).unwrap());
        assert_eq!(back.overview().unwrap().money, 123_456_789);
        assert_eq!(back.0.units.len(), s.0.units.len());
    }
}
