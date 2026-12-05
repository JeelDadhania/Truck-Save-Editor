//! Truck parts: list them, remove or swap tuning parts, copy a setup to another truck of the same model.

use super::*;
use std::collections::BTreeMap;

const MODEL_PREFIXES: [&str; 2] = ["/def/vehicle/truck/", "/def/vehicle/bus/"];
const COPY_TAG: &str = "TSE-TRUCK1:";
const CLASS_ADDON: &str = "vehicle_addon_accessory";
const CLASS_CORE: &str = "vehicle_accessory";
const CLASS_WHEEL: &str = "vehicle_wheel_accessory";
const CLASS_PAINT: &str = "vehicle_paint_job_accessory";

/// Slots whose part may be swapped to another that fits the same truck model.
const SWAPPABLE_CORE: [&str; 3] = ["engine", "transmission", "head_light"];

#[derive(Debug, Serialize, Clone)]
pub struct PartInfo {
    pub id: String,
    pub class: String,
    /// "model", "core", "tuning", "wheels", "paint" or "other"
    pub group: &'static str,
    pub slot: String,
    pub slot_name: String,
    pub name: String,
    pub path: String,
    pub value: i64,
    pub removable: bool,
    pub swappable: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct PartOption {
    pub path: String,
    pub name: String,
    pub value: i64,
    pub seen: usize,
}

#[derive(Debug, Serialize, Clone)]
pub struct PartsView {
    pub model: String,
    pub model_name: String,
    pub parts: Vec<PartInfo>,
    /// Parts seen on trucks of this model in the save, by slot: used to swap a part or fill an empty slot.
    pub options: BTreeMap<String, Vec<PartOption>>,
}

#[derive(Serialize, Deserialize)]
struct SavedPart {
    class: String,
    props: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct SavedSetup {
    model: String,
    parts: Vec<SavedPart>,
}

/// Slot key from a part path: "engine", "chassis", "accessory/f_bumper", "wheel/r_hub", "model"...
fn slot_of(path: &str) -> (String, bool) {
    if let Some(rest) = MODEL_PREFIXES.iter().find_map(|p| path.strip_prefix(p)) {
        let mut seg = rest.split('/').skip(1); // skip the model folder
        let first = seg.next().unwrap_or("");
        if first == "data.sii" {
            return ("model".into(), true);
        }
        if first == "accessory" {
            return (format!("accessory/{}", seg.next().unwrap_or("")), true);
        }
        return (first.to_string(), true);
    }
    // wheels and tyres are shared between models: /def/vehicle/r_hub/...
    let seg: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    (format!("wheel/{}", seg.get(2).copied().unwrap_or("")), false)
}

fn part_file(path: &str) -> String {
    let f = path.rsplit('/').next().unwrap_or("").trim_end_matches(".sii");
    title_words(f)
}

fn title_words(s: &str) -> String {
    s.split(['_', '.']).filter(|w| !w.is_empty()).map(|w| {
        let mut c = w.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    }).collect::<Vec<_>>().join(" ")
}

fn slot_title(slot: &str) -> String {
    let name = slot.rsplit('/').next().unwrap_or(slot);
    let words: Vec<String> = name
        .split('_')
        .map(|t| {
            match t {
                "f" => "Front", "r" => "Rear", "s" => "Side", "l" => "Left", "chs" => "chassis", "cab" => "cab", "wnd" => "window", "trlr" => "trailer",
                "bck" => "back", "bgr" => "background", "glss" => "glass", "frntglss" => "front glass", "intlight" => "interior light", "codrv" => "Co-driver",
                "drv" => "Driver", "hndl" => "handle", "w" => "wheel", "mid" => "middle", "chs_cover" => "chassis cover", "head" => "Head",
                other => return other.to_string(),
            }.to_string()
        })
        .collect();
    let joined = words.join(" ");
    let mut c = joined.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

impl Save {
    fn parts_of(&self, id: &str) -> Result<Vec<String>> {
        let u = self.0.unit_by_name(id).filter(|u| u.class == "vehicle").ok_or("parts can only be edited on trucks")?;
        Ok(array_owned(u, "accessories"))
    }

    fn part_info(&self, pid: &str) -> Option<PartInfo> {
        let u = self.0.unit_by_name(pid)?;
        let path = sii::unquote(u.get("data_path")?);
        let (slot, model_specific) = slot_of(&path);
        let group = match (u.class.as_str(), slot.as_str()) {
            (CLASS_CORE, "model") => "model",
            (CLASS_CORE, _) => "core",
            (CLASS_ADDON, _) => "tuning",
            (CLASS_WHEEL, _) => "wheels",
            (CLASS_PAINT, _) => "paint",
            _ => "other",
        };
        let _ = model_specific;
        Some(PartInfo {
            id: pid.to_string(),
            class: u.class.clone(),
            group,
            slot_name: if group == "wheels" { format!("Wheels: {}", slot_title(slot.trim_start_matches("wheel/"))) } else { slot_title(&slot) },
            name: part_file(&path),
            slot: slot.clone(),
            path,
            value: u.get_i64("refund").unwrap_or(0),
            removable: group == "tuning",
            swappable: group == "tuning" || (group == "core" && SWAPPABLE_CORE.contains(&slot.as_str())),
        })
    }

    /// Everything about a truck's parts, plus what else fits this model (learned from the save).
    pub fn parts_view(&self, id: &str) -> Result<PartsView> {
        let ids = self.parts_of(id)?;
        let model = self.vehicle_key(id).unwrap_or_default();
        let parts: Vec<PartInfo> = ids.iter().filter_map(|p| self.part_info(p)).collect();
        let mut options: BTreeMap<String, BTreeMap<String, (String, i64, usize)>> = BTreeMap::new();
        for v in self.0.units.iter().filter(|u| u.class == "vehicle") {
            if self.vehicle_key(&v.name).as_deref() != Some(model.as_str()) {
                continue;
            }
            for pid in v.array("accessories") {
                let Some(pi) = self.part_info(pid) else { continue };
                if !pi.swappable {
                    continue;
                }
                let e = options.entry(pi.slot.clone()).or_default().entry(pi.path.clone()).or_insert((pi.name.clone(), pi.value, 0));
                e.2 += 1;
            }
        }
        Ok(PartsView {
            model_name: vehicle_name(&model),
            model,
            parts,
            options: options
                .into_iter()
                .map(|(slot, o)| (slot, o.into_iter().map(|(path, (name, value, seen))| PartOption { path, name, value, seen }).collect()))
                .collect(),
        })
    }

    /// Remove one tuning part (cosmetic add-ons only).
    pub fn remove_part(&mut self, id: &str, part: &str) -> Result<()> {
        let ids = self.parts_of(id)?;
        if !ids.iter().any(|p| p == part) {
            return Err("that part is not on this truck".into());
        }
        if !self.part_info(part).is_some_and(|p| p.removable) {
            return Err("only tuning add-ons can be removed; engine, chassis, cabin and wheels are essential".into());
        }
        let v = self.named_mut(id)?;
        let kept: Vec<String> = ids.into_iter().filter(|p| p != part).collect();
        set_array(v, "accessories", &kept);
        self.0.units.retain(|u| u.name != part);
        Ok(())
    }

    /// Put a part into a slot: replaces what is there, or fills an empty slot. The part must already exist
    /// on a truck of the same model in this save, so it is known to fit.
    pub fn set_part(&mut self, id: &str, slot: &str, path: &str) -> Result<()> {
        let ids = self.parts_of(id)?;
        let model = self.vehicle_key(id).unwrap_or_default();
        let template = self
            .0
            .units
            .iter()
            .filter(|u| u.class == "vehicle" && self.vehicle_key(&u.name).as_deref() == Some(model.as_str()))
            .flat_map(|v| array_owned(v, "accessories"))
            .filter_map(|p| self.part_info(&p).map(|i| (p, i)))
            .find(|(_, i)| i.swappable && i.slot == slot && i.path == path)
            .ok_or("that part was not found on any truck of this model")?;
        let tpl = self.0.unit_by_name(&template.0).unwrap().clone();
        let existing = ids.iter().position(|p| self.part_info(p).is_some_and(|i| i.slot == slot));
        let new_id = self.fresh_id();
        self.0.units.push(Unit { class: tpl.class.clone(), name: new_id.clone(), props: tpl.props.clone() });
        let mut list = ids.clone();
        match existing {
            Some(i) => {
                let old = std::mem::replace(&mut list[i], new_id);
                self.0.units.retain(|u| u.name != old);
            }
            None => list.push(new_id),
        }
        set_array(self.named_mut(id)?, "accessories", &list);
        Ok(())
    }

    /// The truck's setup as text, to paste onto another truck of the same model (even in another save).
    pub fn copy_parts(&self, id: &str) -> Result<String> {
        let ids = self.parts_of(id)?;
        let model = self.vehicle_key(id).ok_or("could not tell the truck model")?;
        let parts = ids
            .iter()
            .filter_map(|p| self.0.unit_by_name(p))
            .map(|u| SavedPart { class: u.class.clone(), props: u.props.clone() })
            .collect();
        Ok(format!("{COPY_TAG}{}", serde_json::to_string(&SavedSetup { model, parts }).map_err(|e| e.to_string())?))
    }

    /// `scope` "whole" replaces every part except the model itself; "tuning" replaces only the add-ons and
    /// needs the same chassis and cabin.
    pub fn paste_parts(&mut self, id: &str, data: &str, scope: &str) -> Result<()> {
        if scope != "whole" && scope != "tuning" {
            return Err(format!("unknown scope {scope}"));
        }
        let json = data.trim().strip_prefix(COPY_TAG).ok_or("that is not a copied truck setup")?;
        let setup: SavedSetup = serde_json::from_str(json).map_err(|_| "the copied setup is damaged".to_string())?;
        let ids = self.parts_of(id)?;
        let model = self.vehicle_key(id).unwrap_or_default();
        if setup.model != model {
            return Err(format!("that setup is for a {}, this truck is a {}", vehicle_name(&setup.model), vehicle_name(&model)));
        }
        let slot_path = |class: &str, props: &[(String, String)]| -> (String, String) {
            let path = props.iter().find(|(k, _)| k == "data_path").map(|(_, v)| sii::unquote(v)).unwrap_or_default();
            let _ = class;
            (slot_of(&path).0, path)
        };
        if scope == "tuning" {
            for want in ["chassis", "cabin"] {
                let mine = ids.iter().filter_map(|p| self.part_info(p)).find(|i| i.slot == want).map(|i| i.path);
                let theirs = setup.parts.iter().map(|p| slot_path(&p.class, &p.props)).find(|(s, _)| s == want).map(|x| x.1);
                if mine != theirs {
                    return Err(format!("the two trucks have a different {want}; use \"whole setup\" instead"));
                }
            }
        }
        let replaces = |class: &str, slot: &str| -> bool {
            if scope == "whole" { slot != "model" } else { class == CLASS_ADDON }
        };
        // keep what stays, drop what is replaced, then add copies of the saved parts
        let mut keep = vec![];
        let mut drop = vec![];
        for p in &ids {
            let (class, slot) = match self.part_info(p) {
                Some(i) => (i.class, i.slot),
                None => (self.0.unit_by_name(p).map(|u| u.class.clone()).unwrap_or_default(), String::new()),
            };
            if replaces(&class, &slot) { drop.push(p.clone()) } else { keep.push(p.clone()) }
        }
        let mut fresh = vec![];
        for sp in &setup.parts {
            let (slot, _) = slot_path(&sp.class, &sp.props);
            if !replaces(&sp.class, &slot) {
                continue;
            }
            let nid = self.fresh_id();
            self.0.units.push(Unit { class: sp.class.clone(), name: nid.clone(), props: sp.props.clone() });
            fresh.push(nid);
        }
        self.0.units.retain(|u| !drop.contains(&u.name));
        keep.extend(fresh);
        set_array(self.named_mut(id)?, "accessories", &keep);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truck(n: u32, bumper: &str, chassis: &str) -> String {
        let m = "/def/vehicle/truck/scania.r_2016";
        format!(
            r#"vehicle : _nameless.t{n} {{
 accessories: 5
 accessories[0]: _nameless.m{n}
 accessories[1]: _nameless.c{n}
 accessories[2]: _nameless.e{n}
 accessories[3]: _nameless.b{n}
 accessories[4]: _nameless.w{n}
}}
vehicle_accessory : _nameless.m{n} {{
 data_path: "{m}/data.sii"
 refund: 0
}}
vehicle_accessory : _nameless.c{n} {{
 data_path: "{m}/chassis/{chassis}.sii"
 refund: 100
}}
vehicle_accessory : _nameless.e{n} {{
 data_path: "{m}/engine/dc13_{n}.sii"
 refund: 500
}}
vehicle_addon_accessory : _nameless.b{n} {{
 slot_name: 0
 slot_hookup: 0
 paint_color: (1, 1, 1)
 data_path: "{m}/accessory/f_bumper/{bumper}.sii"
 refund: 50
}}
vehicle_wheel_accessory : _nameless.w{n} {{
 offset: 0
 data_path: "/def/vehicle/r_hub/hub_{n}.sii"
 refund: 10
}}
"#
        )
    }

    fn save() -> Save {
        let text = format!("SiiNunit\n{{\n{}{}{}}}\n", truck(1, "stock", "4x2"), truck(2, "chrome", "4x2"), truck(3, "stock", "6x4"));
        Save(sii::parse(&text).unwrap())
    }

    fn slots(s: &Save, id: &str) -> Vec<(String, String)> {
        s.parts_view(id).unwrap().parts.iter().map(|p| (p.slot.clone(), p.name.clone())).collect()
    }

    #[test]
    fn lists_parts_and_offers_options_from_other_trucks() {
        let s = save();
        let v = s.parts_view("_nameless.t1").unwrap();
        assert_eq!((v.model.as_str(), v.model_name.as_str()), ("scania.r_2016", "Scania R 2016"));
        let groups: Vec<&str> = v.parts.iter().map(|p| p.group).collect();
        assert_eq!(groups, vec!["model", "core", "core", "tuning", "wheels"]);
        let b = v.parts.iter().find(|p| p.slot == "accessory/f_bumper").unwrap();
        assert_eq!((b.slot_name.as_str(), b.name.as_str(), b.removable, b.swappable), ("Front bumper", "Stock", true, true));
        assert!(!v.parts[1].removable && !v.parts[1].swappable, "chassis is protected");
        let bumpers: Vec<&str> = v.options["accessory/f_bumper"].iter().map(|o| o.name.as_str()).collect();
        assert_eq!(bumpers, vec!["Chrome", "Stock"]);
        assert_eq!(v.options["engine"].len(), 3);
        assert!(!v.options.contains_key("chassis"));
    }

    #[test]
    fn remove_swap_and_add_parts() {
        let mut s = save();
        s.set_part("_nameless.t1", "accessory/f_bumper", "/def/vehicle/truck/scania.r_2016/accessory/f_bumper/chrome.sii").unwrap();
        assert!(slots(&s, "_nameless.t1").contains(&("accessory/f_bumper".into(), "Chrome".into())));
        assert_eq!(s.parts_view("_nameless.t1").unwrap().parts.len(), 5, "a swap keeps the part count");
        s.set_part("_nameless.t1", "engine", "/def/vehicle/truck/scania.r_2016/engine/dc13_2.sii").unwrap();
        assert!(s.set_part("_nameless.t1", "chassis", "/def/vehicle/truck/scania.r_2016/chassis/6x4.sii").is_err(), "chassis cannot be swapped");
        assert!(s.set_part("_nameless.t1", "accessory/f_bumper", "/def/vehicle/truck/scania.r_2016/accessory/f_bumper/nope.sii").is_err());
        s.remove_part("_nameless.t1", &s.parts_view("_nameless.t1").unwrap().parts.iter().find(|p| p.slot == "accessory/f_bumper").unwrap().id.clone()).unwrap();
        assert_eq!(s.parts_view("_nameless.t1").unwrap().parts.len(), 4);
        assert!(!slots(&s, "_nameless.t1").iter().any(|x| x.0 == "accessory/f_bumper"));
        // the empty slot can be filled again from what other trucks have
        s.set_part("_nameless.t1", "accessory/f_bumper", "/def/vehicle/truck/scania.r_2016/accessory/f_bumper/stock.sii").unwrap();
        assert_eq!(s.parts_view("_nameless.t1").unwrap().parts.len(), 5);
        let essential = s.parts_view("_nameless.t1").unwrap().parts.iter().find(|p| p.slot == "engine").unwrap().id.clone();
        assert!(s.remove_part("_nameless.t1", &essential).is_err());
        // no orphaned blocks: every part id is a real unit, and the file survives a text round trip
        for p in s.parts_of("_nameless.t1").unwrap() {
            assert!(s.0.unit_by_name(&p).is_some());
        }
        assert_eq!(sii::parse(&s.0.to_text()).unwrap(), s.0);
    }

    #[test]
    fn coach_parts_are_read_like_truck_parts() {
        assert_eq!(slot_of("/def/vehicle/bus/man.lions_24/engine/d26.sii"), ("engine".into(), true));
        assert_eq!(slot_of("/def/vehicle/bus/man.lions_24/accessory/f_bumper/a.sii").0, "accessory/f_bumper");
    }

    #[test]
    fn copy_a_setup_to_another_truck() {
        let mut s = save();
        let text = s.copy_parts("_nameless.t2").unwrap();
        assert!(text.starts_with("TSE-TRUCK1:"));
        // whole setup: truck 3 (different chassis) takes everything from truck 2
        s.paste_parts("_nameless.t3", &text, "whole").unwrap();
        let v = slots(&s, "_nameless.t3");
        assert!(v.contains(&("chassis".into(), "4x2".into())) && v.contains(&("accessory/f_bumper".into(), "Chrome".into())) && v.contains(&("engine".into(), "Dc13 2".into())));
        assert_eq!(v.len(), 5);
        // truck 2's own parts are untouched and have their own ids
        let a: Vec<String> = s.parts_of("_nameless.t2").unwrap();
        let b: Vec<String> = s.parts_of("_nameless.t3").unwrap();
        assert!(a.iter().all(|x| !b.contains(x)), "the copy has its own part blocks");
        // tuning only needs the same chassis: truck 1 and 2 match, truck 1 and a 6x4 truck do not
        let mut s = save();
        s.paste_parts("_nameless.t1", &s.copy_parts("_nameless.t2").unwrap(), "tuning").unwrap();
        let v = slots(&s, "_nameless.t1");
        assert!(v.contains(&("accessory/f_bumper".into(), "Chrome".into())) && v.contains(&("engine".into(), "Dc13 1".into())), "engine stays when only tuning is copied");
        let from3 = s.copy_parts("_nameless.t3").unwrap();
        assert!(s.paste_parts("_nameless.t1", &from3, "tuning").unwrap_err().contains("different chassis"));
        assert!(s.paste_parts("_nameless.t1", "junk", "whole").is_err());
        assert!(s.paste_parts("_nameless.t1", &from3.replace("scania.r_2016", "man.tgx"), "whole").unwrap_err().contains("this truck is a"));
        assert_eq!(sii::parse(&s.0.to_text()).unwrap(), s.0);
    }
}
