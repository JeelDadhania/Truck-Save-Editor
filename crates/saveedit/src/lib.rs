//! Typed edits on top of the generic `sii` model: money, skills, vehicles, garages, drivers.

use serde::{Deserialize, Serialize};
use sii::{Sii, Unit};

pub mod profile;
mod views;
mod teleport;
mod coach;
pub use coach::*;
pub use teleport::Teleport;
pub use views::*;
mod market;
pub use market::*;
mod parts;
pub use parts::*;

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

// ---------- colors ----------

/// A saved color is one number: 0xAABBGGRR. `0` is an empty slot and `nil` means opaque white.
pub fn color_from_text(s: &str) -> Option<String> {
    let v: u32 = match s {
        "0" => return None,
        "nil" => 0xFFFF_FFFF,
        n => n.parse().ok()?,
    };
    Some(format!("#{:02x}{:02x}{:02x}", v & 0xFF, (v >> 8) & 0xFF, (v >> 16) & 0xFF))
}

pub fn color_to_text(hex: &str) -> Result<String> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6).ok_or_else(|| format!("bad color {hex}"))?;
    let n = u32::from_str_radix(h, 16).map_err(|_| format!("bad color {hex}"))?;
    let (r, g, b) = ((n >> 16) & 0xFF, (n >> 8) & 0xFF, n & 0xFF);
    let v = 0xFF00_0000 | (b << 16) | (g << 8) | r;
    Ok(if v == 0xFFFF_FFFF { "nil".into() } else { v.to_string() })
}

impl Save {
    pub fn set_colors(&mut self, colors: &[Option<String>]) -> Result<()> {
        if colors.len() > 64 {
            return Err("at most 64 color slots".into());
        }
        let vals: Result<Vec<String>> = colors.iter().map(|c| c.as_deref().map_or(Ok("0".to_string()), color_to_text)).collect();
        set_array(self.economy_mut()?, "user_colors", &vals?);
        Ok(())
    }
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

/// The tags the game's own screens use to fill an area with one colour, and plate files use to colour text.
const FILL_TAG: &str = "<img src=/material/ui/white.mat color=";
const TEXT_TAG: &str = "<color value=";

/// "#rrggbb" -> the game's "FFBBGGRR" (it writes colours blue first).
fn game_color(hex: &str) -> Result<String> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("a colour must look like #rrggbb")?;
    Ok(format!("FF{}{}{}", &h[4..6], &h[2..4], &h[0..2]).to_uppercase())
}

/// The colour written right after `tag`, back as "#rrggbb"; see-through colours do not count.
fn color_after(raw: &str, tag: &str) -> Option<String> {
    let v = raw.split_once(tag)?.1.get(..8)?;
    (v.starts_with("FF") && v.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("#{}{}{}", &v[6..8], &v[4..6], &v[2..4]).to_lowercase())
}

/// (text colour, plate colour) of a stored plate.
pub(crate) fn plate_colors(raw: &str) -> (Option<String>, Option<String>) {
    (color_after(raw, TEXT_TAG), color_after(raw, FILL_TAG))
}

/// Plate text without its country suffix and formatting tags (`<img ...>` etc become a space).
pub(crate) fn plain_plate(raw: &str) -> String {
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

pub(crate) fn array_owned(u: &Unit, key: &str) -> Vec<String> {
    u.array(key).into_iter().map(String::from).collect()
}

fn is_wear_key(k: &str) -> bool {
    k == "wear" || k.ends_with("_wear") || k.starts_with("wheels_wear[") || k == "cargo_damage"
}

// ---------- model ----------

#[derive(Debug, Serialize, Clone)]
pub struct Overview {
    pub money: i64,
    pub xp: i64,
    pub skills: Vec<(String, i64)>,
    pub loan_limit: i64,
    pub total_distance: i64,
    pub hq_city: String,
    /// Your saved paint colors as "#rrggbb"; null is an empty slot.
    pub colors: Vec<Option<String>>,
    /// XP needed for each of the first levels; later levels repeat the last step.
    pub level_steps: Vec<i64>,
    /// truck dealers and recruitment agencies already discovered, out of the cities this save knows
    pub dealers_unlocked: usize,
    pub recruitment_unlocked: usize,
    pub city_total: usize,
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
            hq_city: self.player().and_then(|p| p.get("hq_city")).unwrap_or("").to_string(),
            colors: eco.array("user_colors").into_iter().map(color_from_text).collect(),
            level_steps: level_steps(self.game_tag()),
            dealers_unlocked: eco.array("unlocked_dealers").len(),
            recruitment_unlocked: eco.array("unlocked_recruitments").len(),
            city_total: self.save_cities().len(),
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

    /// Reset wear/damage of one vehicle and the parts attached to it.
    pub fn repair(&mut self, id: &str) -> Result<()> {
        let parts = array_owned(self.0.unit_by_name(id).ok_or("vehicle not found")?, "accessories");
        for name in std::iter::once(id.to_string()).chain(parts) {
            if let Ok(u) = self.named_mut(&name) {
                // an array's own line holds its length, not a wear value
                let arrays: Vec<String> = u.props.iter().filter_map(|(k, _)| k.split_once('[').map(|x| x.0.to_string())).collect();
                for (k, v) in u.props.iter_mut() {
                    if is_wear_key(k) && !arrays.contains(k) {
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

    /// Replaces the plate text (keeping the country), optionally with a text colour and a plate colour
    /// ("#rrggbb"). Other special formatting of the old plate is dropped.
    pub fn set_plate(&mut self, id: &str, text: &str, color: Option<&str>, fill: Option<&str>) -> Result<()> {
        if text.contains('|') || text.contains('<') || text.contains('>') {
            return Err("plate cannot contain | < or >".into());
        }
        let u = self.named_mut(id)?;
        let old = sii::unquote(u.get("license_plate").ok_or("vehicle has no plate")?);
        let country = old.rsplit_once('|').map(|x| x.1).unwrap_or("");
        let mut plate = text.to_string();
        if color.is_some() || fill.is_some() {
            let ink = match color {
                Some(c) => format!("{TEXT_TAG}{}>", game_color(c)?),
                None => format!("{TEXT_TAG}FF000000>"),
            };
            plate = format!("<align hstyle=center vstyle=center>{ink}{text}</color></align>");
            if let Some(f) = fill {
                plate = format!("{FILL_TAG}{} xscale=stretch yscale=stretch><ret>{plate}", game_color(f)?);
            }
        }
        u.set("license_plate", sii::quote(&format!("{plate}|{country}")));
        Ok(())
    }

    pub fn max_all_drivers(&mut self) {
        for u in self.0.units.iter_mut().filter(|u| u.class == "driver_ai") {
            for k in SKILLS {
                u.set(k, if k == "adr" { 63 } else { 6 });
            }
        }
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
    SetPlate {
        id: String,
        text: String,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        fill: Option<String>,
    },
    SetGarageSize { id: String, status: i64 },
    SetDriverSkill { id: String, key: String, value: i64 },
    MaxAllDrivers,
    SetHq { city: String },
    PastePaint { id: String, data: String },
    RemovePart { id: String, part: String },
    SetPart { id: String, slot: String, path: String },
    PasteParts { id: String, data: String, scope: String },
    HireDriver { id: String, garage: String },
    FireDriver { id: String },
    MoveVehicle { id: String, garage: String },
    SetCargoSeeds { companies: Vec<String>, mode: String },
    SetJob(JobSpec),
    SetColors { colors: Vec<Option<String>> },
    RepairPart { id: String, part: String },
    SetCurrent { id: String },
    SetVisited { ids: Vec<String>, visited: bool },
    SetVisitedAll { game: String, visited: bool },
    UnlockPlaces { dealers: bool, recruitment: bool },
    QuickTravel,
    MoveTruck { placement: String },
    SetCoachXp { value: i64 },
    SetCoachSkill { key: String, value: i64 },
    SetCoachDistance { value: i64 },
    SetCoachPassengers { value: i64 },
    PerfectCoachSatisfaction,
    DiscoverBusStops,
    SetCoachJob(CoachJob),
}

impl Save {
    pub fn apply(&mut self, a: &Action) -> Result<()> {
        match a {
            Action::SetCoachXp { value } => self.set_coach_xp(*value),
            Action::SetCoachSkill { key, value } => self.set_coach_skill(key, *value),
            Action::SetCoachDistance { value } => self.set_coach_distance(*value),
            Action::SetCoachPassengers { value } => self.set_coach_passengers(*value),
            Action::PerfectCoachSatisfaction => self.perfect_coach_satisfaction(),
            Action::DiscoverBusStops => Ok(self.discover_bus_stops()),
            Action::SetCoachJob(job) => self.set_coach_job(job),
            Action::SetMoney { value } => self.set_money(*value),
            Action::SetXp { value } => self.set_xp(*value),
            Action::SetLoanLimit { value } => self.set_loan_limit(*value),
            Action::SetSkill { key, value } => self.set_skill(key, *value),
            Action::RepairAll => Ok(self.repair_all()),
            Action::Repair { id } => self.repair(id),
            Action::Refuel { id } => self.refuel(id),
            Action::SetPlate { id, text, color, fill } => self.set_plate(id, text, color.as_deref(), fill.as_deref()),
            Action::SetGarageSize { id, status } => self.set_garage_size(id, *status),
            Action::SetDriverSkill { id, key, value } => self.set_driver_skill(id, key, *value),
            Action::MaxAllDrivers => Ok(self.max_all_drivers()),
            Action::SetHq { city } => self.set_hq(city),
            Action::PastePaint { id, data } => self.paste_paint(id, data),
            Action::RemovePart { id, part } => self.remove_part(id, part),
            Action::SetPart { id, slot, path } => self.set_part(id, slot, path),
            Action::PasteParts { id, data, scope } => self.paste_parts(id, data, scope),
            Action::HireDriver { id, garage } => self.hire_driver(id, garage),
            Action::FireDriver { id } => self.fire_driver(id),
            Action::MoveVehicle { id, garage } => self.move_vehicle(id, garage),
            Action::SetCargoSeeds { companies, mode } => self.set_cargo_seeds(companies, mode),
            Action::SetJob(j) => self.set_job(j),
            Action::SetColors { colors } => self.set_colors(colors),
            Action::RepairPart { id, part } => self.repair_part(id, part),
            Action::SetCurrent { id } => self.set_current(id),
            Action::SetVisited { ids, visited } => self.set_visited(ids, *visited),
            Action::SetVisitedAll { game, visited } => self.set_visited_all(game, *visited),
            Action::UnlockPlaces { dealers, recruitment } => self.unlock_places(*dealers, *recruitment),
            Action::QuickTravel => self.quick_travel(),
            Action::MoveTruck { placement } => self.move_truck(placement),
        }
    }
}

pub(crate) fn garage_capacity(status: i64) -> Option<usize> {
    match status {
        0 => Some(0),
        6 => Some(1),
        2 => Some(3),
        3 => Some(5),
        _ => None,
    }
}

pub(crate) fn garage_size(status: i64) -> &'static str {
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
 drivers_offer: 1
 drivers_offer[0]: _nameless.d1
 driver_pool: 1
 driver_pool[0]: _nameless.d2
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
 hq_city: paris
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
 accessories: 3
 accessories[0]: _nameless.w1
 accessories[1]: _nameless.pj
 accessories[2]: _nameless.model
}
vehicle_paint_job_accessory : _nameless.pj {
 mask_r_color: (1, 0, 0)
 base_color: (0.5, 0.5, 0.5)
 data_path: "/def/vehicle/truck/scania.r_2016/paint_job/a.sii"
 refund: 10
}
vehicle_accessory : _nameless.model {
 data_path: "/def/vehicle/truck/scania.r_2016/data.sii"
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
driver_ai : _nameless.d2 {
 adr: 0
 heavy: 0
 hometown: ""
 current_city: ""
 assigned_truck: null
 adopted_truck: null
 assigned_trailer: null
 adopted_trailer: null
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
        s.set_plate("_nameless.t1", "HELLO", None, None).unwrap();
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
        s.set_garage_size("garage.berlin", 3).unwrap();
        s.set_garage_size("garage.paris", 3).unwrap();
        let g = s.0.unit_by_name("garage.paris").unwrap();
        assert_eq!(g.array("vehicles").len(), 5);
        assert_eq!(g.get("vehicles"), Some("5"));
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("drivers").len(), 5);
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("trailers").len(), 0, "trailers are not padded");
        assert!(s.garages().iter().all(|g| g.size == "Large"));
    }

    #[test]
    fn garage_shrink_and_sell_rules() {
        let mut s = save();
        s.set_garage_size("garage.paris", 3).unwrap();
        assert!(s.set_garage_size("garage.paris", 0).is_err(), "the HQ cannot be sold");
        s.set_garage_size("garage.berlin", 2).unwrap();
        s.set_hq("berlin").unwrap();
        // park a vehicle in slot 4, then try to shrink: refused, nothing changed
        s.named_mut("garage.paris").unwrap().set("vehicles[4]", "_nameless.t1");
        assert!(s.set_garage_size("garage.paris", 2).is_err());
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("vehicles").len(), 5);
        assert!(s.set_garage_size("garage.paris", 0).is_err());
        // free the slot: shrinking and selling now work
        s.named_mut("garage.paris").unwrap().set("vehicles[4]", "null");
        s.set_garage_size("garage.paris", 2).unwrap();
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("vehicles").len(), 3);
        s.set_garage_size("garage.paris", 0).unwrap();
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().get("vehicles"), Some("0"));
        assert_eq!(s.garages().iter().find(|g| g.id == "garage.paris").unwrap().size, "Not owned");
    }

    #[test]
    fn wheel_arrays_keep_their_length_on_repair() {
        let mut s = save();
        let w = s.named_mut("_nameless.w1").unwrap();
        w.props.push(("wheels_wear".into(), "2".into()));
        w.props.push(("wheels_wear[0]".into(), "&3f000000".into()));
        w.props.push(("wheels_wear[1]".into(), "&3f000000".into()));
        s.repair("_nameless.t1").unwrap();
        let w = s.0.unit_by_name("_nameless.w1").unwrap();
        assert_eq!(w.get("wheels_wear"), Some("2"), "the array length must survive");
        assert_eq!(w.array("wheels_wear"), vec!["0", "0"]);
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
    fn unlock_dealers_and_recruitment() {
        let mut s = save();
        let total = s.overview().unwrap().city_total;
        assert!(total >= 2, "the sample save knows at least its garage cities");
        let a: Action = serde_json::from_str(r#"{"do":"unlock_places","dealers":true,"recruitment":false}"#).unwrap();
        s.apply(&a).unwrap();
        let o = s.overview().unwrap();
        assert_eq!((o.dealers_unlocked, o.recruitment_unlocked), (total, 0));
        s.unlock_places(false, true).unwrap();
        s.unlock_places(true, true).unwrap(); // doing it again adds nothing
        let e = s.0.unit("economy").unwrap();
        assert_eq!(e.array("unlocked_dealers").len(), total);
        assert_eq!(e.array("unlocked_recruitments").len(), total);
        assert_eq!(e.get_i64("unlocked_dealers"), Some(total as i64));
        assert!(e.array("unlocked_dealers").contains(&"berlin"));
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
        assert!(s.cities("ATS").iter().filter(|c| c.game == "ATS").all(|c| !c.visited));
        let n = s.0.unit("economy").unwrap().array("visited_cities").len();
        assert_eq!(s.0.unit("economy").unwrap().get_i64("visited_cities"), Some(n as i64));
        assert_eq!(s.0.unit("economy").unwrap().array("visited_cities_count").len(), n);
    }

    #[test]
    fn level_table_matches_the_real_save() {
        let steps = level_steps("ETS2");
        assert_eq!(level_of(&steps, 0), 0);
        assert_eq!(level_of(&steps, 199), 0);
        assert_eq!(level_of(&steps, 200), 1);
        // the real save sits at the top of level 150 (XP 922499 of 922500)
        assert_eq!(level_of(&steps, 922_499), 150);
        assert_eq!(xp_for_level(&steps, 150), 922_499);
        for l in 0..=160 {
            assert_eq!(level_of(&steps, xp_for_level(&steps, l)), l, "level {l}");
        }
        assert_eq!(level_name(0), "Newbie");
        assert_eq!(level_name(49), "King of the Road");
        assert_eq!(level_name(150), "Divine Champion");
    }

    #[test]
    fn hq_part_repair_and_current_vehicle() {
        let mut s = save();
        assert_eq!(s.overview().unwrap().hq_city, "paris");
        assert!(s.set_hq("berlin").is_err(), "an unowned garage cannot be the HQ");
        s.set_garage_size("garage.berlin", 2).unwrap();
        s.set_hq("berlin").unwrap();
        assert_eq!(s.overview().unwrap().hq_city, "berlin");
        assert!(s.garages().iter().find(|g| g.id == "garage.berlin").unwrap().hq);

        s.repair_part("_nameless.t1", "engine").unwrap();
        let v = &s.vehicles()[0];
        assert_eq!((v.engine, v.chassis > 0.0), (0.0, true), "only the engine is repaired");
        s.repair_part("_nameless.t1", "chassis").unwrap();
        assert_eq!(s.vehicles()[0].chassis, 0.0);
        assert!(s.repair_part("_nameless.t1", "nonsense").is_err());

        // trailer: cargo damage is its own part
        assert!(s.vehicles()[1].cargo_damage > 0.0);
        s.repair_part("_nameless.tr1", "cargo").unwrap();
        assert_eq!(s.vehicles()[1].cargo_damage, 0.0);
        s.set_current("_nameless.tr1").unwrap();
        assert_eq!(s.0.unit("player").unwrap().get("assigned_trailer"), Some("_nameless.tr1"));
        s.set_current("_nameless.t1").unwrap();
        assert_eq!(s.0.unit("player").unwrap().get("assigned_truck"), Some("_nameless.t1"));
        assert!(s.set_current("_nameless.d1").is_err(), "only your own trucks and trailers");
    }

    #[test]
    fn colors_round_trip() {
        // a real saved color from a game save
        assert_eq!(color_from_text("4282859322").map(|c| color_to_text(&c).unwrap()), Some("4282859322".to_string()));
        assert_eq!(color_from_text("0"), None);
        assert_eq!(color_from_text("nil").as_deref(), Some("#ffffff"));
        assert_eq!(color_to_text("#ffffff").unwrap(), "nil");
        assert_eq!(color_to_text("#ff0000").unwrap(), "4278190335"); // red: 0xFF0000FF
        assert!(color_to_text("red").is_err());
        let mut s = save();
        s.set_colors(&[Some("#102030".into()), None, Some("#ffffff".into())]).unwrap();
        let o = s.overview().unwrap();
        assert_eq!(o.colors, vec![Some("#102030".to_string()), None, Some("#ffffff".to_string())]);
        assert_eq!(s.0.unit("economy").unwrap().get("user_colors"), Some("3"));
        assert!(s.set_colors(&vec![None; 65]).is_err());
    }

    #[test]
    fn paint_copy_and_paste() {
        let mut s = save();
        let text = s.copy_paint("_nameless.t1").unwrap();
        assert!(text.starts_with("TSE-PAINT1:"));
        // change the colors, then paste the copy back
        let pj = s.named_mut("_nameless.pj").unwrap();
        pj.set("base_color", "(0, 0, 0)");
        pj.set("data_path", "\"/def/vehicle/truck/other/paint_job/z.sii\"");
        s.paste_paint("_nameless.t1", &text).unwrap();
        let pj = s.0.unit_by_name("_nameless.pj").unwrap();
        assert_eq!(pj.get("base_color"), Some("(0.5, 0.5, 0.5)"));
        assert_eq!(pj.get("data_path"), Some("\"/def/vehicle/truck/scania.r_2016/paint_job/a.sii\""), "same model: the paint file comes along");
        // a different model only receives the colors
        let other = text.replace("scania.r_2016", "man.tgx").replace("(0.5, 0.5, 0.5)", "(0.1, 0.2, 0.3)");
        s.paste_paint("_nameless.t1", &other).unwrap();
        let pj = s.0.unit_by_name("_nameless.pj").unwrap();
        assert_eq!(pj.get("base_color"), Some("(0.1, 0.2, 0.3)"));
        assert!(pj.get("data_path").unwrap().contains("scania.r_2016"), "kept its own paint file");
        assert!(s.paste_paint("_nameless.t1", "garbage").is_err());
    }

    #[test]
    fn move_vehicles_between_garages() {
        let mut s = save();
        s.set_garage_size("garage.berlin", 3).unwrap();
        s.named_mut("garage.paris").unwrap().set("vehicles[0]", "_nameless.t1");
        assert_eq!(s.vehicles()[0].garage.as_deref(), Some("Paris"));
        s.move_vehicle("_nameless.t1", "garage.berlin").unwrap();
        assert_eq!(s.vehicles()[0].garage.as_deref(), Some("Berlin"));
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("vehicles"), vec!["null", "null", "null"], "slot is freed, count unchanged");
        assert!(s.move_vehicle("_nameless.t1", "garage.madrid").is_err(), "not an owned garage");
        // trailers are a plain list
        s.move_vehicle("_nameless.tr1", "garage.berlin").unwrap();
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("trailers"), vec!["_nameless.tr1"]);
        s.move_vehicle("_nameless.tr1", "garage.paris").unwrap();
        assert_eq!(s.0.unit_by_name("garage.berlin").unwrap().array("trailers").len(), 0);
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("trailers"), vec!["_nameless.tr1"]);
        // a full garage refuses
        for i in 0..5 {
            s.named_mut("garage.berlin").unwrap().set(&format!("vehicles[{i}]"), format!("_nameless.x{i}"));
        }
        assert!(s.move_vehicle("_nameless.t1", "garage.berlin").unwrap_err().contains("full"));
    }

    #[test]
    fn hire_and_fire() {
        let mut s = save();
        let d = s.drivers();
        assert_eq!((d[0].status, d[1].status), ("offer", "pool"), "offered drivers come before the reserve");
        s.set_garage_size("garage.paris", 3).unwrap();
        s.hire_driver("_nameless.d1", "garage.paris").unwrap();
        assert!(s.drivers()[0].hired);
        assert_eq!(s.0.unit("economy").unwrap().get("drivers_offer"), Some("0"));
        assert_eq!(s.0.unit("player").unwrap().array("drivers"), vec!["_nameless.d1"]);
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("drivers")[0], "_nameless.d1");
        let dr = s.0.unit_by_name("_nameless.d1").unwrap();
        assert_eq!((dr.get("hometown"), dr.get("current_city")), (Some("paris"), Some("paris")));
        assert!(s.hire_driver("_nameless.d1", "garage.paris").is_err(), "already hired");
        assert!(s.hire_driver("_nameless.d2", "garage.madrid").is_err(), "unowned garage");
        // the reserve works too, and a full garage refuses
        for i in 1..5 {
            s.named_mut("garage.paris").unwrap().set(&format!("drivers[{i}]"), format!("_nameless.x{i}"));
        }
        assert!(s.hire_driver("_nameless.d2", "garage.paris").unwrap_err().contains("free driver slot"));
        s.named_mut("garage.paris").unwrap().set("drivers[4]", "null");
        s.hire_driver("_nameless.d2", "garage.paris").unwrap();
        assert_eq!(s.0.unit("economy").unwrap().get("driver_pool"), Some("0"));
        // fire: back into the pool, slot freed, truck links cleared
        s.fire_driver("_nameless.d1").unwrap();
        assert_eq!(s.0.unit("player").unwrap().array("drivers"), vec!["_nameless.d2"]);
        assert_eq!(s.0.unit_by_name("garage.paris").unwrap().array("drivers")[0], "null");
        assert_eq!(s.0.unit("economy").unwrap().array("driver_pool"), vec!["_nameless.d1"]);
        assert_eq!(s.0.unit_by_name("_nameless.d1").unwrap().get("hometown"), Some("\"\""));
        assert!(s.fire_driver("_nameless.d1").is_err(), "not hired any more");
        assert!(s.fire_driver("_nameless.t1").is_err(), "not a driver");
        assert_eq!(sii::parse(&s.0.to_text()).unwrap(), s.0);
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
    fn plate_colours_are_written_blue_first_and_read_back() {
        let mut s = save();
        s.set_plate("_nameless.t1", "HELLO", Some("#ff0000"), Some("#ac2e3e")).unwrap();
        let raw = s.0.unit_by_name("_nameless.t1").unwrap().get("license_plate").unwrap().to_string();
        assert!(raw.contains("color=FF3E2EAC") && raw.contains("<color value=FF0000FF>HELLO") && raw.ends_with("|germany\""), "{raw}");
        let v = &s.vehicles()[0];
        assert_eq!((v.plate.as_str(), v.plate_color.as_deref(), v.plate_fill.as_deref()), ("HELLO", Some("#ff0000"), Some("#ac2e3e")));
        assert!(s.set_plate("_nameless.t1", "A", Some("red"), None).is_err());
        s.set_plate("_nameless.t1", "A", None, None).unwrap();
        assert_eq!((s.vehicles()[0].plate_color.clone(), s.vehicles()[0].plate_fill.clone()), (None, None));
    }

    #[test]
    fn plate_markup_is_hidden_and_replaced() {
        assert_eq!(plain_plate("DU<offset hshift=4><img src=/x.mat>BU 232|germany"), "DU BU 232");
        let mut s = save();
        s.0.unit_mut("vehicle").unwrap().set("license_plate", "\"DU<img src=/a.mat>BU 1|germany\"");
        assert_eq!(s.vehicles()[0].plate, "DU BU 1");
        s.set_plate("_nameless.t1", "HELLO", None, None).unwrap();
        assert_eq!(s.vehicles()[0].plate, "HELLO");
        assert_eq!(s.0.unit_by_name("_nameless.t1").unwrap().get("license_plate"), Some("\"HELLO|germany\""));
        assert!(s.set_plate("_nameless.t1", "a<b", None, None).is_err());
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
        let d = s.drivers();
        println!("drivers: {} (hired {}); first pool: {:?}", d.len(), d.iter().filter(|x| x.hired).count(), d.first().map(|x| (&x.name, &x.home)));
        let c = s.cities("ETS2");
        println!("cities listed {} visited {} (first: {:?})", c.len(), c.iter().filter(|x| x.visited).count(), c.first().map(|x| (&x.name, &x.code)));
        for g in s.garages().iter().take(3) {
            println!("garage: {g:?}");
        }
        for st in [6, 2, 3] {
            if let Some(g) = s.garages().into_iter().find(|g| g.status == st) {
                let u = s.0.unit_by_name(&g.id).unwrap();
                let keys: Vec<String> = u.props.iter().filter(|(k, _)| !k.contains('[')).map(|(k, v)| format!("{k}={v}")).collect();
                println!("garage status {st} {}: {:?} vehicles-slots={}", g.city, keys, u.array("vehicles").len());
            }
        }
        println!("ets2 cities visited: {}", s.cities("ETS2").iter().filter(|c| c.visited).count());
        {
            let d = s.drivers();
            println!("driver groups: hired {} offered {} reserve {}", d.iter().filter(|x| x.status == "hired").count(), d.iter().filter(|x| x.status == "offer").count(), d.iter().filter(|x| x.status == "pool").count());
            if let (Some(o), Some(g)) = (d.iter().find(|x| x.status == "offer"), s.garages().into_iter().find(|g| g.status != 0 && g.drivers < g.capacity)) {
                s.hire_driver(&o.id, &g.id).unwrap();
                println!("hired {} into {}; hired now {}", o.name, g.city, s.drivers().iter().filter(|x| x.hired).count());
                s.fire_driver(&o.id).unwrap();
                assert_eq!(s.drivers().iter().filter(|x| x.hired).count(), 0);
            }
        }
        {
            let trucks: Vec<_> = s.vehicles().into_iter().filter(|v| v.kind == "truck").collect();
            if let Some(t0) = trucks.first() {
                let pv = s.parts_view(&t0.id).unwrap();
                println!("parts of {}: {} (core {}, tuning {}, wheels {}), slots with options {}", pv.model_name, pv.parts.len(),
                    pv.parts.iter().filter(|p| p.group == "core").count(), pv.parts.iter().filter(|p| p.group == "tuning").count(), pv.parts.iter().filter(|p| p.group == "wheels").count(), pv.options.len());
                if let Some(t) = pv.parts.iter().find(|p| p.group == "tuning") {
                    let before = pv.parts.len();
                    s.remove_part(&t0.id, &t.id).unwrap();
                    assert_eq!(s.parts_view(&t0.id).unwrap().parts.len(), before - 1);
                    if let Some(o) = s.parts_view(&t0.id).unwrap().options.get(&t.slot).and_then(|o| o.iter().find(|o| o.path == t.path)) {
                        s.set_part(&t0.id, &t.slot, &o.path).unwrap();
                        assert_eq!(s.parts_view(&t0.id).unwrap().parts.len(), before, "removed part put back from another truck");
                    }
                }
                // copy a setup onto another truck of the same model; with only one, paste it onto itself
                let target = trucks.iter().skip(1).find(|t| t.name == t0.name).unwrap_or(t0);
                let text = s.copy_parts(&t0.id).unwrap();
                let n = s.parts_view(&t0.id).unwrap().parts.len();
                s.paste_parts(&target.id, &text, "whole").unwrap();
                assert_eq!(s.parts_view(&target.id).unwrap().parts.len(), n, "whole setup paste keeps the part count");
                s.paste_parts(&target.id, &text, "tuning").unwrap();
                println!("whole + tuning paste onto {} ok ({} parts, setup text {} chars)", target.name, n, text.len());
                assert_eq!(sii::parse(&s.0.to_text()).unwrap().units.len(), s.0.units.len());
            } else {
                println!("this save has no trucks of its own");
            }
        }
        let vs = s.vehicles();
        if vs.len() >= 2 {
            let paint = s.copy_paint(&vs[0].id).unwrap();
            println!("paint copy: {} chars: {}", paint.len(), &paint[..paint.len().min(140)]);
            s.paste_paint(&vs[1].id, &paint).unwrap_or(());
            if s.0.unit_by_name("garage.berlin").is_some_and(|g| g.get_i64("status") != Some(0)) {
                s.move_vehicle(&vs[0].id, "garage.berlin").unwrap_or(());
            }
            println!("moved truck to: {:?}", s.vehicles()[0].garage);
        }
        let mk = s.market();
        println!("market: {} companies, {} cargos, {} distances, game_time {}", mk.companies.len(), mk.cargos.len(), mk.distances.len(), mk.game_time);
        let busy = mk.companies.iter().find(|c| c.offers.iter().any(|o| !o.empty)).unwrap();
        println!("first company: {} / {} slots {} seeds {:?} offers {:?}", busy.name, busy.city, busy.slots, &busy.seeds[..3.min(busy.seeds.len())], busy.offers.iter().filter(|o| !o.empty).take(2).map(|o| (&o.cargo, &o.target_name, o.distance, o.minutes_left, o.urgency)).collect::<Vec<_>>());
        // write a job built only from things already in the save, then check it reads back
        let (cargo, opt) = { let c = &mk.cargos[0]; (c.id.clone(), c.options[0].clone()) };
        let dest = mk.companies.iter().find(|c| c.id != busy.id).unwrap();
        s.set_job(&JobSpec { company: busy.id.clone(), slot: 0, target: format!("{}.{}", dest.key, dest.city_id), cargo: cargo.clone(), urgency: 1, distance: 500, hours: 48,
            variant: opt.variant, definition: opt.definition, units: opt.units, fill: opt.fill, truck: opt.truck, ferry_time: 0, ferry_price: 0 }).unwrap();
        let again = Save(sii::parse(&s.0.to_text()).unwrap()).market();
        let o = &again.companies.iter().find(|c| c.id == busy.id).unwrap().offers[0];
        assert_eq!((o.cargo_id.as_str(), o.minutes_left, o.distance), (cargo.as_str(), 48 * 60, 500));
        // edit + text round trip
        s.set_money(123_456_789).unwrap();
        s.repair_all();
        let back = Save(sii::parse(&s.0.to_text()).unwrap());
        assert_eq!(back.overview().unwrap().money, 123_456_789);
        assert_eq!(back.0.units.len(), s.0.units.len());
    }
}
