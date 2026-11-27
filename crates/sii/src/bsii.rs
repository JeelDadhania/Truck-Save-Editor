//! Binary SII ("BSII") reader. Produces the same model as the text parser,
//! with values rendered exactly as the game writes them in text form.
//!
//! Format notes come from the community's published observations of the format.

use crate::{text_string, Result, Sii, Unit};
use std::collections::HashMap;

struct Field {
    ty: u32,
    name: String,
    ordinals: HashMap<u32, String>,
}

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("binary save is truncated")?;
        let s = &self.b[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn string(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

const CHARS: &[u8; 37] = b"0123456789abcdefghijklmnopqrstuvwxyz_";

/// Identifier packed into a u64, base 38, first character in the lowest digit.
fn decode_token(v: u64) -> String {
    let mut n = v & 0x7FFF_FFFF_FFFF_FFFF;
    let mut s = String::new();
    while n > 0 {
        let i = (n % 38) as usize;
        n /= 38;
        if (1..=37).contains(&i) {
            s.push(CHARS[i - 1] as char);
        }
    }
    s
}

fn id(r: &mut Reader) -> Result<String> {
    let n = r.u8()?;
    if n == 0xFF {
        let hex = format!("{:x}", r.u64()?);
        let mut groups: Vec<&str> = vec![];
        let mut end = hex.len();
        while end > 0 {
            let start = end.saturating_sub(4);
            groups.push(&hex[start..end]);
            end = start;
        }
        groups.reverse();
        return Ok(format!("_nameless.{}", groups.join(".")));
    }
    if n == 0 {
        return Ok("null".into());
    }
    let parts: Result<Vec<String>> = (0..n).map(|_| Ok(decode_token(r.u64()?))).collect();
    Ok(parts?.join("."))
}

/// Floats print as integers when whole, else as `&` + hex bits (the game's own rule).
pub fn float_text(v: f32) -> String {
    if v.is_nan() || v.fract() != 0.0 || v.abs() >= 1e7 {
        format!("&{:08x}", v.to_bits())
    } else {
        format!("{}", v as i64)
    }
}

fn vec_text(v: &[f32]) -> String {
    format!("({})", v.iter().map(|x| float_text(*x)).collect::<Vec<_>>().join(", "))
}

fn floats(r: &mut Reader, n: usize) -> Result<Vec<f32>> {
    (0..n).map(|_| r.f32()).collect()
}

/// Position and orientation: `(x, y, z) (w; x, y, z)`. Version 2+ stores a hidden bias component.
fn placement(r: &mut Reader, version: u32) -> Result<String> {
    let v = if version >= 2 {
        let mut v = floats(r, 8)?;
        let t = v[3] as i32 as u32;
        v[0] += ((((t & 0xFFF) as i32) - 2048) << 9) as f32;
        v[2] += (((((t >> 12) & 0xFFF) as i32) - 2048) << 9) as f32;
        v.remove(3);
        v
    } else {
        floats(r, 7)?
    };
    let q: Vec<String> = v[4..].iter().map(|x| float_text(*x)).collect();
    Ok(format!("{} ({}; {})", vec_text(&v[..3]), float_text(v[3]), q.join(", ")))
}

/// Read one value; arrays are a count followed by that many values.
fn value(r: &mut Reader, f: &Field, version: u32) -> Result<Vec<String>> {
    let single = |r: &mut Reader, ty: u32| -> Result<String> {
        Ok(match ty {
            0x01 => text_string(&r.string()?),
            0x03 => {
                let s = decode_token(r.u64()?);
                if s.is_empty() { "\"\"".into() } else { s }
            }
            0x05 => float_text(r.f32()?),
            0x07 => vec_text(&floats(r, 2)?),
            0x09 => vec_text(&floats(r, 3)?),
            0x11 => format!("({})", (0..3).map(|_| r.u32().map(|v| (v as i32).to_string())).collect::<Result<Vec<_>>>()?.join(", ")),
            0x17 => {
                let v = floats(r, 4)?;
                format!("({}; {}, {}, {})", float_text(v[0]), float_text(v[1]), float_text(v[2]), float_text(v[3]))
            }
            0x19 => placement(r, version)?,
            0x25 | 0x2F => (r.u32()? as i32).to_string(),
            0x27 => r.u32()?.to_string(),
            0x29 => (r.u16()? as i16).to_string(),
            0x2B => r.u16()?.to_string(),
            0x31 => (r.u64()? as i64).to_string(),
            0x33 => r.u64()?.to_string(),
            0x35 => (r.u8()? != 0).to_string(),
            0x37 => {
                let k = r.u32()?;
                text_string(f.ordinals.get(&k).map(String::as_str).unwrap_or(""))
            }
            0x39 | 0x3B | 0x3D => id(r)?,
            _ => return Err(format!("unsupported value type 0x{:x} in field {}", ty, f.name)),
        })
    };
    // every array type is its scalar type + 1: a count, then that many scalars
    if !is_array(f.ty) {
        return Ok(vec![single(r, f.ty)?]);
    }
    let n = r.u32()? as usize;
    let mut v = vec![n.to_string()];
    for _ in 0..n {
        v.push(single(r, f.ty - 1)?);
    }
    Ok(v)
}

/// Is this field type an array?
fn is_array(ty: u32) -> bool {
    matches!(ty, 0x02 | 0x04 | 0x06 | 0x08 | 0x0A | 0x12 | 0x18 | 0x1A | 0x26 | 0x28 | 0x2A | 0x2C | 0x32 | 0x34 | 0x36 | 0x38 | 0x3A | 0x3C | 0x3E)
}

pub fn decode(bytes: &[u8]) -> Result<Sii> {
    let mut r = Reader { b: bytes, pos: 0 };
    if r.take(4)? != b"BSII" {
        return Err("not a binary sii file".into());
    }
    let version = r.u32()?;
    if !(1..=3).contains(&version) {
        return Err(format!("binary save format version {version} is not supported"));
    }
    let mut structs: HashMap<u32, (String, Vec<Field>)> = HashMap::new();
    let mut sii = Sii::default();
    loop {
        let t = r.u32()?;
        if t == 0 {
            if r.u8()? == 0 {
                break; // invalid structure block marks the end
            }
            let sid = r.u32()?;
            let name = r.string()?;
            let mut fields = vec![];
            loop {
                let ty = r.u32()?;
                if ty == 0 {
                    break;
                }
                let fname = r.string()?;
                let mut ordinals = HashMap::new();
                if ty == 0x38 {
                    return Err(format!("unsupported value type 0x38 in field {fname}"));
                }
                if ty == 0x37 {
                    for _ in 0..r.u32()? {
                        let k = r.u32()?;
                        ordinals.insert(k, r.string()?);
                    }
                }
                fields.push(Field { ty, name: fname, ordinals });
            }
            structs.insert(sid, (name, fields));
        } else {
            let (class, fields) = structs.get(&t).ok_or_else(|| format!("data block uses unknown structure {t}"))?;
            let mut unit = Unit { class: class.clone(), name: id(&mut r)?, props: vec![] };
            for f in fields {
                let v = value(&mut r, f, version)?;
                if is_array(f.ty) {
                    unit.props.push((f.name.clone(), v[0].clone()));
                    for (i, item) in v[1..].iter().enumerate() {
                        unit.props.push((format!("{}[{i}]", f.name), item.clone()));
                    }
                } else {
                    unit.props.push((f.name.clone(), v.into_iter().next().unwrap()));
                }
            }
            sii.units.push(unit);
        }
    }
    Ok(sii)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The worked example from the published format notes (version 2).
    const EXAMPLE: &str = "42 53 49 49 02 00 00 00 00 00 00 00 01 01 00 00 00 0F 00 00 00 66 69 72 73 74 5F 73 74 72 75 63 74 75 72 65 25 00 00 00 0B 00 00 00 69 6E 74 33 32 5F 66 69 65 6C 64 36 00 00 00 14 00 00 00 62 79 74 65 62 6F 6F 6C 5F 61 72 72 61 79 5F 66 69 65 6C 64 34 00 00 00 18 00 00 00 65 6D 70 74 79 5F 75 69 6E 74 36 34 5F 61 72 72 61 79 5F 66 69 65 6C 64 00 00 00 00 00 00 00 00 01 02 00 00 00 04 00 00 00 6C 61 73 74 05 00 00 00 0C 00 00 00 73 69 6E 67 6C 65 5F 66 69 65 6C 64 00 00 00 00 01 00 00 00 FF 01 02 03 04 05 06 07 08 FF FF FF FF 03 00 00 00 00 01 00 00 00 00 00 02 00 00 00 FF F8 F9 FA FB FC FD FE FF 00 00 80 3F 00 00 00 00 00";

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    #[test]
    fn spec_example() {
        let s = decode(&hex(EXAMPLE)).unwrap();
        assert_eq!(s.units.len(), 2);
        let a = &s.units[0];
        assert_eq!((a.class.as_str(), a.name.as_str()), ("first_structure", "_nameless.807.0605.0403.0201"));
        assert_eq!(a.get("int32_field"), Some("-1"));
        assert_eq!(a.array("bytebool_array_field"), vec!["false", "true", "false"]);
        assert_eq!(a.get("empty_uint64_array_field"), Some("0"));
        let b = &s.units[1];
        assert_eq!((b.class.as_str(), b.name.as_str(), b.get("single_field")), ("last", "_nameless.fffe.fdfc.fbfa.f9f8", Some("1")));
    }

    #[test]
    fn tokens_and_floats() {
        assert_eq!(decode_token(0), "");
        // "abc": a=11, b=12, c=13 -> 11 + 12*38 + 13*38^2
        assert_eq!(decode_token(11 + 12 * 38 + 13 * 38 * 38), "abc");
        assert_eq!(float_text(1.0), "1");
        assert_eq!(float_text(0.5), "&3f000000");
        assert_eq!(float_text(-3.0), "-3");
    }

    #[test]
    fn truncated_is_an_error_not_a_panic() {
        let full = hex(EXAMPLE);
        for cut in [5, 20, 60, full.len() - 3] {
            assert!(decode(&full[..cut]).is_err());
        }
    }

    /// Runs only when TSE_REAL_SAVE points at a decrypted-or-encrypted game.sii.
    #[test]
    fn real_save_if_provided() {
        let Ok(p) = std::env::var("TSE_REAL_SAVE") else { return };
        let s = crate::read(&std::fs::read(p).unwrap()).unwrap();
        assert!(s.unit("economy").is_some());
        assert!(s.unit("bank").is_some());
    }
}
