//! Moving the player: asking the game for its free quick travel, or putting the truck where it
//! stands in another save.

use crate::{Result, Save};
use serde::Serialize;
use sii::Unit;

/// What can be done with the truck in a loaded save.
#[derive(Debug, Serialize, Clone, Default)]
pub struct Teleport {
    /// "" when teleporting is possible, otherwise why it is not
    pub blocked: String,
    /// the save has the game's quick travel switch
    pub can_quick_travel: bool,
    /// quick travel is already asked for in this save
    pub quick_travel_asked: bool,
    /// where the truck in use stands, as the game writes it
    pub placement: Option<String>,
    pub trailer_attached: bool,
}

/// "(x, y, z) (w; x, y, z)" with the game's number forms only
fn is_placement(text: &str) -> bool {
    text.starts_with('(')
        && text.ends_with(')')
        && text.len() < 200
        && text.matches('(').count() == 2
        && text.chars().all(|c| c.is_ascii_hexdigit() || "()&,;.- ".contains(c))
}

fn nowhere(placement: &str) -> bool {
    placement.starts_with("(0, 0, 0)")
}

impl Save {
    fn player_unit(&self) -> Option<&Unit> {
        let name = self.0.unit("economy")?.get("player")?;
        self.0.unit_by_name(name)
    }

    /// The `player_vehicles` block of the truck the player is using.
    fn current_vehicle_block(&self) -> Option<String> {
        let player = self.player_unit()?;
        let mut candidates: Vec<&str> = player.get("assigned_vehicles").into_iter().collect();
        candidates.extend(player.array("my_vehicles"));
        candidates
            .into_iter()
            .filter(|n| *n != "null")
            .find(|n| self.0.unit_by_name(n).is_some_and(|u| u.get("vehicle").is_some_and(|v| v != "null")))
            .map(String::from)
    }

    pub fn teleport_state(&self) -> Teleport {
        let mut t = Teleport::default();
        let Some(player) = self.player_unit() else {
            t.blocked = "This save has no player block.".into();
            return t;
        };
        t.can_quick_travel = player.get("schedule_quick_travel").is_some();
        t.quick_travel_asked = player.get("schedule_quick_travel") == Some("true");
        let on_job = player.get("current_job").is_some_and(|j| j != "null");
        let block = self.current_vehicle_block().and_then(|n| self.0.unit_by_name(&n));
        t.placement = block.and_then(|u| u.get("stored_vehicle_placement")).filter(|p| !nowhere(p)).map(String::from);
        t.trailer_attached = block.is_some_and(|u| u.get("stored_trailer_attached") == Some("true"));
        if on_job {
            t.blocked = "You are on a job. Finish or cancel it in the game first.".into();
        } else if block.is_none() {
            t.blocked = "You have no truck of your own yet.".into();
        }
        t
    }

    /// The companies of this save as (city, company), from its `company.volatile.<company>.<city>` blocks.
    pub fn company_list(&self) -> Vec<(String, String)> {
        self.0
            .units
            .iter()
            .filter(|u| u.class == "company")
            .filter_map(|u| u.name.strip_prefix("company.volatile.")?.split_once('.'))
            .map(|(company, city)| (city.to_string(), company.to_string()))
            .collect()
    }

    /// Cities that have a garage block in this save.
    pub fn garage_list(&self) -> Vec<String> {
        self.0.units.iter().filter(|u| u.class == "garage").filter_map(|u| u.name.strip_prefix("garage.").map(String::from)).collect()
    }

    /// Ask the game to show its free quick travel map when this save loads.
    pub fn quick_travel(&mut self) -> Result<()> {
        let state = self.teleport_state();
        if !state.blocked.is_empty() {
            return Err(state.blocked);
        }
        if !state.can_quick_travel {
            return Err("this save version has no quick travel switch".into());
        }
        let name = self.0.unit("economy").and_then(|e| e.get("player")).ok_or("save has no player")?.to_string();
        let player = self.0.units.iter_mut().find(|u| u.name == name).ok_or("save has no player")?;
        player.set("schedule_quick_travel", "true");
        if player.get("schedule_transfer_to_hq").is_some() {
            player.set("schedule_transfer_to_hq", "false");
        }
        Ok(())
    }

    /// Put the truck in use at `placement` (taken from another save).
    pub fn move_truck(&mut self, placement: &str) -> Result<()> {
        if !is_placement(placement) || nowhere(placement) {
            return Err("that is not a valid position".into());
        }
        let state = self.teleport_state();
        if !state.blocked.is_empty() {
            return Err(state.blocked);
        }
        if state.trailer_attached {
            return Err("a trailer is attached. Drop it in the game and save first.".into());
        }
        let name = self.current_vehicle_block().ok_or("you have no truck of your own yet")?;
        let block = self.0.units.iter_mut().find(|u| u.name == name).ok_or("the truck block is missing")?;
        if block.get("stored_vehicle_placement").is_none() {
            return Err("this save version does not store the truck position here".into());
        }
        block.set("stored_vehicle_placement", placement);
        if block.get("stored_vehicle_city").is_some() {
            block.set("stored_vehicle_city", "null");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str = r#"SiiNunit
{
economy : e {
 player: p
}
player : p {
 my_vehicles: 1
 my_vehicles[0]: pv
 assigned_vehicles: pv
 schedule_transfer_to_hq: false
 schedule_quick_travel: false
 current_job: null
}
player_vehicles : pv {
 vehicle: truck.me
 stored_vehicle_placement: (1, 2, 3) (1; 0, 0, 0)
 stored_vehicle_city: city.lyon
 stored_trailer_attached: false
}
}
"#;

    fn save(text: &str) -> Save {
        Save(sii::parse(text).unwrap())
    }

    #[test]
    fn lists_companies_and_garages() {
        let s = save(&S.replace("player_vehicles : pv {", "company : company.volatile.bcp.berlin {\n}\ngarage : garage.berlin {\n}\nplayer_vehicles : pv {"));
        assert_eq!(s.company_list(), vec![("berlin".to_string(), "bcp".to_string())]);
        assert_eq!(s.garage_list(), vec!["berlin".to_string()]);
    }

    #[test]
    fn asks_for_quick_travel() {
        let mut s = save(S);
        assert!(s.teleport_state().can_quick_travel && !s.teleport_state().quick_travel_asked);
        s.quick_travel().unwrap();
        assert!(s.teleport_state().quick_travel_asked);
    }

    #[test]
    fn moves_the_truck() {
        let mut s = save(S);
        assert_eq!(s.teleport_state().placement.as_deref(), Some("(1, 2, 3) (1; 0, 0, 0)"));
        s.move_truck("(&c6019a0f, &4045a9a7, 5) (1; 0, 0, 0)").unwrap();
        let u = s.0.unit_by_name("pv").unwrap();
        assert_eq!(u.get("stored_vehicle_placement"), Some("(&c6019a0f, &4045a9a7, 5) (1; 0, 0, 0)"));
        assert_eq!(u.get("stored_vehicle_city"), Some("null"));
        assert!(s.move_truck("(0, 0, 0) (1; 0, 0, 0)").is_err());
        assert!(s.move_truck("(1, 2, 3)\n evil: 1 (1; 0, 0, 0)").is_err());
    }

    #[test]
    fn refuses_on_a_job_or_with_a_trailer() {
        let mut s = save(&S.replace("current_job: null", "current_job: _nameless.job"));
        assert!(s.quick_travel().is_err());
        assert!(s.move_truck("(4, 5, 6) (1; 0, 0, 0)").is_err());
        let mut s = save(&S.replace("stored_trailer_attached: false", "stored_trailer_attached: true"));
        assert!(s.move_truck("(4, 5, 6) (1; 0, 0, 0)").is_err());
        assert!(s.quick_travel().is_ok());
    }
}
