#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const GAMES: [(&str, &str); 2] = [("ETS2", "Euro Truck Simulator 2"), ("ATS", "American Truck Simulator")];
const SKILLS: [&str; 6] = ["adr", "long_dist", "heavy", "fragile", "urgent", "mechanical"];

#[derive(Serialize)]
struct Save {
    dir: String,
    name: String,
    modified: u64,
}

#[derive(Serialize)]
struct Profile {
    game: String,
    name: String,
    path: String,
    saves: Vec<Save>,
}

#[derive(Serialize, Deserialize)]
struct Summary {
    money: i64,
    xp: i64,
    /// (skill key, value) in a fixed order.
    skills: Vec<(String, i64)>,
}

fn secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Profile folders are the profile name in hex; fall back to the raw name.
fn profile_name(folder: &str) -> String {
    let b: Option<Vec<u8>> = (folder.len() % 2 == 0 && !folder.is_empty())
        .then(|| (0..folder.len()).step_by(2).map(|i| u8::from_str_radix(&folder[i..i + 2], 16).ok()).collect())
        .flatten();
    b.and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| folder.to_string())
}

fn documents() -> Vec<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    vec![home.join("Documents"), home.join("OneDrive").join("Documents")]
}

#[tauri::command]
fn scan_profiles() -> Vec<Profile> {
    let mut out = vec![];
    for doc in documents() {
        for (tag, folder) in GAMES {
            for sub in ["profiles", "steam_profiles"] {
                let Ok(rd) = fs::read_dir(doc.join(folder).join(sub)) else { continue };
                for p in rd.flatten().filter(|e| e.path().is_dir()) {
                    let mut saves: Vec<Save> = fs::read_dir(p.path().join("save"))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|s| s.path().join("game.sii").is_file())
                        .map(|s| Save {
                            name: s.file_name().to_string_lossy().into(),
                            dir: s.path().to_string_lossy().into(),
                            modified: secs(&s.path().join("game.sii")),
                        })
                        .collect();
                    saves.sort_by(|a, b| b.modified.cmp(&a.modified));
                    out.push(Profile {
                        game: tag.into(),
                        name: profile_name(&p.file_name().to_string_lossy()),
                        path: p.path().to_string_lossy().into(),
                        saves,
                    });
                }
            }
        }
    }
    out
}

fn load(dir: &str) -> Result<sii::Sii, String> {
    let bytes = fs::read(Path::new(dir).join("game.sii")).map_err(|e| format!("cannot read save: {e}"))?;
    sii::read(&bytes)
}

#[tauri::command]
fn load_save(dir: String) -> Result<Summary, String> {
    let s = load(&dir)?;
    let eco = s.unit("economy").ok_or("save has no economy block")?;
    let money = eco.get("bank").and_then(|b| s.unit_by_name(b)).and_then(|b| b.get_i64("money_account")).unwrap_or(0);
    Ok(Summary {
        money,
        xp: eco.get_i64("experience_points").unwrap_or(0),
        skills: SKILLS.iter().map(|k| (k.to_string(), eco.get_i64(k).unwrap_or(0))).collect(),
    })
}

#[tauri::command]
fn save_edit(dir: String, edit: Summary) -> Result<String, String> {
    let mut s = load(&dir)?;
    let bank = s.unit("economy").and_then(|e| e.get("bank")).ok_or("save has no bank")?.to_string();
    s.units
        .iter_mut()
        .find(|u| u.name == bank)
        .ok_or("bank block missing")?
        .set("money_account", edit.money.max(0));
    let eco = s.unit_mut("economy").ok_or("save has no economy block")?;
    eco.set("experience_points", edit.xp.max(0));
    for (k, v) in &edit.skills {
        if SKILLS.contains(&k.as_str()) {
            eco.set(k, (*v).max(0));
        }
    }
    let file = Path::new(&dir).join("game.sii");
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let backup = Path::new(&dir).join(format!("game.sii.backup-{stamp}"));
    fs::copy(&file, &backup).map_err(|e| format!("backup failed, nothing changed: {e}"))?;
    fs::write(&file, s.to_text()).map_err(|e| format!("write failed: {e}"))?;
    Ok(backup.to_string_lossy().into())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![scan_profiles, load_save, save_edit])
        .run(tauri::generate_context!())
        .expect("error while running app");
}
