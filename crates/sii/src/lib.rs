//! Read and write SCS `.sii` files (ETS2 / ATS saves and profiles).
//!
//! Supported inputs: plain text (`SiiNunit`), binary (`BSII`), and either one encrypted (`ScsC`).
//! Edited files are written back as plain text, which the game accepts.

pub mod bsii;

use aes::cipher::{block_padding::NoPadding, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use std::io::{Read, Write};

/// Public AES-256 key the games use for encrypted `.sii` files.
const KEY: [u8; 32] = [
    0x2a, 0x5f, 0xcb, 0x17, 0x91, 0xd2, 0x2f, 0xb6, 0x02, 0x45, 0xb3, 0xd8, 0x36, 0x9e, 0xd0, 0xb2,
    0xc2, 0x73, 0x71, 0x56, 0x3f, 0xbf, 0x1f, 0x3c, 0x9e, 0xdf, 0x6b, 0x11, 0x82, 0x5a, 0x5d, 0x0a,
];
const SIG_ENCRYPTED: &[u8; 4] = b"ScsC";
const SIG_BINARY: &[u8; 4] = b"BSII";
const HEADER_LEN: usize = 56; // sig 4 + hmac 32 + iv 16 + size 4

pub type Result<T> = std::result::Result<T, String>;

fn escape(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'"' => o.push_str("\\\""),
            b'\\' => o.push_str("\\\\"),
            0x20..=0x7E => o.push(b as char),
            _ => o.push_str(&format!("\\x{b:02x}")),
        }
    }
    o
}

/// Always-quoted text form of a string (non-ASCII bytes become `\xNN`).
pub fn quote(s: &str) -> String {
    format!("\"{}\"", escape(s))
}

/// The game's output rule: plain letters, digits and underscore stay bare; anything else is quoted.
pub fn text_string(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        s.to_string()
    } else {
        quote(s)
    }
}

/// Inverse of [`quote`] / [`text_string`].
pub fn unquote(s: &str) -> String {
    let Some(inner) = s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else {
        return s.to_string();
    };
    let b = inner.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' || i + 1 >= b.len() {
            out.push(b[i]);
            i += 1;
            continue;
        }
        match b[i + 1] {
            b'x' if i + 4 <= b.len() && u8::from_str_radix(&inner[i + 2..i + 4], 16).is_ok() => {
                out.push(u8::from_str_radix(&inner[i + 2..i + 4], 16).unwrap());
                i += 4;
            }
            b'n' => { out.push(b'\n'); i += 2; }
            b'r' => { out.push(b'\r'); i += 2; }
            b't' => { out.push(b'\t'); i += 2; }
            c => { out.push(c); i += 2; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// One `class : name { key: value ... }` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Unit {
    pub class: String,
    pub name: String,
    /// Raw values in file order (quotes kept), so a save round-trips unchanged.
    pub props: Vec<(String, String)>,
}

impl Unit {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.props.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.get(key)?.parse().ok()
    }

    /// Replace the first `key`, or append it.
    pub fn set(&mut self, key: &str, value: impl ToString) {
        let v = value.to_string();
        match self.props.iter_mut().find(|(k, _)| k == key) {
            Some(p) => p.1 = v,
            None => self.props.push((key.to_string(), v)),
        }
    }

    /// Values of an array property: `key: N` then `key[0]: ..`.
    pub fn array(&self, key: &str) -> Vec<&str> {
        let pre = format!("{key}[");
        self.props.iter().filter(|(k, _)| k.starts_with(&pre)).map(|(_, v)| v.as_str()).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sii {
    /// Top-level lines outside units (e.g. `@include "x.sii"`).
    pub extras: Vec<String>,
    pub units: Vec<Unit>,
}

impl Sii {
    pub fn unit(&self, class: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.class == class)
    }
    pub fn unit_mut(&mut self, class: &str) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.class == class)
    }
    pub fn unit_by_name(&self, name: &str) -> Option<&Unit> {
        self.units.iter().find(|u| u.name == name)
    }

    /// Plain-text form the game accepts.
    pub fn to_text(&self) -> String {
        let mut s = String::from("SiiNunit\n{\n");
        for e in &self.extras {
            s.push_str(e);
            s.push('\n');
        }
        for u in &self.units {
            s.push_str(&format!("{} : {} {{\n", u.class, u.name));
            for (k, v) in &u.props {
                s.push_str(&format!(" {k}: {v}\n"));
            }
            s.push_str("}\n\n");
        }
        s.push_str("}\n");
        s
    }
}

/// Read any supported `.sii` file content.
pub fn read(bytes: &[u8]) -> Result<Sii> {
    match bytes.get(..4) {
        Some(sig) if sig == SIG_ENCRYPTED => from_plain(&decrypt_bytes(bytes)?),
        _ => from_plain(bytes),
    }
}

fn from_plain(bytes: &[u8]) -> Result<Sii> {
    if bytes.get(..4) == Some(SIG_BINARY) {
        return bsii::decode(bytes);
    }
    parse(std::str::from_utf8(bytes).map_err(|e| format!("not valid text: {e}"))?)
}

/// Like [`decrypt_bytes`], for files whose payload is text.
pub fn decrypt(bytes: &[u8]) -> Result<String> {
    String::from_utf8(decrypt_bytes(bytes)?).map_err(|e| format!("decrypted data is not text: {e}"))
}

/// Decrypt + inflate an `ScsC` file into its payload (text or binary).
pub fn decrypt_bytes(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() < HEADER_LEN || &bytes[..4] != SIG_ENCRYPTED {
        return Err("not an encrypted sii file".into());
    }
    let iv = &bytes[36..52];
    let size = u32::from_le_bytes(bytes[52..56].try_into().unwrap()) as usize;
    let mut data = bytes[HEADER_LEN..].to_vec();
    if data.len() % 16 != 0 {
        return Err("corrupt file: encrypted data is not block aligned".into());
    }
    cbc::Decryptor::<aes::Aes256>::new(&KEY.into(), iv.into())
        .decrypt_padded_mut::<NoPadding>(&mut data)
        .map_err(|e| format!("decrypt failed: {e}"))?;
    let mut out = Vec::with_capacity(size);
    ZlibDecoder::new(&data[..]).read_to_end(&mut out).map_err(|e| format!("inflate failed: {e}"))?;
    Ok(out)
}

/// Inverse of [`decrypt`] (used for tests; the game also accepts plain text).
pub fn encrypt(text: &str, iv: [u8; 16]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(text.as_bytes()).unwrap();
    let mut data = z.finish().unwrap();
    let size = data.len();
    let pad = (16 - size % 16) % 16;
    data.resize(size + pad, 0);
    let len = data.len();
    cbc::Encryptor::<aes::Aes256>::new(&KEY.into(), &iv.into())
        .encrypt_padded_mut::<NoPadding>(&mut data, len)
        .unwrap();
    let mut out = Vec::with_capacity(HEADER_LEN + len);
    out.extend_from_slice(SIG_ENCRYPTED);
    out.extend_from_slice(&[0u8; 32]); // hmac is not verified by the game
    out.extend_from_slice(&iv);
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// Parse plain `SiiNunit` text.
pub fn parse(text: &str) -> Result<Sii> {
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    if lines.find(|l| !l.is_empty()) != Some("SiiNunit") {
        return Err("missing SiiNunit header".into());
    }
    if lines.find(|l| !l.is_empty()) != Some("{") {
        return Err("missing opening brace".into());
    }
    let mut sii = Sii::default();
    let mut cur: Option<Unit> = None;
    for line in lines {
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        match cur.as_mut() {
            Some(u) if line == "}" => {
                sii.units.push(std::mem::replace(u, Unit { class: String::new(), name: String::new(), props: vec![] }));
                cur = None;
            }
            Some(u) => {
                let (k, v) = line.split_once(':').ok_or_else(|| format!("bad property line: {line}"))?;
                u.props.push((k.trim().to_string(), v.trim().to_string()));
            }
            None if line == "}" => break, // end of file
            None if line.ends_with('{') => {
                let head = line.trim_end_matches('{').trim();
                let (class, name) = head.split_once(':').ok_or_else(|| format!("bad unit header: {line}"))?;
                cur = Some(Unit { class: class.trim().into(), name: name.trim().into(), props: vec![] });
            }
            None => sii.extras.push(line.to_string()),
        }
    }
    if cur.is_some() {
        return Err("file ended inside a unit".into());
    }
    Ok(sii)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "SiiNunit\n{\n@include \"x.sii\"\neconomy : _nameless.1.2 {\n bank: _nameless.3\n experience_points: 1500\n truck_color: (0.1, 0.2, 0.3)\n visited_cities: 2\n visited_cities[0]: berlin\n visited_cities[1]: paris\n}\n\nbank : _nameless.3 {\n money_account: 250000\n}\n\n}\n";

    #[test]
    fn parse_and_edit() {
        let mut s = parse(SAMPLE).unwrap();
        assert_eq!(s.extras, vec!["@include \"x.sii\""]);
        assert_eq!(s.unit("economy").unwrap().get_i64("experience_points"), Some(1500));
        assert_eq!(s.unit("economy").unwrap().array("visited_cities"), vec!["berlin", "paris"]);
        s.unit_mut("bank").unwrap().set("money_account", 9_999_999);
        let again = parse(&s.to_text()).unwrap();
        assert_eq!(again, s);
        assert_eq!(again.unit_by_name("_nameless.3").unwrap().get_i64("money_account"), Some(9_999_999));
    }

    #[test]
    fn encrypted_roundtrip() {
        let enc = encrypt(SAMPLE, [7; 16]);
        assert_eq!(&enc[..4], b"ScsC");
        assert_eq!(decrypt(&enc).unwrap(), SAMPLE);
        assert_eq!(read(&enc).unwrap(), parse(SAMPLE).unwrap());
    }

    #[test]
    fn rejects_garbage() {
        assert!(read(b"nope").is_err());
        assert!(read(b"BSII....").is_err());
    }
}
