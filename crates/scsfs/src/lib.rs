//! Read-only access to the files inside the game's own `.scs` archives (version 2, game 1.50+).
//!
//! An archive starts with a small header that points at two zlib-compressed tables near its end:
//! one row per file or folder (found by a hash of its path), and a list of 32-bit words that
//! says where each file's bytes are and how they are packed. Nothing is read until asked for.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub mod image;
pub mod map;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug)]
struct Slot {
    folder: bool,
    at: u64,
    packed: usize,
    size: usize,
    /// 0 stored as is, 0x10 zlib; others are not needed for map and definition files
    method: u8,
    /// set for pictures
    image: Option<image::Info>,
}

pub struct Archive {
    file: File,
    slots: HashMap<u64, Slot>,
}

/// The names inside one folder.
#[derive(Debug, Default, PartialEq)]
pub struct Folder {
    pub folders: Vec<String>,
    pub files: Vec<String>,
}

fn bytes<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N]> {
    data.get(at..at + N).and_then(|s| s.try_into().ok()).ok_or_else(|| "the archive is damaged".into())
}
fn u16_at(d: &[u8], at: usize) -> Result<u16> {
    bytes(d, at).map(u16::from_le_bytes)
}
fn u32_at(d: &[u8], at: usize) -> Result<u32> {
    bytes(d, at).map(u32::from_le_bytes)
}
fn u64_at(d: &[u8], at: usize) -> Result<u64> {
    bytes(d, at).map(u64::from_le_bytes)
}

/// Paths are looked up without a leading slash.
fn key(path: &str) -> u64 {
    cityhash_102_rs::city_hash_64(path.trim_matches('/').as_bytes())
}

fn inflate(packed: &[u8], size_hint: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(size_hint);
    flate2::read::ZlibDecoder::new(packed).read_to_end(&mut out).map_err(|e| format!("could not unpack: {e}"))?;
    Ok(out)
}

fn read_span(file: &mut File, at: u64, len: usize) -> Result<Vec<u8>> {
    if len > 512 * 1024 * 1024 {
        return Err("the archive is damaged (part too large)".into());
    }
    let mut buf = vec![0u8; len];
    file.seek(SeekFrom::Start(at)).and_then(|_| file.read_exact(&mut buf)).map_err(|e| format!("read failed: {e}"))?;
    Ok(buf)
}

impl Archive {
    pub fn open(path: impl AsRef<Path>) -> Result<Archive> {
        let mut file = File::open(path.as_ref()).map_err(|e| format!("cannot open {}: {e}", path.as_ref().display()))?;
        let head = read_span(&mut file, 0, 0x2C)?;
        if &head[0..4] != b"SCS#" || &head[8..12] != b"CITY" {
            return Err("not a game archive".into());
        }
        let version = u16_at(&head, 4)?;
        if version != 2 {
            return Err(format!("archive version {version} is not supported"));
        }
        let rows = u32_at(&head, 0x0C)? as usize;
        let rows_packed = u32_at(&head, 0x10)? as usize;
        let words_packed = u32_at(&head, 0x18)? as usize;
        let rows_at = u64_at(&head, 0x1C)?;
        let words_at = u64_at(&head, 0x24)?;
        let table = inflate(&read_span(&mut file, rows_at, rows_packed)?, rows * 16)?;
        let words = inflate(&read_span(&mut file, words_at, words_packed)?, 0)?;

        let mut slots = HashMap::with_capacity(rows);
        for row in 0..rows {
            let r = row * 16;
            let hash = u64_at(&table, r)?;
            let first = u32_at(&table, r + 8)? as usize;
            let count = u16_at(&table, r + 12)? as usize;
            let folder = u16_at(&table, r + 14)? & 1 != 0;
            // each word: kind in the top byte, position (in 4-byte steps) in the rest;
            // the kind with the high bit set describes where the bytes are
            let mut picture = None;
            for i in first..first + count {
                let word = u32_at(&words, i * 4)?;
                if word >> 31 == 0 {
                    // kind 1 describes a picture
                    if word >> 24 == 1 {
                        let p = (word & 0x00FF_FFFF) as usize * 4;
                        picture = words.get(p..p + 8).and_then(image::Info::parse);
                    }
                    continue;
                }
                let p = (word & 0x00FF_FFFF) as usize * 4;
                let packed_word = u32_at(&words, p)?;
                slots.insert(
                    hash,
                    Slot {
                        folder,
                        packed: (packed_word & 0x00FF_FFFF) as usize,
                        method: (packed_word >> 24) as u8 & 0xF0,
                        size: (u32_at(&words, p + 4)? & 0x00FF_FFFF) as usize,
                        at: u64::from(u32_at(&words, p + 12)?) * 16,
                        image: None,
                    },
                );
            }
            if let (Some(slot), Some(info)) = (slots.get_mut(&hash), picture) {
                slot.image = Some(info);
            }
        }
        Ok(Archive { file, slots })
    }

    pub fn has(&self, path: &str) -> bool {
        self.slots.contains_key(&key(path))
    }

    fn load(&mut self, slot: Slot) -> Result<Vec<u8>> {
        let packed = read_span(&mut self.file, slot.at, slot.packed)?;
        match slot.method {
            0 => Ok(packed),
            0x10 => inflate(&packed, slot.size),
            0x30 => image::inflate_tiles(&packed),
            other => Err(format!("packing method {other:#x} is not supported")),
        }
    }

    /// A file's contents; `None` when the archive has no such file.
    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        match self.slots.get(&key(path)).copied() {
            Some(s) if !s.folder => self.load(s).map(Some),
            _ => Ok(None),
        }
    }

    /// A picture (`.tobj` path) as PNG; `None` when the archive has no such picture.
    pub fn picture(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        let Some(slot) = self.slots.get(&key(path)).copied() else { return Ok(None) };
        let Some(info) = slot.image else { return Ok(None) };
        let data = self.load(slot)?;
        image::to_png(info, &data).map(Some)
    }

    /// The names inside a folder; `None` when the archive has no such folder.
    pub fn list(&mut self, path: &str) -> Result<Option<Folder>> {
        match self.slots.get(&key(path)).copied() {
            Some(s) if s.folder => parse_folder(&self.load(s)?).map(Some),
            _ => Ok(None),
        }
    }
}

/// A folder listing: how many names, one length byte per name, then the names. A name that
/// starts with "/" is a folder.
fn parse_folder(data: &[u8]) -> Result<Folder> {
    let count = u32_at(data, 0)? as usize;
    let lengths = data.get(4..4 + count).ok_or("damaged folder listing")?;
    let mut at = 4 + count;
    let mut out = Folder::default();
    for &len in lengths {
        let name = data.get(at..at + len as usize).ok_or("damaged folder listing")?;
        at += len as usize;
        let name = String::from_utf8_lossy(name);
        match name.strip_prefix('/') {
            Some(folder) => out.folders.push(folder.to_string()),
            None => out.files.push(name.into_owned()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn pack(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    #[test]
    fn reads_a_small_archive_built_by_hand() {
        // one stored file at offset 64, one folder listing (zlib) at offset 80
        let file_data = b"hello";
        let mut listing = 2u32.to_le_bytes().to_vec();
        listing.extend([5, 4]);
        listing.extend(b"a.txt/sub");
        let listing_packed = pack(&listing);
        let mut words: Vec<u32> = vec![0x8000_0002, 0x8000_0006]; // two descriptors, then two data parts
        words.extend([file_data.len() as u32, file_data.len() as u32, 0, 4]); // at 64 / 16
        words.extend([listing_packed.len() as u32 | 0x1000_0000, listing.len() as u32, 0, 5]); // at 80 / 16
        let words: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut rows = Vec::new();
        for (name, first, flags) in [("a.txt", 0u32, 0u16), ("", 1, 1)] {
            rows.extend(key(name).to_le_bytes());
            rows.extend(first.to_le_bytes());
            rows.extend(1u16.to_le_bytes());
            rows.extend(flags.to_le_bytes());
        }
        let (rows, words) = (pack(&rows), pack(&words));
        let rows_at = 80 + listing_packed.len() as u64;
        let words_at = rows_at + rows.len() as u64;
        let mut out = b"SCS#".to_vec();
        out.extend(2u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(b"CITY");
        out.extend(2u32.to_le_bytes());
        out.extend((rows.len() as u32).to_le_bytes());
        out.extend(0u32.to_le_bytes());
        out.extend((words.len() as u32).to_le_bytes());
        out.extend(rows_at.to_le_bytes());
        out.extend(words_at.to_le_bytes());
        out.resize(64, 0);
        out.extend(file_data);
        out.resize(80, 0);
        out.extend(&listing_packed);
        out.extend(&rows);
        out.extend(&words);
        let path = std::env::temp_dir().join(format!("scsfs-test-{}.scs", std::process::id()));
        std::fs::write(&path, out).unwrap();
        let mut a = Archive::open(&path).unwrap();
        assert_eq!(a.read("/a.txt").unwrap().unwrap(), file_data);
        assert_eq!(a.read("missing").unwrap(), None);
        assert_eq!(a.list("").unwrap().unwrap(), Folder { folders: vec!["sub".into()], files: vec!["a.txt".into()] });
        let _ = std::fs::remove_file(path);
    }

    /// Names of every length must hash without crashing (checked arithmetic once did).
    #[test]
    fn names_of_any_length_hash() {
        let mut seen = std::collections::HashSet::new();
        for n in 0..400 {
            let name: String = "material_ui_company_small_zzz_".chars().cycle().take(n).collect();
            seen.insert(key(&name));
        }
        assert!(seen.len() > 390);
    }

    /// Runs only when TSE_GAME_DIR points at an installed game.
    #[test]
    fn real_game_if_provided() {
        let Ok(dir) = std::env::var("TSE_GAME_DIR") else { return };
        let mut def = Archive::open(Path::new(&dir).join("def.scs")).unwrap();
        let root = def.list("def").unwrap().expect("def folder");
        println!("def: {} folders, {} files", root.folders.len(), root.files.len());
        assert!(root.folders.iter().any(|f| f == "company") && root.folders.iter().any(|f| f == "city"));
        let mut map = Archive::open(Path::new(&dir).join("base_map.scs")).unwrap();
        let top = map.list("map").unwrap().expect("map folder");
        println!("map folders: {:?}, files: {:?}", top.folders, top.files);
        let sectors = map.list("map/europe").unwrap().expect("map/europe");
        let base: Vec<_> = sectors.files.iter().filter(|f| f.ends_with(".base")).collect();
        println!("europe sectors: {} (first {:?})", base.len(), base.first());
        let first = map.read(&format!("map/europe/{}", base[0])).unwrap().unwrap();
        println!("first sector: {} bytes, version {}", first.len(), u32::from_le_bytes(first[0..4].try_into().unwrap()));
    }
}
