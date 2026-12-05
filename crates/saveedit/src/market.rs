//! Cargo market (offer seeds) and freight market (writing job offers into a company's slots).

use super::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

const EMPTY: &str = "4294967295";
const COMPANY_PREFIX: &str = "company.volatile.";

fn table(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines().filter_map(|l| l.split_once(';')).collect()
}

pub(crate) fn cargo_display(id: &str) -> String {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    let key = id.strip_prefix("cargo.").unwrap_or(id);
    T.get_or_init(|| table(include_str!("../data/cargo_names.csv"))).get(key).map_or_else(|| title_case(key), |v| v.to_string())
}

/// A company's proper name ("cont_port" -> "Container port")
pub fn company_display(key: &str) -> String {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| table(include_str!("../data/company_names.csv"))).get(key).map_or_else(|| title_case(key), |v| v.to_string())
}

fn title_case(s: &str) -> String {
    s.split(['_', ' ']).filter(|w| !w.is_empty()).map(|w| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    }).collect::<Vec<_>>().join(" ")
}

/// "company.volatile.ns_oil.amsterdam" -> ("ns_oil", "amsterdam")
fn split_company(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(COMPANY_PREFIX)?.rsplit_once('.')
}

// ---------- data shown in the UI ----------

#[derive(Debug, Serialize, Clone)]
pub struct Offer {
    pub slot: usize,
    pub empty: bool,
    /// "company.city" as the game writes it
    pub target: String,
    pub target_name: String,
    pub cargo_id: String,
    pub cargo: String,
    pub urgency: i64,
    pub distance: i64,
    pub minutes_left: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct CompanyRef {
    pub id: String,
    pub key: String,
    pub name: String,
    pub city_id: String,
    pub city: String,
    pub code: String,
    pub slots: usize,
    pub seeds: Vec<i64>,
    pub offers: Vec<Offer>,
}

#[derive(Debug, Serialize, Clone)]
pub struct TrailerOption {
    pub variant: String,
    pub definition: String,
    pub units: i64,
    pub fill: String,
    pub truck: String,
    pub seen: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct CargoInfo {
    pub id: String,
    pub name: String,
    pub options: Vec<TrailerOption>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Distance {
    pub from_city: String,
    pub to: String,
    pub km: i64,
    pub ferry_time: i64,
    pub ferry_price: i64,
}

#[derive(Debug, Serialize, Clone)]
pub struct Market {
    pub game_time: i64,
    pub companies: Vec<CompanyRef>,
    /// Cargo types and trailer combinations that already appear in this save, so they are known to work.
    pub cargos: Vec<CargoInfo>,
    /// Distances seen between a city and a destination company in this save.
    pub distances: Vec<Distance>,
}

/// One job to write into a company's offer slot.
#[derive(Debug, Deserialize, Clone)]
pub struct JobSpec {
    pub company: String,
    pub slot: usize,
    pub target: String,
    pub cargo: String,
    pub urgency: i64,
    pub distance: i64,
    pub hours: i64,
    pub variant: String,
    pub definition: String,
    pub units: i64,
    pub fill: String,
    pub truck: String,
    #[serde(default)]
    pub ferry_time: i64,
    #[serde(default)]
    pub ferry_price: i64,
}

impl Save {
    fn game_time(&self) -> i64 {
        self.economy().ok().and_then(|e| e.get_i64("game_time")).unwrap_or(0)
    }

    pub fn market(&self) -> Market {
        let now = self.game_time();
        let mut companies = vec![];
        let mut options: BTreeMap<String, BTreeMap<(String, String, i64, String, String), usize>> = BTreeMap::new();
        let mut distances: BTreeMap<(String, String), Distance> = BTreeMap::new();
        // thousands of offers are looked up by name: searching the whole save for each one is slow
        let by_name: HashMap<&str, &sii::Unit> = self.0.units.iter().map(|u| (u.name.as_str(), u)).collect();

        for c in self.0.units.iter().filter(|u| u.class == "company") {
            let Some((key, city)) = split_company(&c.name) else { continue };
            let ids = c.array("job_offer");
            let mut offers = vec![];
            for (slot, jid) in ids.iter().enumerate() {
                let Some(j) = by_name.get(jid) else { continue };
                let target = sii::unquote(j.get("target").unwrap_or("\"\""));
                let empty = target.is_empty() || j.get("expiration_time") == Some(EMPTY);
                let cargo_id = j.get("cargo").unwrap_or("null").to_string();
                let km = j.get_i64("shortest_distance_km").unwrap_or(0);
                if !empty {
                    let seen = options.entry(cargo_id.clone()).or_default();
                    let key4 = (
                        j.get("trailer_variant").unwrap_or("").to_string(),
                        j.get("trailer_definition").unwrap_or("").to_string(),
                        j.get_i64("units_count").unwrap_or(1),
                        j.get("fill_ratio").unwrap_or("1").to_string(),
                        j.get("company_truck").unwrap_or("").to_string(),
                    );
                    *seen.entry(key4).or_default() += 1;
                    distances.entry((city.to_string(), target.clone())).or_insert(Distance {
                        from_city: city.to_string(),
                        to: target.clone(),
                        km,
                        ferry_time: j.get_i64("ferry_time").unwrap_or(0),
                        ferry_price: j.get_i64("ferry_price").unwrap_or(0),
                    });
                }
                let target_name = target.split_once('.').map_or(String::new(), |(co, ci)| format!("{} ({})", company_display(co), city_name(ci)));
                offers.push(Offer {
                    slot,
                    empty,
                    target,
                    target_name,
                    cargo: if empty { String::new() } else { cargo_display(&cargo_id) },
                    cargo_id,
                    urgency: j.get_i64("urgency").filter(|u| *u <= 2).unwrap_or(0),
                    distance: km,
                    minutes_left: if empty { 0 } else { j.get_i64("expiration_time").unwrap_or(0) - now },
                });
            }
            companies.push(CompanyRef {
                id: c.name.clone(),
                key: key.to_string(),
                name: company_display(key),
                city_id: city.to_string(),
                city: city_name(city),
                code: city_code(city),
                slots: ids.len(),
                seeds: c.array("cargo_offer_seeds").iter().filter_map(|s| s.parse().ok()).collect(),
                offers,
            });
        }
        companies.sort_by(|a, b| a.city.to_lowercase().cmp(&b.city.to_lowercase()).then(a.name.cmp(&b.name)));

        let mut cargos: Vec<CargoInfo> = options
            .into_iter()
            .map(|(id, opts)| CargoInfo {
                name: cargo_display(&id),
                options: opts.into_iter().map(|((variant, definition, units, fill, truck), seen)| TrailerOption { variant, definition, units, fill, truck, seen }).collect(),
                id,
            })
            .collect();
        cargos.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Market { game_time: now, companies, cargos, distances: distances.into_values().collect() }
    }

    // ----- cargo market: the seeds that decide which offers appear -----

    /// `reset` empties the seeds (the game rolls new ones); `random` sets ten new random times.
    pub fn set_cargo_seeds(&mut self, companies: &[String], mode: &str) -> Result<()> {
        if mode != "reset" && mode != "random" {
            return Err(format!("unknown mode {mode}"));
        }
        let now = self.game_time();
        let mut rng = Rng::new();
        for id in companies {
            let c = self.named_mut(id)?;
            if c.class != "company" {
                return Err(format!("{id} is not a company"));
            }
            let seeds: Vec<String> = if mode == "reset" { vec![] } else { (0..10).map(|_| (now + 180 + (rng.next() % 1620) as i64).to_string()).collect() };
            set_array(c, "cargo_offer_seeds", &seeds);
        }
        Ok(())
    }

    // ----- freight market: write a job into an offer slot -----

    pub fn set_job(&mut self, j: &JobSpec) -> Result<()> {
        let now = self.game_time();
        if !(0..=2).contains(&j.urgency) {
            return Err("urgency must be standard, important or urgent".into());
        }
        if !(1..=20000).contains(&j.distance) || !(1..=720).contains(&j.hours) || !(1..=50).contains(&j.units) {
            return Err("distance, hours or units are out of range".into());
        }
        if !j.cargo.starts_with("cargo.") || j.variant.is_empty() || j.definition.is_empty() || j.truck.is_empty() {
            return Err("choose a cargo and a trailer".into());
        }
        let (tco, tcity) = j.target.split_once('.').ok_or("destination must look like company.city")?;
        if self.0.unit_by_name(&format!("{COMPANY_PREFIX}{tco}.{tcity}")).is_none() {
            return Err(format!("{} does not exist in this save", j.target));
        }
        let comp = self.0.unit_by_name(&j.company).filter(|u| u.class == "company").ok_or("the source company was not found")?;
        let jid = comp.array("job_offer").get(j.slot).map(|s| s.to_string()).ok_or_else(|| format!("{} has only {} offer slots", company_display(split_company(&j.company).map_or("", |c| c.0)), comp.array("job_offer").len()))?;
        let expires = now + j.hours * 60;
        let job = self.named_mut(&jid)?;
        job.set("target", sii::quote(&j.target));
        job.set("expiration_time", expires);
        job.set("urgency", j.urgency);
        job.set("shortest_distance_km", j.distance);
        job.set("ferry_time", j.ferry_time.max(0));
        job.set("ferry_price", j.ferry_price.max(0));
        job.set("cargo", &j.cargo);
        job.set("company_truck", &j.truck);
        job.set("trailer_variant", &j.variant);
        job.set("trailer_definition", &j.definition);
        job.set("units_count", j.units);
        job.set("fill_ratio", &j.fill);
        self.retime_event(&j.company, j.slot, expires);
        Ok(())
    }

    /// The game expires an offer from an event; keep that event in step and the queue sorted by time.
    fn retime_event(&mut self, company: &str, slot: usize, time: i64) {
        let found = self.0.units.iter().position(|u| u.class == "economy_event" && u.get("unit_link") == Some(company) && u.get_i64("param") == Some(slot as i64));
        let ev_id = match found {
            Some(i) => {
                self.0.units[i].set("time", time);
                self.0.units[i].name.clone()
            }
            None => {
                let id = self.fresh_id();
                self.0.units.push(Unit { class: "economy_event".into(), name: id.clone(), props: vec![("time".into(), time.to_string()), ("unit_link".into(), company.into()), ("param".into(), slot.to_string())] });
                id
            }
        };
        let times: HashMap<String, i64> = self.0.units.iter().filter(|u| u.class == "economy_event").map(|u| (u.name.clone(), u.get_i64("time").unwrap_or(0))).collect();
        if let Some(q) = self.0.units.iter_mut().find(|u| u.class == "economy_event_queue") {
            let mut ids = array_owned(q, "data");
            if !ids.contains(&ev_id) {
                ids.push(ev_id);
            }
            ids.retain(|id| times.contains_key(id)); // drop entries whose event no longer exists
            ids.sort_by_key(|id| times.get(id).copied().unwrap_or(i64::MAX)); // stable
            set_array(q, "data", &ids);
        }
    }

    pub(crate) fn fresh_id(&self) -> String {
        let mut n = 0x1000u32 + self.0.units.len() as u32;
        loop {
            let id = format!("_nameless.2ff.{:x}.{:x}", 0xe000 + (n % 0x1000), n);
            if self.0.unit_by_name(&id).is_none() {
                return id;
            }
            n += 1;
        }
    }
}

fn city_code(id: &str) -> String {
    views::city_code(id)
}

/// Tiny xorshift generator; the game only needs scattered times, not secure randomness.
struct Rng(u64);
impl Rng {
    fn new() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        Rng(t | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = r#"SiiNunit
{
economy : _nameless.eco {
 game_time: 1000
}
company : company.volatile.ns_oil.berlin {
 job_offer: 2
 job_offer[0]: _nameless.j0
 job_offer[1]: _nameless.j1
 cargo_offer_seeds: 2
 cargo_offer_seeds[0]: 1100
 cargo_offer_seeds[1]: 1200
}
company : company.volatile.kaarfor.paris {
 job_offer: 0
 cargo_offer_seeds: 0
}
job_offer_data : _nameless.j0 {
 target: "kaarfor.paris"
 expiration_time: 1500
 urgency: 1
 shortest_distance_km: 1050
 ferry_time: 0
 ferry_price: 0
 cargo: cargo.acid
 company_truck: volvo_fh
 trailer_variant: trailer.scs_tank
 trailer_definition: trailer_def.scs.tank.single_3
 units_count: 2
 fill_ratio: 1
 trailer_place: 0
}
job_offer_data : _nameless.j1 {
 target: ""
 expiration_time: 4294967295
 urgency: 4294967295
 shortest_distance_km: 0
 ferry_time: 0
 ferry_price: 0
 cargo: null
 company_truck: volvo_fh
 trailer_variant: null
 trailer_definition: trailer_def.x
 units_count: 0
 fill_ratio: 1
 trailer_place: 0
}
economy_event : _nameless.e0 {
 time: 1500
 unit_link: company.volatile.ns_oil.berlin
 param: 0
}
economy_event : _nameless.e1 {
 time: 1300
 unit_link: company.volatile.ns_oil.berlin
 param: 1
}
economy_event_queue : _nameless.q {
 data: 2
 data[0]: _nameless.e1
 data[1]: _nameless.e0
}
}
"#;

    fn save() -> Save {
        Save(sii::parse(S).unwrap())
    }

    fn spec(slot: usize) -> JobSpec {
        JobSpec { company: "company.volatile.ns_oil.berlin".into(), slot, target: "kaarfor.paris".into(), cargo: "cargo.acid".into(), urgency: 2, distance: 1050, hours: 72,
            variant: "trailer.scs_tank".into(), definition: "trailer_def.scs.tank.single_3".into(), units: 2, fill: "1".into(), truck: "volvo_fh".into(), ferry_time: 0, ferry_price: 0 }
    }

    #[test]
    fn market_lists_offers_catalog_and_distances() {
        let m = save().market();
        assert_eq!(m.game_time, 1000);
        let c = &m.companies[0];
        assert_eq!((c.slots, c.seeds.clone()), (2, vec![1100, 1200]));
        assert!(!c.offers[0].empty && c.offers[1].empty);
        assert_eq!((c.offers[0].minutes_left, c.offers[0].urgency, c.offers[0].cargo.as_str()), (500, 1, "Acid"));
        assert_eq!(m.cargos.len(), 1);
        assert_eq!(m.cargos[0].options[0].definition, "trailer_def.scs.tank.single_3");
        assert_eq!((m.distances[0].from_city.as_str(), m.distances[0].to.as_str(), m.distances[0].km), ("berlin", "kaarfor.paris", 1050));
    }

    #[test]
    fn seeds_reset_and_randomize() {
        let mut s = save();
        s.set_cargo_seeds(&["company.volatile.ns_oil.berlin".into()], "reset").unwrap();
        assert_eq!(s.0.unit_by_name("company.volatile.ns_oil.berlin").unwrap().get("cargo_offer_seeds"), Some("0"));
        s.set_cargo_seeds(&["company.volatile.ns_oil.berlin".into()], "random").unwrap();
        let seeds = s.market().companies[0].seeds.clone();
        assert_eq!(seeds.len(), 10);
        assert!(seeds.iter().all(|t| (1180..1180 + 1620).contains(t)));
        assert!(s.set_cargo_seeds(&["company.volatile.ns_oil.berlin".into()], "x").is_err());
        assert!(s.set_cargo_seeds(&["_nameless.j0".into()], "reset").is_err());
    }

    #[test]
    fn set_job_writes_slot_and_retimes_the_event() {
        let mut s = save();
        s.set_job(&spec(1)).unwrap();
        let j = s.0.unit_by_name("_nameless.j1").unwrap();
        assert_eq!(j.get("target"), Some("\"kaarfor.paris\""));
        assert_eq!(j.get("cargo"), Some("cargo.acid"));
        assert_eq!(j.get_i64("expiration_time"), Some(1000 + 72 * 60));
        assert_eq!(j.get_i64("urgency"), Some(2));
        // event for slot 1 moved from 1300 to the new expiry, and the queue is sorted again
        assert_eq!(s.0.unit_by_name("_nameless.e1").unwrap().get_i64("time"), Some(5320));
        assert_eq!(s.0.unit("economy_event_queue").unwrap().array("data"), vec!["_nameless.e0", "_nameless.e1"]);
        let o = &s.market().companies[0].offers[1];
        assert!(!o.empty && o.minutes_left == 4320);
        // survives a text round trip
        assert_eq!(sii::parse(&s.0.to_text()).unwrap(), s.0);
    }

    #[test]
    fn set_job_creates_a_missing_event_and_rejects_bad_input() {
        let mut s = save();
        s.0.units.retain(|u| u.name != "_nameless.e1");
        s.set_job(&spec(1)).unwrap();
        assert_eq!(s.0.units.iter().filter(|u| u.class == "economy_event").count(), 2);
        assert_eq!(s.0.unit("economy_event_queue").unwrap().array("data").len(), 2);

        let mut bad = spec(1);
        bad.slot = 5;
        assert!(s.set_job(&bad).unwrap_err().contains("offer slots"));
        bad = spec(0);
        bad.target = "nobody.nowhere".into();
        assert!(s.set_job(&bad).is_err());
        bad = spec(0);
        bad.urgency = 7;
        assert!(s.set_job(&bad).is_err());
        bad = spec(0);
        bad.cargo = "acid".into();
        assert!(s.set_job(&bad).is_err());
    }
}
