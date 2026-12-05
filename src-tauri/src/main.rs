#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use saveedit::{Action, Save};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_plugin_updater::UpdaterExt;
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

static LOG_FILE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// "2026-11-30 14:03:09 UTC", without pulling in a date library
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Append one line to the log file (app.log, rotated at 1 MB). Never fails the caller.
fn log(level: &str, msg: &str) {
    use std::io::Write;
    let Some(p) = LOG_FILE.get() else { return };
    if fs::metadata(p).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = fs::rename(p, p.with_extension("log.old"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{} [{level}] {}", stamp(), msg.replace('\n', " | "));
    }
}

/// Remove the Windows user name from paths so a log can be shared.
fn redact(text: &str) -> String {
    let mut out = text.to_string();
    if let Ok(home) = std::env::var("USERPROFILE") {
        out = out.replace(&home, "%USERPROFILE%").replace(&home.replace('\\', "/"), "%USERPROFILE%");
    }
    let mut result = String::new();
    let mut rest = out.as_str();
    while let Some(i) = rest.to_lowercase().find("users") {
        let (head, tail) = rest.split_at(i + 5);
        result.push_str(head);
        let sep = tail.chars().next();
        if matches!(sep, Some('\\') | Some('/')) {
            let after = &tail[1..];
            let end = after.find(['\\', '/', '"', ' ']).unwrap_or(after.len());
            result.push(sep.unwrap());
            result.push_str("<user>");
            rest = &after[end..];
        } else {
            rest = tail;
        }
    }
    result.push_str(rest);
    result
}

/// True only in a development build; the update pop-up preview shortcut uses it.
#[tauri::command(async)]
fn is_debug() -> bool {
    cfg!(debug_assertions)
}

#[tauri::command(async)]
fn log_event(level: String, msg: String) {
    log(&level.to_uppercase(), &msg.chars().take(2000).collect::<String>());
}

/// What a tester sends: version, system and the last lines of the log, with user names removed.
#[tauri::command(async)]
fn read_log() -> String {
    let body = LOG_FILE.get().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    let lines: Vec<&str> = body.lines().collect();
    let tail = lines[lines.len().saturating_sub(300)..].join("\n");
    redact(&format!("TruckWright v{}\nSystem: {} {}\n\n{}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, tail))
}

#[tauri::command(async)]
fn open_log_folder() -> Result<(), String> {
    let dir = LOG_FILE.get().and_then(|p| p.parent()).ok_or("no log folder")?;
    std::process::Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

const GAMES: [(&str, &str); 2] = [("ETS2", "Euro Truck Simulator 2"), ("ATS", "American Truck Simulator")];
const BACKUP_PREFIX: &str = "game.sii.backup-";

#[derive(Serialize)]
struct SaveRef {
    dir: String,
    /// the folder name ("autosave", "autosave_drive_2", "3", ...)
    name: String,
    /// when the file on disk was last changed (other programs, sync tools and this editor change it too)
    modified: u64,
    /// when the game itself saved it (from info.sii); falls back to the file time
    saved_at: u64,
    /// the name the player gave this save in the game (empty for autosaves)
    title: String,
    /// "autosave", "quicksave" or "manual"
    kind: &'static str,
    money: Option<i64>,
    xp: Option<i64>,
}

/// Name, money, XP and save time the game wrote into a save's info.sii. Missing or unreadable files give empty values.
fn save_info(dir: &Path) -> (String, Option<i64>, Option<i64>, Option<i64>) {
    let none = (String::new(), None, None, None);
    let Ok(bytes) = fs::read(dir.join("info.sii")) else { return none };
    let Ok(doc) = sii::read(&bytes) else { return none };
    let Some(u) = doc.units.iter().find(|u| u.class == "save_container") else { return none };
    let title = u.get("name").map(sii::unquote).unwrap_or_default();
    (title.trim().to_string(), u.get_i64("info_money_account"), u.get_i64("info_players_experience"), u.get_i64("file_time"))
}

fn save_kind(folder: &str) -> &'static str {
    let f = folder.to_lowercase();
    if f.starts_with("autosave") {
        "autosave"
    } else if f.starts_with("quicksave") {
        "quicksave"
    } else {
        "manual"
    }
}

#[derive(Serialize)]
struct Profile {
    game: String,
    name: String,
    path: String,
    saves: Vec<SaveRef>,
    steam: bool,
    custom: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct CustomFolder {
    path: String,
    game: String,
}

#[derive(Serialize)]
struct Everything {
    overview: saveedit::Overview,
    vehicles: Vec<saveedit::VehicleInfo>,
    garages: Vec<saveedit::GarageInfo>,
    drivers: Vec<saveedit::DriverInfo>,
    coach: Option<saveedit::Coach>,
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

fn read_profile(dir: &Path, game: &str, custom: bool) -> Profile {
    let mut saves: Vec<SaveRef> = fs::read_dir(dir.join("save"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|s| s.path().join("game.sii").is_file())
        .map(|s| {
            let name: String = s.file_name().to_string_lossy().into();
            let (title, money, xp, file_time) = save_info(&s.path());
            let modified = secs(&s.path().join("game.sii"));
            let saved_at = file_time.filter(|t| *t > 0).map_or(modified, |t| t as u64);
            SaveRef { kind: save_kind(&name), name, dir: s.path().to_string_lossy().into(), modified, saved_at, title, money, xp }
        })
        .collect();
    saves.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
    let path = dir.to_string_lossy().to_string();
    Profile {
        game: game.into(),
        name: profile_name(&dir.file_name().unwrap_or_default().to_string_lossy()),
        steam: path.to_lowercase().contains("steam_profiles"),
        path,
        saves,
        custom,
    }
}

/// Every sub-folder of `root` is a profile.
fn read_profiles_in(root: &Path, game: &str, custom: bool, out: &mut Vec<Profile>) {
    if let Ok(rd) = fs::read_dir(root) {
        out.extend(rd.flatten().filter(|e| e.path().is_dir()).map(|e| read_profile(&e.path(), game, custom)));
    }
}

fn folders_file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("custom_folders.json"))
}

fn read_folders(app: &tauri::AppHandle) -> Vec<CustomFolder> {
    folders_file(app).ok().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_folders(app: &tauri::AppHandle, v: &[CustomFolder]) -> Result<(), String> {
    let f = folders_file(app)?;
    fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(f, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn scan_profiles(app: tauri::AppHandle) -> Vec<Profile> {
    let mut out = vec![];
    for doc in documents() {
        for (tag, folder) in GAMES {
            for sub in ["profiles", "steam_profiles"] {
                read_profiles_in(&doc.join(folder).join(sub), tag, false, &mut out);
            }
        }
    }
    for f in read_folders(&app) {
        let root = Path::new(&f.path);
        if root.join("profile.sii").is_file() {
            out.push(read_profile(root, &f.game, true)); // the folder is one profile itself
        } else {
            read_profiles_in(root, &f.game, true, &mut out);
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|p| seen.insert(p.path.to_lowercase()));
    out
}

#[tauri::command(async)]
fn get_folders(app: tauri::AppHandle) -> Vec<CustomFolder> {
    read_folders(&app)
}

#[tauri::command(async)]
fn add_folder(app: tauri::AppHandle, path: String, game: String) -> Result<(), String> {
    if !GAMES.iter().any(|g| g.0 == game) {
        return Err("unknown game".into());
    }
    if !Path::new(&path).is_dir() {
        return Err("that folder does not exist".into());
    }
    let mut v = read_folders(&app);
    if v.iter().any(|f| f.path.eq_ignore_ascii_case(&path)) {
        return Err("that folder is already added".into());
    }
    v.push(CustomFolder { path, game });
    write_folders(&app, &v)
}

#[tauri::command(async)]
fn remove_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let mut v = read_folders(&app);
    v.retain(|f| f.path != path);
    write_folders(&app, &v)
}

fn read_save(dir: &str) -> Result<Save, String> {
    let bytes = fs::read(Path::new(dir).join("game.sii")).map_err(|e| format!("cannot read save: {e}"))?;
    Ok(Save(sii::read(&bytes)?))
}

/// The save opened last, kept so that every tab does not read and decrypt it again.
type Opened = (PathBuf, std::time::SystemTime, u64, std::sync::Arc<Save>);
static OPENED: std::sync::Mutex<Option<Opened>> = std::sync::Mutex::new(None);

/// For reading only (edits start from `read_save`). Read again as soon as the file changes.
fn load(dir: &str) -> Result<std::sync::Arc<Save>, String> {
    let file = Path::new(dir).join("game.sii");
    let meta = fs::metadata(&file).map_err(|e| format!("cannot read save: {e}"))?;
    let (changed, size) = (meta.modified().map_err(|e| e.to_string())?, meta.len());
    // held while reading, so tabs asking at the same time wait for one read
    let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((path, at, len, save)) = opened.as_ref() {
        if *path == file && *at == changed && *len == size {
            return Ok(save.clone());
        }
    }
    let save = std::sync::Arc::new(read_save(dir)?);
    *opened = Some((file, changed, size, save.clone()));
    Ok(save)
}

/// The installed game's folder, looked for in every Steam library.
fn game_dir(game: &str) -> Option<PathBuf> {
    let folder = GAMES.iter().find(|g| g.0 == game)?.1;
    let mut libraries: Vec<PathBuf> = vec![];
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(base) = std::env::var_os(var) {
            libraries.push(PathBuf::from(base).join("Steam"));
        }
    }
    for steam in libraries.clone() {
        let list = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
        libraries.extend(list.lines().filter_map(|l| l.trim().strip_prefix("\"path\"")).map(|v| PathBuf::from(v.trim().trim_matches('"').replace("\\\\", "\\"))));
    }
    libraries.into_iter().map(|l| l.join("steamapps").join("common").join(folder)).find(|p| p.join("base_map.scs").is_file())
}

/// Map places per game, read once per run of the program.
static PLACES: std::sync::Mutex<Option<std::collections::HashMap<String, std::sync::Arc<scsfs::map::Places>>>> = std::sync::Mutex::new(None);

fn places(game: &str) -> Result<std::sync::Arc<scsfs::map::Places>, String> {
    let mut cache = PLACES.lock().unwrap_or_else(|e| e.into_inner());
    let cache = cache.get_or_insert_with(Default::default);
    if let Some(p) = cache.get(game) {
        return Ok(p.clone());
    }
    let dir = game_dir(game).ok_or("The game was not found on this computer. Teleporting to a company needs the game installed through Steam.")?;
    let map = if game == "ATS" { "usa" } else { "europe" };
    let p = std::sync::Arc::new(scsfs::map::read_places(&dir, map)?);
    log("INFO", &format!("read the {game} map: {} companies, {} garages", p.companies.len(), p.garages.len()));
    cache.insert(game.to_string(), p.clone());
    Ok(p)
}

/// Opened game archives per game, and the logos already read (as data URLs; None = the game has none).
type Logos = (std::collections::HashMap<String, Vec<scsfs::Archive>>, std::collections::HashMap<(String, String), Option<String>>);
static LOGOS: std::sync::Mutex<Option<Logos>> = std::sync::Mutex::new(None);

/// Where a logo is kept in the game, best first. `id` is "company:<name>" or "brand:<name>".
fn logo_paths(id: &str) -> Vec<String> {
    let Some((kind, key)) = id.split_once(':') else { return vec![] };
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
        return vec![];
    }
    match kind {
        "brand" => vec![format!("material/ui/brand_logo/{key}.tobj")],
        "company" => {
            let mut paths = vec![format!("material/ui/company/small/{key}.tobj")];
            // dealers and factories ("scania_dlr") use their maker's logo
            if let Some((maker, _)) = key.split_once('_') {
                paths.push(format!("material/ui/company/small/{maker}.tobj"));
            }
            paths
        }
        _ => vec![],
    }
}

/// The picture a material file points at: `source : "name.tobj"`, beside it unless it starts with "/".
fn mat_source(mat_path: &str, text: &str) -> Option<String> {
    let source = text.split_once("source")?.1.split('"').nth(1)?;
    if source.starts_with('/') {
        return Some(source[1..].to_string());
    }
    Some(format!("{}/{source}", mat_path.rsplit_once('/')?.0))
}

/// The company and truck brand logos, read from the player's own game. Nothing of the game is shipped.
#[tauri::command]
async fn logos(game: String, ids: Vec<String>) -> Result<std::collections::HashMap<String, String>, String> {
    let mut lock = LOGOS.lock().unwrap_or_else(|e| e.into_inner());
    let (archives, cache) = lock.get_or_insert_with(Default::default);
    if !archives.contains_key(&game) {
        let Some(dir) = game_dir(&game) else { return Ok(Default::default()) };
        let mut paths = vec![dir.join("base.scs"), dir.join("base_vehicle.scs")];
        let mut dlcs: Vec<PathBuf> = fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("dlc_") && n.ends_with(".scs")))
            .collect();
        dlcs.sort();
        paths.append(&mut dlcs);
        archives.insert(game.clone(), paths.iter().filter_map(|p| scsfs::Archive::open(p).ok()).collect());
    }
    let list = archives.get_mut(&game).ok_or("no game archives")?;
    let mut out = std::collections::HashMap::new();
    for id in ids.into_iter().take(500) {
        let url = cache.entry((game.clone(), id.clone())).or_insert_with(|| {
            logo_paths(&id).iter().find_map(|path| {
                let mat = path.replace(".tobj", ".mat");
                list.iter_mut()
                    .find_map(|a| a.picture(path).ok().flatten())
                    .or_else(|| {
                        // some companies only have a material that borrows another picture
                        let text = list.iter_mut().find_map(|a| a.read(&mat).ok().flatten())?;
                        let shared = mat_source(&mat, &String::from_utf8_lossy(&text))?;
                        list.iter_mut().find_map(|a| a.picture(&shared).ok().flatten())
                    })
                    .map(|png| format!("data:image/png;base64,{}", B64.encode(png)))
            })
        });
        if let Some(url) = url {
            out.insert(id, url.clone());
        }
    }
    Ok(out)
}

/// A place the truck can be put at.
#[derive(Serialize)]
struct Place {
    city: String,
    /// "city", "company" or "garage"
    kind: &'static str,
    /// the company's key and proper name; empty otherwise
    company: String,
    name: String,
    placement: String,
}

#[derive(Serialize)]
struct TeleportInfo {
    state: saveedit::Teleport,
    places: Vec<Place>,
    /// why there are no places, empty when the map was read
    map_error: String,
}

/// Read the map ahead of time, so the Teleport tab does not have to wait for it.
#[tauri::command]
async fn warm_map(game: String) {
    // a missing game is reported by the Teleport tab itself
    let _ = places(&game);
}

/// Where every company yard is on the map ("company.city" -> x, z), to estimate road distances.
#[tauri::command]
async fn map_points(game: String) -> std::collections::HashMap<String, (f32, f32)> {
    // without the game there is nothing to estimate from, and the distance is typed by hand
    places(&game).map(|m| m.companies.iter().map(|((city, company), p)| (format!("{company}.{city}"), (p.x, p.z))).collect()).unwrap_or_default()
}

/// The bus stops a coach job can use.
#[tauri::command(async)]
fn coach_stops(dir: String) -> Result<Vec<saveedit::CoachStop>, String> {
    Ok(load(&dir)?.coach_stops())
}

/// Distance and time of every leg through these cities.
#[tauri::command(async)]
fn coach_route(dir: String, game: String, stops: Vec<String>) -> Result<Vec<saveedit::CoachLeg>, String> {
    // without the game only the legs the save already knows can be used
    let centres = places(&game).map(|m| m.centres.clone()).unwrap_or_default();
    load(&dir)?.coach_route(&stops, &centres)
}

/// The teleport state of a save, and every company and garage of the save that the map shows.
#[tauri::command]
async fn teleport_info(dir: String, game: String) -> Result<TeleportInfo, String> {
    let save = load(&dir)?;
    let state = save.teleport_state();
    let map = match places(&game) {
        Ok(m) => m,
        Err(map_error) => {
            log("ERROR", &format!("map: {map_error}"));
            return Ok(TeleportInfo { state, places: vec![], map_error });
        }
    };
    let mut found: Vec<Place> = save
        .garage_list()
        .into_iter()
        .filter_map(|city| map.garages.get(&city).map(|p| Place { placement: p.placement(), city, kind: "garage", company: String::new(), name: String::new() }))
        .collect();
    let companies = save.company_list();
    found.extend(companies.iter().filter_map(|key| {
        map.companies.get(key).map(|p| Place { placement: p.placement(), city: key.0.clone(), kind: "company", name: saveedit::company_display(&key.1), company: key.1.clone() })
    }));
    // "the city" itself: the garage or company yard nearest to the middle of the city
    let mut nearest: std::collections::HashMap<&str, (f32, &scsfs::map::Point)> = Default::default();
    // only this save's garages: the map reader also turns up a few junk entries with nonsense city names
    let mine: std::collections::HashSet<String> = save.garage_list().into_iter().collect();
    let garages = map.garages.iter().filter(|(city, _)| mine.contains(*city)).map(|(city, p)| (city.as_str(), p));
    let yards = companies.iter().filter_map(|key| map.companies.get(key).map(|p| (key.0.as_str(), p)));
    for (city, p) in garages.chain(yards) {
        let Some((x, z)) = map.centres.get(city) else { continue };
        let distance = (p.x - x).hypot(p.z - z);
        if nearest.get(city).is_none_or(|(d, _)| distance < *d) {
            nearest.insert(city, (distance, p));
        }
    }
    found.extend(nearest.into_iter().map(|(city, (_, p))| Place { placement: p.placement(), city: city.to_string(), kind: "city", company: String::new(), name: String::new() }));
    Ok(TeleportInfo { state, places: found, map_error: String::new() })
}

#[tauri::command(async)]
fn load_save(dir: String) -> Result<Everything, String> {
    let r = (|| -> Result<Everything, String> {
        let s = load(&dir)?;
        Ok(Everything { overview: s.overview()?, vehicles: s.vehicles(), garages: s.garages(), drivers: s.drivers(), coach: s.coach() })
    })();
    match &r {
        Ok(e) => log("INFO", &format!("opened a save: {} trucks and trailers, {} garages, {} drivers", e.vehicles.len(), e.garages.len(), e.drivers.len())),
        Err(e) => log("ERROR", &format!("could not open {dir}: {e}")),
    }
    r
}

/// Apply all edits to memory first; only touch the file if every edit worked.
#[tauri::command(async)]
fn apply_edits(dir: String, actions: Vec<Action>) -> Result<Everything, String> {
    let kinds: Vec<String> = actions.iter().map(|a| format!("{a:?}").split([' ', '(']).next().unwrap_or("").to_string()).collect();
    let mut s = read_save(&dir)?;
    for a in &actions {
        if let Err(e) = s.apply(a) {
            log("ERROR", &format!("edit failed ({}): {e}", format!("{a:?}").split([' ', '(']).next().unwrap_or("")));
            return Err(e);
        }
    }
    let file = Path::new(&dir).join("game.sii");
    fs::copy(&file, Path::new(&dir).join(format!("{BACKUP_PREFIX}{}", now())))
        .map_err(|e| { log("ERROR", &format!("backup failed: {e}")); format!("backup failed, nothing changed: {e}") })?;
    fs::write(&file, s.0.to_text()).map_err(|e| { log("ERROR", &format!("write failed: {e}")); format!("write failed: {e}") })?;
    log("INFO", &format!("saved {} edit(s): {}", kinds.len(), kinds.join(", ")));
    load_save(dir)
}

#[tauri::command(async)]
fn get_cities(dir: String, game: String) -> Result<Vec<saveedit::CityInfo>, String> {
    Ok(load(&dir)?.cities(&game))
}

#[tauri::command(async)]
fn profile_info(path: String) -> Result<saveedit::profile::ProfileInfo, String> {
    saveedit::profile::profile_info(Path::new(&path))
}

#[tauri::command(async)]
fn rename_profile(path: String, name: String) -> Result<String, String> {
    saveedit::profile::rename_profile(Path::new(&path), &name).map(|p| p.to_string_lossy().into())
}

#[tauri::command(async)]
fn clone_profile(path: String, name: String, full: bool) -> Result<String, String> {
    saveedit::profile::clone_profile(Path::new(&path), &name, full).map(|p| p.to_string_lossy().into())
}

#[tauri::command(async)]
fn set_company(path: String, name: String) -> Result<(), String> {
    saveedit::profile::set_company(Path::new(&path), &name)
}

/// Make the game write readable saves (g_save_format 2). The game must be closed.
#[tauri::command(async)]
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

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    /// the release notes written for that version (may be empty)
    notes: String,
}

/// Returns the new version and its notes if an update is available.
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    // give up on a stuck request quickly, so the next try is not far away
    let up = app.updater_builder().timeout(std::time::Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    Ok(up.check().await.map_err(|e| e.to_string())?.map(|u| UpdateInfo { version: u.version, notes: u.body.unwrap_or_default() }))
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

/// Settings files (game options, controls, shifter layouts) a profile has.
#[tauri::command(async)]
fn settings_files(path: String) -> Vec<saveedit::profile::SettingsFile> {
    saveedit::profile::settings_files(Path::new(&path))
}

#[tauri::command(async)]
fn copy_settings(from: String, to: String, names: Vec<String>) -> Result<usize, String> {
    saveedit::profile::copy_settings(Path::new(&from), Path::new(&to), &names)
}

#[tauri::command(async)]
fn export_settings(path: String, names: Vec<String>, zip: String) -> Result<usize, String> {
    saveedit::profile::export_settings(Path::new(&path), &names, Path::new(&zip))
}

#[tauri::command(async)]
fn zip_settings(zip: String) -> Result<Vec<saveedit::profile::SettingsFile>, String> {
    saveedit::profile::zip_settings(Path::new(&zip))
}

#[tauri::command(async)]
fn import_settings(zip: String, to: String, names: Vec<String>) -> Result<usize, String> {
    saveedit::profile::import_settings(Path::new(&zip), Path::new(&to), &names)
}

fn lang_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_config_dir().map_err(|e| e.to_string())?.join("lang"))
}

fn valid_lang_code(code: &str) -> bool {
    (2..=12).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

#[derive(Serialize)]
struct CustomLang {
    code: String,
    name: String,
}

/// Translation files the user made or edited (the old tool's "Make blank translation").
#[tauri::command(async)]
fn custom_langs(app: tauri::AppHandle) -> Vec<CustomLang> {
    let Ok(dir) = lang_dir(&app) else { return vec![] };
    let mut out: Vec<CustomLang> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let code = p.file_stem()?.to_str()?.to_string();
            (p.extension()? == "json" && valid_lang_code(&code)).then(|| {
                let name = fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v.get("_name")?.as_str().map(String::from)).unwrap_or_else(|| code.clone());
                CustomLang { code, name }
            })
        })
        .collect();
    out.sort_by(|a, b| a.code.cmp(&b.code));
    out
}

#[tauri::command(async)]
fn read_custom_lang(app: tauri::AppHandle, code: String) -> Result<String, String> {
    if !valid_lang_code(&code) {
        return Err("bad language code".into());
    }
    fs::read_to_string(lang_dir(&app)?.join(format!("{code}.json"))).map_err(|e| e.to_string())
}

/// Create a blank translation file for a language and show the folder. An existing file is never overwritten.
#[tauri::command(async)]
fn make_blank_translation(app: tauri::AppHandle, code: String, content: String) -> Result<String, String> {
    if !valid_lang_code(&code) {
        return Err("bad language code".into());
    }
    serde_json::from_str::<serde_json::Value>(&content).map_err(|_| "the template is not valid".to_string())?;
    let dir = lang_dir(&app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{code}.json"));
    if !file.exists() {
        fs::write(&file, content).map_err(|e| format!("write failed: {e}"))?;
    }
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    Ok(file.to_string_lossy().into())
}

/// Open one of the project's own web pages in the browser. Anything else is refused.
#[tauri::command(async)]
fn open_link(url: String) -> Result<(), String> {
    const OK: [&str; 4] = ["https://github.com/JeelDadhania/Truck-Save-Editor", "https://github.com/LIPtoH/TS-SE-Tool", "https://github.com/storytold/craft-launcher", "https://forum.scssoft.com"];
    if !OK.iter().any(|l| url == *l || url.starts_with(&format!("{l}/"))) || url.contains(['&', '"', ' ', '^', '|', '<', '>']) {
        return Err("that link is not allowed".into());
    }
    std::process::Command::new("cmd").args(["/C", "start", "", &url]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Every part of a truck, and the parts that could replace them.
#[tauri::command(async)]
fn get_parts(dir: String, id: String) -> Result<saveedit::PartsView, String> {
    load(&dir)?.parts_view(&id)
}

/// A truck's whole setup as text for copy/paste.
#[tauri::command(async)]
fn copy_parts(dir: String, id: String) -> Result<String, String> {
    load(&dir)?.copy_parts(&id)
}

/// Paint of one vehicle as text for copy/paste.
#[tauri::command(async)]
fn copy_paint(dir: String, id: String) -> Result<String, String> {
    load(&dir)?.copy_paint(&id)
}

/// Companies, their job offers and cargo seeds, and the cargo/trailer catalog learned from this save.
#[tauri::command(async)]
fn get_market(dir: String) -> Result<saveedit::Market, String> {
    Ok(load(&dir)?.market())
}

/// The profile picture (avatar.png) as a data URL, or nothing if the profile has none.
#[tauri::command(async)]
fn get_avatar(path: String) -> Option<String> {
    let bytes = fs::read(Path::new(&path).join("avatar.png")).ok()?;
    Some(format!("data:image/png;base64,{}", B64.encode(bytes)))
}

/// Save a new profile picture. The UI sends a square PNG as base64; the old one is kept as a backup.
#[tauri::command(async)]
fn set_avatar(path: String, png_base64: String) -> Result<(), String> {
    let bytes = B64.decode(png_base64.trim()).map_err(|_| "the image data is not valid".to_string())?;
    if bytes.len() < 8 || bytes[..8] != [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] || bytes.len() > 2_000_000 {
        return Err("the picture must be a PNG under 2 MB".into());
    }
    let file = Path::new(&path).join("avatar.png");
    if file.exists() {
        fs::copy(&file, Path::new(&path).join(format!("avatar.png.backup-{}", now()))).map_err(|e| format!("backup failed: {e}"))?;
    }
    fs::write(file, bytes).map_err(|e| format!("write failed: {e}"))
}

/// Show a folder in File Explorer.
#[tauri::command(async)]
fn open_folder(path: String) -> Result<(), String> {
    if !Path::new(&path).is_dir() {
        return Err("that folder does not exist".into());
    }
    std::process::Command::new("explorer").arg(&path).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Write a readable text copy of the save next to it (the old tool's "Decrypt").
#[tauri::command(async)]
fn export_readable(dir: String) -> Result<String, String> {
    let s = load(&dir)?;
    let out = Path::new(&dir).join("game.readable.txt");
    fs::write(&out, s.0.to_text()).map_err(|e| format!("write failed: {e}"))?;
    Ok(out.to_string_lossy().into())
}

#[tauri::command(async)]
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
#[tauri::command(async)]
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
        .setup(|app| {
            if let Ok(dir) = app.path().app_log_dir() {
                let _ = fs::create_dir_all(&dir);
                let _ = LOG_FILE.set(dir.join("app.log"));
            }
            // The window starts hidden and the page shows it once it has drawn; this is only a safety net.
            if let Some(w) = app.get_webview_window("main") {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let _ = w.show();
                });
            }
            std::panic::set_hook(Box::new(|info| log("PANIC", &info.to_string())));
            log("INFO", &format!("started v{} on {} {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
            Ok(())
        })
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![scan_profiles, get_folders, add_folder, remove_folder, load_save, apply_edits, get_cities, profile_info, rename_profile, clone_profile, set_company, fix_save_format, check_update, install_update, settings_files, copy_settings, export_settings, zip_settings, import_settings, custom_langs, read_custom_lang, make_blank_translation, open_link, get_parts, copy_parts, copy_paint, get_market, get_avatar, set_avatar, open_folder, export_readable, list_backups, restore_backup, log_event, read_log, open_log_folder, is_debug, teleport_info, warm_map, map_points, coach_stops, coach_route, logos])
        .run(tauri::generate_context!())
        .expect("error while running app");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_names_are_removed_from_paths() {
        assert_eq!(redact(r"could not open C:\Users\Jeel\Documents\x"), r"could not open C:\Users\<user>\Documents\x");
        assert_eq!(redact("C:/Users/Jeel/a and D:/Users/Bob"), "C:/Users/<user>/a and D:/Users/<user>");
        assert_eq!(redact("nothing here"), "nothing here");
    }

    #[test]
    fn save_folders_are_told_apart() {
        assert_eq!(save_kind("autosave"), "autosave");
        assert_eq!(save_kind("autosave_drive_3"), "autosave");
        assert_eq!(save_kind("quicksave"), "quicksave");
        assert_eq!(save_kind("3"), "manual");
    }

    #[test]
    fn save_info_reads_the_name_money_and_xp() {
        let dir = std::env::temp_dir().join(format!("tw-info-{}", now()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("info.sii"), "SiiNunit\n{\nsave_container : _nameless.1.2.3 {\n name: \"Before the job\"\n file_time: 1700000000\n info_money_account: 5000\n info_players_experience: 120\n}\n}\n").unwrap();
        assert_eq!(save_info(&dir), ("Before the job".to_string(), Some(5000), Some(120), Some(1700000000)));
        assert_eq!(save_info(&dir.join("missing")), (String::new(), None, None, None));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Runs only when TSE_REAL_SAVE points at a save folder and the game is installed.
    #[test]
    fn teleport_places_if_provided() {
        let Ok(dir) = std::env::var("TSE_REAL_SAVE") else { return };
        let save = load(&dir).unwrap();
        let known: std::collections::HashSet<String> = save.company_list().into_iter().map(|(city, _)| city).chain(save.garage_list()).collect();
        let info = tauri::async_runtime::block_on(teleport_info(dir, "ETS2".into())).unwrap();
        let strange: Vec<&String> = info.places.iter().map(|p| &p.city).filter(|c| !known.contains(*c)).collect();
        assert!(strange.is_empty(), "cities that are not in the save: {strange:?}");
        let count = |k: &str| info.places.iter().filter(|p| p.kind == k).count();
        println!("{} garages, {} companies, {} cities, error: '{}'", count("garage"), count("company"), count("city"), info.map_error);
        let sample = info.places.iter().find(|p| p.city == "hannover" && p.company == "scania_dlr").map(|p| p.placement.clone());
        println!("hannover scania_dlr: {sample:?}");
    }

    #[test]
    fn logo_paths_only_accept_game_names() {
        assert_eq!(logo_paths("brand:scania"), vec!["material/ui/brand_logo/scania.tobj"]);
        assert_eq!(logo_paths("company:scania_dlr").len(), 2);
        assert!(logo_paths("company:../x").is_empty() && logo_paths("other:a").is_empty() && logo_paths("company:").is_empty());
    }

    #[test]
    fn material_files_point_beside_themselves() {
        assert_eq!(mat_source("a/b/x.mat", "texture : \"texture\" { source : \"y.tobj\" }").as_deref(), Some("a/b/y.tobj"));
        assert_eq!(mat_source("a/x.mat", "source : \"/c/y.tobj\"").as_deref(), Some("c/y.tobj"));
        assert_eq!(mat_source("a/x.mat", "nothing"), None);
    }

    /// Runs only when TSE_REAL_SAVE points at a save folder: every logo the save could ask for.
    #[test]
    fn all_save_logos_if_provided() {
        let Ok(dir) = std::env::var("TSE_REAL_SAVE") else { return };
        if !Path::new(&dir).is_dir() {
            return;
        }
        let save = load(&dir).unwrap();
        let mut ids: Vec<String> = save.company_list().into_iter().map(|(_, co)| format!("company:{co}")).collect();
        ids.sort();
        ids.dedup();
        ids.extend(["daf", "iveco", "man", "mercedes", "renault", "scania", "volvo"].map(|b| format!("brand:{b}")));
        let total = ids.len();
        let got = tauri::async_runtime::block_on(logos("ETS2".into(), ids.clone())).unwrap();
        let missing: Vec<&String> = ids.iter().filter(|i| !got.contains_key(*i)).take(12).collect();
        println!("logos {}/{total}; missing sample: {missing:?}", got.len());
    }

    /// Runs only when TSE_REAL_SAVE is set and the game is installed.
    #[test]
    fn logos_if_provided() {
        if std::env::var("TSE_REAL_SAVE").is_err() {
            return;
        }
        let ids = ["company:kaarfor", "company:scania_dlr", "company:cont_port", "brand:scania", "brand:volvo", "brand:daf", "brand:mercedes"];
        let t = std::time::Instant::now();
        let got = tauri::async_runtime::block_on(logos("ETS2".into(), ids.iter().map(|s| s.to_string()).collect())).unwrap();
        println!("logos {}/{} in {} ms: {:?}", got.len(), ids.len(), t.elapsed().as_millis(), got.keys().collect::<Vec<_>>());
    }

    #[test]
    fn stamp_has_the_expected_shape() {
        let s = stamp();
        assert!(s.len() == 23 && s.ends_with("UTC") && s.starts_with("20"), "{s}");
    }
}
