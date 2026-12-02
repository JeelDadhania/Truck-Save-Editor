//! Where companies and garages stand on the map, read from the installed game.
//!
//! The map is cut into sector files (`map/<name>/sec+0000+0000.base`). A sector is a header and
//! then items; every item starts with its type (u32), its id (u64) and a box of eight floats.
//! Company items (type 6) name their city 57 bytes in and the company 73 bytes in; garage items
//! (type 22) name their city 57 bytes in. Both point at map nodes by id. A node is 56 bytes: its
//! id, a position in 256ths of a metre, a rotation (w, x, y, z) and two item ids.
//!
//! Items have no length, so they are recognised where they start and checked: a plausible box,
//! readable names and a link to a real node.

use crate::{Archive, Result};
use std::collections::HashMap;
use std::path::Path;

const COMPANY: u32 = 6;
const GARAGE: u32 = 22;
/// A city's area; its box tells where the middle of the city is.
const CITY: u32 = 12;
const NODE_LEN: usize = 56;

/// A point on the map the truck can be put at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// rotation as the map stores it: w, x, y, z
    pub rotation: [f32; 4],
}

impl Point {
    /// The position the way a save writes it: `(x, y, z) (w; x, y, z)`, floats as `&` + hex bits.
    pub fn placement(&self) -> String {
        let f = |v: f32| if v == v.trunc() && v.abs() < 1e7 { format!("{}", v as i64) } else { format!("&{:08x}", v.to_bits()) };
        let [w, x, y, z] = self.rotation;
        format!("({}, {}, {}) ({}; {}, {}, {})", f(self.x), f(self.y), f(self.z), f(w), f(x), f(y), f(z))
    }
}

#[derive(Debug, Default)]
pub struct Places {
    /// (city, company) -> where its point is
    pub companies: HashMap<(String, String), Point>,
    /// city -> its garage
    pub garages: HashMap<String, Point>,
    /// city -> middle of its largest area (x east, z south)
    pub centres: HashMap<String, (f32, f32)>,
}

/// The game packs short names into a number, base 38.
fn name_of(mut value: u64) -> Option<String> {
    const LETTERS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz_";
    let mut text = String::new();
    while value > 0 {
        let i = (value % 38) as usize;
        value /= 38;
        text.push(*LETTERS.get(i.checked_sub(1)?)? as char);
    }
    (text.len() >= 2).then_some(text)
}

fn word(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn long(b: &[u8], at: usize) -> u64 {
    u64::from(word(b, at)) | u64::from(word(b, at + 4)) << 32
}
fn float(b: &[u8], at: usize) -> f32 {
    f32::from_bits(word(b, at))
}

fn node_at(b: &[u8], at: usize) -> Option<(u64, Point)> {
    let rotation = [float(b, at + 20), float(b, at + 24), float(b, at + 28), float(b, at + 32)];
    let length: f32 = rotation.iter().map(|v| v * v).sum();
    let id = long(b, at);
    if !(0.999..1.001).contains(&length) || id == 0 || (long(b, at + 36) == 0 && long(b, at + 44) == 0) {
        return None;
    }
    let c = |i: usize| word(b, at + 8 + i * 4) as i32 as f32 / 256.0;
    let p = Point { x: c(0), y: c(1), z: c(2), rotation };
    (p.x.abs() < 200_000.0 && p.z.abs() < 200_000.0 && p.y.abs() < 3_000.0).then_some((id, p))
}

/// An item of the wanted kind that starts at `at`: (kind, city, company).
fn item_at(b: &[u8], at: usize) -> Option<(u32, String, String)> {
    let kind = word(b, at);
    if (kind != COMPANY && kind != GARAGE && kind != CITY) || long(b, at + 4) == 0 {
        return None;
    }
    if !(0..8).all(|i| {
        let v = float(b, at + 12 + i * 4);
        v.is_finite() && v.abs() < 2_000_000.0
    }) {
        return None;
    }
    let city = name_of(long(b, at + 57))?;
    let company = if kind == COMPANY { name_of(long(b, at + 73))? } else { String::new() };
    Some((kind, city, company))
}

/// The first node the item points at, looking just after its names.
fn linked(b: &[u8], at: usize, kind: u32, nodes: &HashMap<u64, Point>) -> Option<Point> {
    let from = if kind == COMPANY { 81 } else { 65 };
    (from..from + 60).filter(|o| at + o + 8 <= b.len()).find_map(|o| nodes.get(&long(b, at + o)).copied())
}

/// Find the places in a set of sector files.
pub fn places_in(sectors: &[Vec<u8>]) -> Places {
    let mut nodes = HashMap::new();
    let all_nodes = on_all_cores(sectors, |b| (0..b.len().saturating_sub(NODE_LEN - 1)).filter_map(|at| node_at(b, at)).collect());
    for (id, p) in all_nodes {
        nodes.entry(id).or_insert(p);
    }
    let mut out = Places::default();
    let mut area: HashMap<String, f32> = HashMap::new();
    let items = on_all_cores(sectors, |b| (20..b.len().saturating_sub(80)).filter_map(|at| item_at(b, at).map(|item| (b, at, item))).collect());
    for (b, at, (kind, city, company)) in items {
        if kind == CITY {
            let (x0, z0, x1, z1) = (float(b, at + 12), float(b, at + 20), float(b, at + 32), float(b, at + 40));
            let size = (x1 - x0) * (z1 - z0);
            if x1 > x0 && z1 > z0 && x1 - x0 < 30_000.0 && z1 - z0 < 30_000.0 && size > area.get(&city).copied().unwrap_or(0.0) {
                area.insert(city.clone(), size);
                out.centres.insert(city, ((x0 + x1) / 2.0, (z0 + z1) / 2.0));
            }
            continue;
        }
        let Some(point) = linked(b, at, kind, &nodes) else { continue };
        if kind == COMPANY {
            out.companies.entry((city, company)).or_insert(point);
        } else {
            out.garages.entry(city).or_insert(point);
        }
    }
    out
}

/// Run `search` over every sector, spread over the processor's cores; results stay in sector order.
fn on_all_cores<'a, T: Send>(sectors: &'a [Vec<u8>], search: impl Fn(&'a [u8]) -> Vec<T> + Sync) -> Vec<T> {
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let per_core = sectors.len().div_ceil(cores).max(1);
    let search = &search;
    std::thread::scope(|scope| {
        let workers: Vec<_> = sectors.chunks(per_core).map(|part| scope.spawn(move || part.iter().flat_map(|b| search(b)).collect::<Vec<T>>())).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

/// Read every sector of the game's map (`europe` or `usa`) from the base map and the map DLCs.
pub fn read_places(game_dir: &Path, map: &str) -> Result<Places> {
    let mut archives = vec![game_dir.join("base_map.scs")];
    let mut dlcs: Vec<_> = std::fs::read_dir(game_dir)
        .map_err(|e| format!("cannot read the game folder: {e}"))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("dlc_") && n.ends_with(".scs")))
        .collect();
    dlcs.sort();
    archives.append(&mut dlcs);

    let mut sectors = Vec::new();
    for path in archives {
        // a DLC without map files (paint jobs, trailers) simply has no such folder
        let Ok(mut archive) = Archive::open(&path) else { continue };
        let folder = format!("map/{map}");
        let Some(list) = archive.list(&folder)? else { continue };
        for file in list.files.iter().filter(|f| f.ends_with(".base")) {
            if let Some(bytes) = archive.read(&format!("{folder}/{file}"))? {
                sectors.push(bytes);
            }
        }
    }
    if sectors.is_empty() {
        return Err("no map files were found in the game folder".into());
    }
    Ok(places_in(&sectors))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(s: &str) -> u64 {
        const LETTERS: &str = "0123456789abcdefghijklmnopqrstuvwxyz_";
        s.chars().rev().fold(0, |v, c| v * 38 + LETTERS.find(c).unwrap() as u64 + 1)
    }

    #[test]
    fn finds_a_company_and_its_point() {
        let mut b = vec![0u8; 20];
        let at = b.len();
        b.resize(at + 140, 0);
        b[at..at + 4].copy_from_slice(&COMPANY.to_le_bytes());
        b[at + 4..at + 12].copy_from_slice(&77u64.to_le_bytes());
        b[at + 57..at + 65].copy_from_slice(&token("hannover").to_le_bytes());
        b[at + 73..at + 81].copy_from_slice(&token("scania_dlr").to_le_bytes());
        b[at + 81..at + 89].copy_from_slice(&9000u64.to_le_bytes());
        let mut node = 9000u64.to_le_bytes().to_vec();
        for v in [-1244i32 * 256, 13 * 256, -10341 * 256] {
            node.extend(v.to_le_bytes());
        }
        for v in [1f32, 0.0, 0.0, 0.0] {
            node.extend(v.to_le_bytes());
        }
        node.extend(77u64.to_le_bytes());
        node.extend(0u64.to_le_bytes());
        node.resize(NODE_LEN, 0);
        b.extend(node);
        let places = places_in(&[b]);
        let p = places.companies[&("hannover".to_string(), "scania_dlr".to_string())];
        assert_eq!((p.x, p.y, p.z), (-1244.0, 13.0, -10341.0));
        assert_eq!(p.placement(), "(-1244, 13, -10341) (1; 0, 0, 0)");
        assert_eq!(name_of(token("berlin")).as_deref(), Some("berlin"));
    }

    /// Runs only when TSE_GAME_DIR points at the game; TSE_COMPANIES (lines "company.city") measures coverage.
    #[test]
    fn real_map_if_provided() {
        let Ok(dir) = std::env::var("TSE_GAME_DIR") else { return };
        let t = std::time::Instant::now();
        let places = read_places(Path::new(&dir), "europe").unwrap();
        println!("{} companies, {} garages, {} city centres in {:.1} s", places.companies.len(), places.garages.len(), places.centres.len(), t.elapsed().as_secs_f32());
        if let Ok(list) = std::env::var("TSE_COMPANIES") {
            let wanted: Vec<(String, String)> = std::fs::read_to_string(list)
                .unwrap()
                .lines()
                .filter_map(|l| l.trim().split_once('.').map(|(co, city)| (city.to_string(), co.to_string())))
                .collect();
            let have = wanted.iter().filter(|k| places.companies.contains_key(*k)).count();
            println!("save companies found: {have} of {}", wanted.len());
            let missing: Vec<_> = wanted.iter().filter(|k| !places.companies.contains_key(*k)).take(8).collect();
            println!("missing sample: {missing:?}");
        }
    }
}
