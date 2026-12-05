//! The coach career (Coaches DLC): experience, coach skills, the log of services driven and the
//! bus stops on the map. The game keeps no service totals; it adds up the log, and so do we.

use crate::{parse_f32, set_array, Result, Save};
use serde::{Deserialize, Serialize};
use sii::Unit;
use std::collections::HashMap;

/// The six coach skills as the save names them; each goes from 0 to 3.
pub const COACH_SKILLS: [&str; 6] = ["long_duty", "tight_schedule", "satisfaction_decrease", "low_acceleration", "satisfaction_increase", "ecodriving"];
const MAX_LEVEL: i64 = 3;
/// A coach job has at most this many stops, the start included: the game never makes a longer one,
/// and longer ones are reported to crash it.
pub const MAX_COACH_STOPS: usize = 10;
const STOP_PREFIX: &str = "bus_stop.city.";
/// `total_distances_by_mode[]` lists the truck first and the coach second.
const COACH_DISTANCE: &str = "total_distances_by_mode[1]";

#[derive(Debug, Serialize, Clone)]
pub struct CoachService {
    pub from_city: String,
    pub to_city: String,
    pub passengers: i64,
    /// 0 to 1
    pub satisfaction: f32,
    pub km: i64,
    pub reward: i64,
    pub xp: i64,
}

/// A bus stop a job can start from, with how many offers it holds.
#[derive(Debug, Serialize, Clone)]
pub struct CoachStop {
    pub city: String,
    pub offers: usize,
}

/// One leg of a coach job: the way to `city` from the stop before it.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct CoachLeg {
    pub city: String,
    pub km: i64,
    /// game minutes: planned in all, spent on a ferry, and driving without breaks
    pub minutes: i64,
    pub ferry: i64,
    pub base: i64,
    /// worked out from the map because the save has no such leg
    #[serde(default)]
    pub estimated: bool,
}

/// A job to write into one of the offers of the start stop.
#[derive(Debug, Deserialize, Clone)]
pub struct CoachJob {
    pub start: String,
    pub slot: usize,
    pub tourist: bool,
    /// minutes after midnight
    pub departure: i64,
    /// how long the offer stays
    pub hours: i64,
    pub legs: Vec<CoachLeg>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Coach {
    pub experience: i64,
    pub skills: Vec<(String, i64)>,
    /// newest first
    pub services: Vec<CoachService>,
    pub distance_km: i64,
    pub stops_found: usize,
    pub stops_total: usize,
}

impl Save {
    /// The ids of the services in the coach log.
    fn coach_log(&self) -> Vec<String> {
        let log = self.economy().ok().and_then(|e| e.get("bus_job_log")).and_then(|id| self.0.unit_by_name(id));
        log.map(|l| l.array("entries").into_iter().filter(|i| *i != "null").map(String::from).collect()).unwrap_or_default()
    }

    /// `None` for a save from before coaches.
    pub fn coach(&self) -> Option<Coach> {
        let eco = self.economy().ok()?;
        let experience = eco.get_i64("bus_experience_points")?;
        let city = |u: &Unit, key: &str| sii::unquote(u.get(key).unwrap_or("")).trim_start_matches("city.").to_string();
        let mut services: Vec<CoachService> = self
            .coach_log()
            .iter()
            .filter_map(|id| self.0.unit_by_name(id))
            .map(|u| CoachService {
                from_city: city(u, "source_bus_stop_name"),
                to_city: city(u, "target_bus_stop_name"),
                passengers: u.get_i64("total_passengers").unwrap_or(0),
                satisfaction: u.get("satisfaction").map(parse_f32).unwrap_or(0.0).clamp(0.0, 1.0),
                km: u.get("travelled_distance").map(parse_f32).unwrap_or(0.0).round() as i64,
                reward: u.get_i64("reward").unwrap_or(0),
                xp: u.get_i64("exp_delta").unwrap_or(0),
            })
            .collect();
        services.reverse();
        let stops: Vec<&Unit> = self.0.units.iter().filter(|u| u.class == "bus_stop").collect();
        Some(Coach {
            experience,
            skills: COACH_SKILLS.iter().map(|k| (k.to_string(), eco.get_i64(k).unwrap_or(0))).collect(),
            services,
            distance_km: eco.get_i64(COACH_DISTANCE).unwrap_or(0),
            stops_found: stops.iter().filter(|s| s.get("discovered") == Some("true")).count(),
            stops_total: stops.len(),
        })
    }

    /// Every city bus stop, with the number of job offers it holds.
    pub fn coach_stops(&self) -> Vec<CoachStop> {
        let mut out: Vec<CoachStop> = self
            .0
            .units
            .iter()
            .filter(|u| u.class == "bus_stop")
            .filter_map(|u| Some(CoachStop { city: u.name.strip_prefix(STOP_PREFIX)?.to_string(), offers: u.array("lines_offer").len() }))
            .collect();
        out.sort_by(|a, b| a.city.cmp(&b.city));
        out
    }

    /// Every leg the save's offers already contain: (from city, to city) -> leg.
    fn known_coach_legs(&self) -> HashMap<(String, String), CoachLeg> {
        let mut out = HashMap::new();
        for o in self.0.units.iter().filter(|u| u.class == "line_offer_data") {
            let Some(mut from) = o.get("source").and_then(|s| s.strip_prefix(STOP_PREFIX)).map(String::from) else { continue };
            let numbers = |key: &str| o.array(key).iter().map(|v| v.parse::<i64>().unwrap_or(0)).collect::<Vec<_>>();
            let (km, minutes, ferry, base) = (numbers("targets_distances"), numbers("targets_times"), numbers("targets_ferry_times"), numbers("targets_base_times"));
            for (i, target) in o.array("saved_targets").into_iter().enumerate() {
                // a viewpoint stop breaks the chain of cities
                let Some(city) = sii::unquote(target).strip_prefix("city.").map(String::from) else { break };
                if let (Some(&km), Some(&minutes), Some(&ferry), Some(&base)) = (km.get(i), minutes.get(i), ferry.get(i), base.get(i)) {
                    if km > 0 {
                        out.entry((from.clone(), city.clone())).or_insert(CoachLeg { city: city.clone(), km, minutes, ferry, base, estimated: false });
                    }
                }
                from = city;
            }
        }
        out
    }

    /// The legs of a route through `stops` (cities, the start first). A leg the save knows, in either
    /// direction, uses its figures; others are estimated from the city positions on the map.
    pub fn coach_route(&self, stops: &[String], centres: &HashMap<String, (f32, f32)>) -> Result<Vec<CoachLeg>> {
        check_route(stops.iter().map(String::as_str))?;
        let known = self.known_coach_legs();
        let line = |a: &str, b: &str| Some(f64::from({
            let (p, q) = (centres.get(a)?, centres.get(b)?);
            (p.0 - q.0).hypot(p.1 - q.1)
        }));
        // road km for each map unit of a straight line, from the legs the save does know
        let mut ratios: Vec<f64> = known.iter().filter_map(|((a, b), leg)| line(a, b).filter(|l| *l > 3000.0).map(|l| leg.km as f64 / l)).collect();
        ratios.sort_by(f64::total_cmp);
        let per_unit = ratios.get(ratios.len() / 2).copied();
        stops
            .windows(2)
            .map(|pair| {
                let (a, b) = (pair[0].as_str(), pair[1].as_str());
                if let Some(leg) = known.get(&(a.to_string(), b.to_string())) {
                    return Ok(leg.clone());
                }
                if let Some(back) = known.get(&(b.to_string(), a.to_string())) {
                    return Ok(CoachLeg { city: b.to_string(), ..back.clone() });
                }
                let km = line(a, b).zip(per_unit).map(|(l, f)| ((l * f).round() as i64).max(1)).ok_or_else(|| format!("the distance from {a} to {b} is not known"))?;
                let base = (km as f64 * 0.83).round() as i64;
                Ok(CoachLeg { city: b.to_string(), km, minutes: base + 37, ferry: 0, base, estimated: true })
            })
            .collect()
    }

    /// Replace one offer at the start stop with this job.
    pub fn set_coach_job(&mut self, job: &CoachJob) -> Result<()> {
        check_route(std::iter::once(job.start.as_str()).chain(job.legs.iter().map(|l| l.city.as_str())))?;
        if !(0..1440).contains(&job.departure) || !(1..=720).contains(&job.hours) {
            return Err("departure time or expiry is out of range".into());
        }
        if job.legs.iter().any(|l| !(1..=20_000).contains(&l.km) || l.base < 1 || l.minutes < 1 || l.ferry < 0) {
            return Err("a leg has an impossible distance or time".into());
        }
        for city in job.legs.iter().map(|l| &l.city) {
            if self.0.unit_by_name(&format!("{STOP_PREFIX}{city}")).is_none() {
                return Err(format!("{city} has no bus stop"));
            }
        }
        let expires = self.economy()?.get_i64("game_time").unwrap_or(0) + job.hours * 60;
        let stop = self.0.unit_by_name(&format!("{STOP_PREFIX}{}", job.start)).ok_or("the start has no bus stop")?;
        let offer = stop
            .array("lines_offer")
            .get(job.slot)
            .map(|s| s.to_string())
            .ok_or("this bus stop has no free offer: open coach jobs there in the game first")?;
        let u = self.named_mut(&offer)?;
        if u.class != "line_offer_data" {
            return Err("that is not a coach job offer".into());
        }
        let list = |f: fn(&CoachLeg) -> i64| job.legs.iter().map(|l| f(l).to_string()).collect::<Vec<_>>();
        set_array(u, "saved_targets", &job.legs.iter().map(|l| format!("\"city.{}\"", l.city)).collect::<Vec<_>>());
        set_array(u, "targets_distances", &list(|l| l.km));
        set_array(u, "targets_times", &list(|l| l.minutes));
        set_array(u, "targets_ferry_times", &list(|l| l.ferry));
        set_array(u, "targets_base_times", &list(|l| l.base));
        u.set("type", if job.tourist { "tourist" } else { "regular" });
        u.set("departure_time_of_day", job.departure);
        u.set("expiration_time", expires);
        // no coach skill is needed to take it
        for key in ["tight_schedule_rank", "satisfaction_decrease_rank", "low_acceleration_rank"] {
            u.set(key, 0);
        }
        Ok(())
    }

    /// The economy block, only when this save has a coach career.
    fn coach_economy(&mut self) -> Result<&mut Unit> {
        let eco = self.economy_mut()?;
        if eco.get("bus_experience_points").is_none() {
            return Err("this save has no coach career".into());
        }
        Ok(eco)
    }

    pub fn set_coach_xp(&mut self, v: i64) -> Result<()> {
        self.coach_economy()?.set("bus_experience_points", v.clamp(0, 100_000_000));
        Ok(())
    }

    pub fn set_coach_skill(&mut self, key: &str, v: i64) -> Result<()> {
        if !COACH_SKILLS.contains(&key) {
            return Err(format!("unknown coach skill {key}"));
        }
        self.coach_economy()?.set(key, v.clamp(0, MAX_LEVEL));
        Ok(())
    }

    pub fn set_coach_distance(&mut self, km: i64) -> Result<()> {
        let eco = self.coach_economy()?;
        if eco.get(COACH_DISTANCE).is_none() {
            return Err("this save keeps no coach distance".into());
        }
        eco.set(COACH_DISTANCE, km.clamp(0, 100_000_000));
        Ok(())
    }

    /// Share `total` passengers evenly over the logged services.
    pub fn set_coach_passengers(&mut self, total: i64) -> Result<()> {
        let log = self.coach_log();
        if log.is_empty() {
            return Err("there are no coach services to carry the passengers".into());
        }
        let (total, n) = (total.clamp(0, 10_000_000), log.len() as i64);
        for (i, id) in log.iter().enumerate() {
            self.named_mut(id)?.set("total_passengers", total / n + i64::from((i as i64) < total % n));
        }
        Ok(())
    }

    /// Every logged service ends with happy passengers.
    pub fn perfect_coach_satisfaction(&mut self) -> Result<()> {
        for id in self.coach_log() {
            self.named_mut(&id)?.set("satisfaction", "1");
        }
        Ok(())
    }

    pub fn discover_bus_stops(&mut self) {
        for u in self.0.units.iter_mut().filter(|u| u.class == "bus_stop") {
            u.set("discovered", "true");
        }
    }
}

/// 2 to 10 stops, each a plain city name and none twice.
fn check_route<'a>(stops: impl Iterator<Item = &'a str>) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for city in stops {
        if city.is_empty() || !city.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            return Err("that is not a city".into());
        }
        if !seen.insert(city) {
            return Err(format!("{city} is in the route twice"));
        }
    }
    match seen.len() {
        0 | 1 => Err("a job needs a start and at least one more stop".into()),
        n if n > MAX_COACH_STOPS => Err(format!("a job can have at most {MAX_COACH_STOPS} stops: longer ones can crash the game")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coach_jobs_follow_known_legs_and_stop_at_ten() {
        let text = r#"SiiNunit
{
economy : _nameless.eco {
 game_time: 1000
}
bus_stop : bus_stop.city.berlin {
 lines_offer: 1
 lines_offer[0]: _nameless.o
}
bus_stop : bus_stop.city.paris {
 lines_offer: 0
}
bus_stop : bus_stop.city.lyon {
 lines_offer: 0
}
line_offer_data : _nameless.o {
 type: regular
 source: bus_stop.city.berlin
 saved_targets: 1
 saved_targets[0]: "city.paris"
 targets_distances: 1
 targets_distances[0]: 1000
 targets_times: 1
 targets_times[0]: 900
 targets_ferry_times: 1
 targets_ferry_times[0]: 0
 targets_base_times: 1
 targets_base_times[0]: 830
 departure_time_of_day: 1
 expiration_time: 5
 tight_schedule_rank: 2
}
}
"#;
        let mut s = Save(sii::parse(text).unwrap());
        let centres: HashMap<String, (f32, f32)> = [("berlin", (0.0, 0.0)), ("paris", (10_000.0, 0.0)), ("lyon", (10_000.0, 5_000.0))].map(|(c, p)| (c.to_string(), p)).into();
        let route: Vec<String> = ["berlin", "paris", "lyon"].map(String::from).into();
        let legs = s.coach_route(&route, &centres).unwrap();
        assert_eq!((legs[0].km, legs[0].estimated, legs[1].km, legs[1].estimated), (1000, false, 500, true));
        let job = CoachJob { start: "berlin".into(), slot: 0, tourist: true, departure: 480, hours: 24, legs };
        s.set_coach_job(&job).unwrap();
        let o = s.0.unit_by_name("_nameless.o").unwrap();
        assert_eq!(o.array("saved_targets"), vec!["\"city.paris\"", "\"city.lyon\""]);
        assert_eq!((o.get("type"), o.get("expiration_time"), o.get("tight_schedule_rank"), o.get("targets_distances")), (Some("tourist"), Some("2440"), Some("0"), Some("2")));
        assert!(s.set_coach_job(&CoachJob { slot: 1, ..job.clone() }).is_err(), "only existing offers");
        let eleven: Vec<String> = (0..11).map(|i| format!("c{i}")).collect();
        assert!(s.coach_route(&eleven, &centres).unwrap_err().contains("at most 10"));
        assert!(s.coach_route(&route[..1], &centres).is_err());
    }

    #[test]
    fn coach_career_reads_and_edits() {
        let text = r#"SiiNunit
{
economy : _nameless.eco {
 bus_experience_points: 5
 long_duty: 0
 total_distances_by_mode: 3
 total_distances_by_mode[0]: 6
 total_distances_by_mode[1]: 0
 total_distances_by_mode[2]: 0
 bus_job_log: _nameless.log
}
bus_job_log : _nameless.log {
 entries: 2
 entries[0]: _nameless.a
 entries[1]: _nameless.b
}
bus_job_log_entry : _nameless.a {
 source_bus_stop_name: "city.berlin"
 target_bus_stop_name: "city.paris"
 total_passengers: 10
 satisfaction: &3f000000
}
bus_job_log_entry : _nameless.b {
 total_passengers: 4
 satisfaction: 0.25
}
bus_stop : bus_stop.city.berlin {
 discovered: false
}
}
"#;
        let mut s = Save(sii::parse(text).unwrap());
        let c = s.coach().unwrap();
        assert_eq!((c.experience, c.services.len(), c.stops_found, c.stops_total), (5, 2, 0, 1));
        assert_eq!((c.services[1].from_city.as_str(), c.services[1].satisfaction), ("berlin", 0.5));
        s.set_coach_xp(900).unwrap();
        s.set_coach_skill("long_duty", 9).unwrap();
        s.set_coach_distance(1234).unwrap();
        s.set_coach_passengers(7).unwrap();
        s.perfect_coach_satisfaction().unwrap();
        s.discover_bus_stops();
        let c = s.coach().unwrap();
        assert_eq!((c.experience, c.skills[0].1, c.distance_km, c.stops_found), (900, 3, 1234, 1));
        assert_eq!(c.services.iter().map(|v| v.passengers).collect::<Vec<_>>(), vec![3, 4]);
        assert!(c.services.iter().all(|v| v.satisfaction == 1.0));
        assert!(s.set_coach_skill("adr", 1).is_err());
    }
}
