//! Pictures stored in the game's archives (logos and icons), turned into PNG.
//!
//! In a version 2 archive a `.tobj` entry carries the picture's size and pixel format in the
//! archive's tables, and its data is a GDeflate tile stream: an 8-byte header (ids 0x04 0xFB,
//! the tile count, the size of the last tile), one offset per tile (the first slot holds the size
//! of the last compressed tile), then the tiles, each unpacking to 64 KiB. The unpacked data is
//! laid out for the graphics card: rows padded to 256 bytes, largest picture first.

use crate::Result;

/// Size and Direct3D pixel format of a stored picture.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub format: u32,
}

impl Info {
    /// From the 8-byte description in the archive tables.
    pub fn parse(b: &[u8]) -> Option<Info> {
        let width = u32::from(u16::from_le_bytes([*b.first()?, *b.get(1)?])) + 1;
        let height = u32::from(u16::from_le_bytes([*b.get(2)?, *b.get(3)?])) + 1;
        let format = u32::from(*b.get(5)?) << 4 | u32::from(*b.get(4)? >> 4);
        Some(Info { width, height, format })
    }
}

const TILE: usize = 64 * 1024;

/// Unpack a GDeflate tile stream.
pub(crate) fn inflate_tiles(data: &[u8]) -> Result<Vec<u8>> {
    let bad = || "the picture data is damaged".to_string();
    let head = data.get(..8).ok_or_else(bad)?;
    if head[0] != 0x04 || head[1] != 0xFB {
        return Err("unknown picture packing".into());
    }
    let count = usize::from(u16::from_le_bytes([head[2], head[3]]));
    let bits = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
    let last_size = ((bits >> 2) & 0x3_FFFF) as usize;
    if count == 0 || count > 1024 {
        return Err(bad());
    }
    let offset = |i: usize| -> Result<usize> {
        let at = 8 + i * 4;
        Ok(u32::from_le_bytes(data.get(at..at + 4).and_then(|s| s.try_into().ok()).ok_or_else(bad)?) as usize)
    };
    let start = 8 + count * 4;
    let mut packed = Vec::new();
    let mut tiles = Vec::with_capacity(count);
    for i in 0..count {
        let from = if i == 0 { 0 } else { offset(i)? };
        let size = if i + 1 < count { offset(i + 1)?.checked_sub(from).ok_or_else(bad)? } else { offset(0)? };
        packed.extend_from_slice(data.get(start + from..start + from + size).ok_or_else(bad)?);
        let unpacked = if i + 1 == count && last_size != 0 { last_size } else { TILE };
        tiles.push(gdeflate::Tile { compressed_size: size as u32, uncompressed_size: unpacked as u32 });
    }
    let mut unpacker = gdeflate::Decompressor::new().map_err(|e| format!("{e:?}"))?;
    unpacker
        .decompress(gdeflate::CompressionResult::new(&packed, &tiles, TILE as u32))
        .map_err(|e| format!("could not unpack the picture: {e:?}"))
}

/// The largest picture in `data` as a PNG.
pub fn to_png(info: Info, data: &[u8]) -> Result<Vec<u8>> {
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > 2048 || h > 2048 {
        return Err("unexpected picture size".into());
    }
    // (pixels per block side, bytes per block)
    let (side, bytes) = match info.format {
        71 | 72 => (4, 8),
        74 | 75 | 77 | 78 | 98 | 99 => (4, 16),
        87 | 88 | 91 | 93 => (1, 4),
        61 => (1, 1),
        other => return Err(format!("pixel format {other} is not supported")),
    };
    let (cols, rows) = (w.div_ceil(side), h.div_ceil(side));
    let tight = cols * bytes;
    let pitch = tight.div_ceil(256) * 256;
    let mut first = Vec::with_capacity(tight * rows);
    for row in 0..rows {
        first.extend_from_slice(data.get(row * pitch..row * pitch + tight).ok_or("the picture is shorter than expected")?);
    }
    // everything ends up as 0xAARRGGBB words
    let mut pixels = vec![0u32; w * h];
    let done = match info.format {
        71 | 72 => texture2ddecoder::decode_bc1(&first, w, h, &mut pixels),
        74 | 75 | 77 | 78 => texture2ddecoder::decode_bc3(&first, w, h, &mut pixels),
        98 | 99 => texture2ddecoder::decode_bc7(&first, w, h, &mut pixels),
        // one channel: the shape of a logo as a distance field (its edge sits at half). Drawn dark
        61 => {
            for (p, v) in pixels.iter_mut().zip(&first) {
                let alpha = ((i32::from(*v) - 116) * 255 / 24).clamp(0, 255) as u32;
                *p = alpha << 24 | 0x001A_1B23;
            }
            Ok(())
        }
        _ => {
            for (p, b) in pixels.iter_mut().zip(first.chunks_exact(4)) {
                *p = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            }
            Ok(())
        }
    };
    done.map_err(|e| e.to_string())?;
    // logos sit unevenly inside their textures: cut the empty edges so they can be centred
    let (pixels, w, h) = trim(pixels, w, h);
    let rgba: Vec<u8> = pixels.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Keep only the box that holds visible pixels (0xAARRGGBB). A fully empty picture stays as it is.
fn trim(pixels: Vec<u32>, w: usize, h: usize) -> (Vec<u32>, usize, usize) {
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (i, p) in pixels.iter().enumerate() {
        if p >> 24 > 8 {
            let (x, y) = (i % w, i / w);
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1));
        }
    }
    if right == 0 {
        return (pixels, w, h);
    }
    let kept = (top..bottom).flat_map(|y| pixels[y * w + left..y * w + right].to_vec()).collect();
    (kept, right - left, bottom - top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_edges_are_cut() {
        let mut px = vec![0u32; 12];
        px[5] = 0xFF00_0000;
        px[6] = 0xFF00_0001;
        assert_eq!(trim(px, 4, 3), (vec![0xFF00_0000, 0xFF00_0001], 2, 1));
        assert_eq!(trim(vec![0; 4], 2, 2).1, 2);
    }

    #[test]
    fn reads_the_description_and_encodes_a_small_picture() {
        // 4x4, format 87 (BGRA), described as the archive does
        let info = Info::parse(&[3, 0, 3, 0, 0x70, 0x05, 0, 0]).unwrap();
        assert_eq!((info.width, info.height, info.format), (4, 4, 87));
        let mut data = vec![0u8; 256 * 4];
        data[0..4].copy_from_slice(&[10, 20, 30, 255]);
        let png = to_png(info, &data).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }
}
