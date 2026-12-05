//! The coach career (Coaches DLC): experience, coach skills, the log of services driven and the
//! bus stops on the map. The game keeps no service totals; it adds up the log, and so do we.

use crate::{parse_f32, Result, Save};
use serde::Serialize;
use sii::Unit;

/// The six coach skills as the save names them; each goes from 0 to 3.
pub const COACH_SKILLS: [&str; 6] = ["long_duty", "tight_schedule", "satisfaction_decrease", "low_acceleration", "satisfaction_increase", "ecodriving"];
const MAX_LEVEL: i64 = 3;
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

#[cfg(test)]
mod tests {
    use super::*;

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
