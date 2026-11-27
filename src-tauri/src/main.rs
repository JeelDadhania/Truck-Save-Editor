#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use saveedit::{Action, Save};
use serde::Serialize;
use tauri_plugin_updater::UpdaterExt;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const GAMES: [(&str, &str); 2] = [("ETS2", "Euro Truck Simulator 2"), ("ATS", "American Truck Simulator")];
const BACKUP_PREFIX: &str = "game.sii.backup-";

#[derive(Serialize)]
struct SaveRef {
    dir: String,
    name: String,
    modified: u64,
}

#[derive(Serialize)]
struct Profile {
    game: String,
    name: String,
    path: String,
    saves: Vec<SaveRef>,
}

#[derive(Serialize)]
struct Everything {
    overview: saveedit::Overview,
    vehicles: Vec<saveedit::VehicleInfo>,
    garages: Vec<saveedit::GarageInfo>,
    drivers: Vec<saveedit::DriverInfo>,
}

fn secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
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
                    let mut saves: Vec<SaveRef> = fs::read_dir(p.path().join("save"))
                        .into_iter()
                        .flatten()
                        .flatten()
                        .filter(|s| s.path().join("game.sii").is_file())
                        .map(|s| SaveRef {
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

fn load(dir: &str) -> Result<Save, String> {
    let bytes = fs::read(Path::new(dir).join("game.sii")).map_err(|e| format!("cannot read save: {e}"))?;
    Ok(Save(sii::read(&bytes)?))
}

#[tauri::command]
fn load_save(dir: String) -> Result<Everything, String> {
    let s = load(&dir)?;
    Ok(Everything { overview: s.overview()?, vehicles: s.vehicles(), garages: s.garages(), drivers: s.drivers() })
}

/// Apply all edits to memory first; only touch the file if every edit worked.
#[tauri::command]
fn apply_edits(dir: String, actions: Vec<Action>) -> Result<Everything, String> {
    let mut s = load(&dir)?;
    for a in &actions {
        s.apply(a)?;
    }
    let file = Path::new(&dir).join("game.sii");
    fs::copy(&file, Path::new(&dir).join(format!("{BACKUP_PREFIX}{}", now())))
        .map_err(|e| format!("backup failed, nothing changed: {e}"))?;
    fs::write(&file, s.0.to_text()).map_err(|e| format!("write failed: {e}"))?;
    load_save(dir)
}

#[tauri::command]
fn get_cities(dir: String, game: String) -> Result<Vec<saveedit::CityInfo>, String> {
    Ok(load(&dir)?.cities(&game))
}

#[tauri::command]
fn profile_info(path: String) -> Result<saveedit::profile::ProfileInfo, String> {
    saveedit::profile::profile_info(Path::new(&path))
}

#[tauri::command]
fn rename_profile(path: String, name: String) -> Result<String, String> {
    saveedit::profile::rename_profile(Path::new(&path), &name).map(|p| p.to_string_lossy().into())
}

#[tauri::command]
fn clone_profile(path: String, name: String, full: bool) -> Result<String, String> {
    saveedit::profile::clone_profile(Path::new(&path), &name, full).map(|p| p.to_string_lossy().into())
}

#[tauri::command]
fn set_company(path: String, name: String) -> Result<(), String> {
    saveedit::profile::set_company(Path::new(&path), &name)
}

/// Make the game write readable saves (g_save_format 2). The game must be closed.
#[tauri::command]
fn fix_save_format(game: String) -> Result<String, String> {
    let folder = GAMES.iter().find(|g| g.0 == game).ok_or("unknown game")?.1;
    for doc in documents() {
        let cfg = doc.join(folder).join("config.cfg");
        if let Ok(text) = fs::read_to_string(&cfg) {
            fs::copy(&cfg, cfg.with_file_name(format!("config.cfg.backup-{}", now()))).map_err(|e| format!("backup failed: {e}"))?;
            fs::write(&cfg, saveedit::set_cfg_value(&text, "g_save_format", "2")).map_err(|e| format!("write failed: {e}"))?;
            return Ok(cfg.to_string_lossy().into());
        }
    }
    Err("game config.cfg not found".into())
}

/// Returns the new version number if an update is available.
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let up = app.updater().map_err(|e| e.to_string())?;
    Ok(up.check().await.map_err(|e| e.to_string())?.map(|u| u.version))
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let up = app.updater().map_err(|e| e.to_string())?;
    if let Some(u) = up.check().await.map_err(|e| e.to_string())? {
        u.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
        app.restart();
    }
    Ok(())
}

#[tauri::command]
fn list_backups(dir: String) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(BACKUP_PREFIX))
        .collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}

/// Restores a backup; the current file is kept as a new backup first.
#[tauri::command]
fn restore_backup(dir: String, name: String) -> Result<(), String> {
    if !name.starts_with(BACKUP_PREFIX) || name.contains(['/', '\\']) {
        return Err("not a backup file".into());
    }
    let d = Path::new(&dir);
    let file = d.join("game.sii");
    fs::copy(&file, d.join(format!("{BACKUP_PREFIX}{}", now()))).map_err(|e| format!("backup failed: {e}"))?;
    fs::copy(d.join(&name), &file).map_err(|e| format!("restore failed: {e}"))?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![scan_profiles, load_save, apply_edits, get_cities, profile_info, rename_profile, clone_profile, set_company, fix_save_format, check_update, install_update, list_backups, restore_backup])
        .run(tauri::generate_context!())
        .expect("error while running app");
}
