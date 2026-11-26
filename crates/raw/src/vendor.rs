// Modified for the Lightcorf fork (2026); original licence retained. See docs/fork-license-audit.md.
//! Fork-retained Olympus / OM System ORF decoder (`orf` / `orfc`) and its small shared helpers.

pub mod orf;
mod orfc;

use craft_tiff::image::{ImageInfo, chunk_bytes};
use craft_tiff::{ByteOrder, Tiff};

use crate::{Cfa, MAX_SAMPLES, RawData, RawError, Result};

/// Exif `CFAPattern` tag (`0xa302`).
pub(crate) const EXIF_CFA_PATTERN: u16 = 0xa302;

/// Construct a standard 2×2 Bayer `Cfa` from its 4-letter name.
pub(crate) fn bayer_static(name: &'static str) -> Cfa {
    Cfa::bayer(name).unwrap_or(Cfa { width: 2, height: 2, origin_x: 0, origin_y: 0, pattern: vec![0, 1, 1, 2] })
}

/// MSB-first bit reader for compressed ORF streams.
pub(crate) struct Bits<'a> {
    src: &'a [u8],
    pos: usize,
    acc: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    pub fn new(src: &'a [u8]) -> Self {
        Bits { src, pos: 0, acc: 0, n: 0 }
    }
    #[inline]
    fn fill(&mut self) {
        while self.n <= 56 {
            let b = self.src.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.acc |= (b as u64) << (56 - self.n);
            self.n += 8;
        }
    }
    #[inline]
    pub fn peek(&mut self, k: u32) -> u32 {
        if self.n < k {
            self.fill();
        }
        (self.acc >> (64 - k)) as u32
    }
    #[inline]
    pub fn skip(&mut self, k: u32) {
        self.acc <<= k;
        self.n -= k;
    }
    #[inline]
    pub fn get(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        let v = self.peek(k);
        self.skip(k);
        v
    }
    pub fn consumed_bits(&self) -> usize {
        self.pos * 8 - self.n as usize
    }
}

/// Bayer `Cfa` from the Exif `CFAPattern` tag (`0xa302`).
pub(crate) fn cfa_from_exif(tiff: &Tiff) -> Option<Cfa> {
    let &[c0, c1, r0, r1, s0, s1, s2, s3] = tiff.exif()?.bytes(EXIF_CFA_PATTERN)? else { return None };
    let two = |a: u8, b: u8| matches!((a, b), (2, 0) | (0, 2));
    let name = match [s0, s1, s2, s3] {
        [0, 1, 1, 2] => "RGGB",
        [2, 1, 1, 0] => "BGGR",
        [1, 0, 2, 1] => "GRBG",
        [1, 2, 0, 1] => "GBRG",
        _ => return None,
    };
    (two(c0, c1) && two(r0, r1)).then(|| bayer_static(name))
}

/// White level estimate: the saturation plateau if a noticeable number of samples sit at the maximum value,
/// otherwise the full `bits` range.
pub(crate) fn white_from_data(data: &[u16], bits: u32) -> f32 {
    let full_level = (1u32 << bits.clamp(1, 16)) - 1;
    let full = full_level as f32;
    let step = (data.len() / 2_000_000).max(1);
    let mut hist = vec![0usize; full_level as usize + 1];
    for &v in data.iter().step_by(step) {
        if let Some(h) = hist.get_mut(v as usize) {
            *h += 1;
        }
    }
    let min_plateau = (data.len() / 20_000).max(16);
    let strays = min_plateau / 2;
    let mut above = 0usize;
    let Some(mx) = hist.iter().enumerate().rev().find_map(|(v, &n)| {
        above += n * step;
        (above > strays).then_some(v as u32)
    }) else {
        return full;
    };
    let band = (mx / 256).max(1);
    let near = mx.saturating_sub(band);
    let below = near.saturating_sub(band);
    let count = |from: u32, to: u32| hist.get(from as usize..to as usize).map_or(0, |h| h.iter().sum::<usize>());
    let top = count(near, full_level + 1);
    let under = count(below, near);
    if mx as f32 > full * 0.5 && top * step >= min_plateau && top >= 4 * under + 4 { near as f32 } else { full }
}

/// Unpack `out.len()` MSB-first packed samples of `bits` (1..=16) from `src` (TIFF bit order).
pub(crate) fn unpack_msb(src: &[u8], bits: u32, out: &mut [u16]) {
    debug_assert!((1..=16).contains(&bits));
    let mut acc: u64 = 0;
    let mut nacc: u32 = 0;
    let mut it = src.iter();
    let mask = (1u64 << bits) - 1;
    for o in out.iter_mut() {
        while nacc < bits {
            acc = (acc << 8) | *it.next().unwrap_or(&0) as u64;
            nacc += 8;
        }
        *o = ((acc >> (nacc - bits)) & mask) as u16;
        nacc -= bits;
    }
}

/// Read an uncompressed 16-bit-word TIFF image (strips or tiles) into `RawData::U16`.
pub(crate) fn read_word16(data: &[u8], info: &ImageInfo, order: ByteOrder) -> Result<RawData> {
    let (w, h) = (info.width as usize, info.height as usize);
    let cpp = info.samples_per_pixel as usize;
    if info.compression != 1 || info.sample_format == 3 || cpp == 0 || info.planar == 2 {
        return Err(RawError::Unsupported("unsupported ORF 16-bit layout".into()));
    }
    let total = w.checked_mul(h).and_then(|v| v.checked_mul(cpp)).ok_or(RawError::Limit("image too large"))?;
    if total == 0 || total > MAX_SAMPLES {
        return Err(RawError::Limit("image too large"));
    }
    let chunks = info.chunks(data.len() as u64);
    let (across, down) = info.grid();
    let expected = (across as usize).saturating_mul(down as usize);
    if chunks.is_empty() || chunks.len() < expected {
        return Err(RawError::Corrupt(format!("{} image data chunks, expected {expected}", chunks.len())));
    }
    let mut out = vec![0u16; total];
    for c in &chunks {
        let Some(src) = chunk_bytes(data, c) else {
            return Err(RawError::Corrupt("ORF strip outside file".into()));
        };
        let cw = c.width as usize;
        let ch = c.height as usize;
        let row_bytes = cw.checked_mul(cpp).and_then(|v| v.checked_mul(2)).ok_or(RawError::Limit("row too wide"))?;
        let copy_w = cw.min(w.saturating_sub(c.x as usize)).saturating_mul(cpp);
        let copy_h = ch.min(h.saturating_sub(c.y as usize));
        for ry in 0..copy_h {
            let src_start = ry.saturating_mul(row_bytes);
            let Some(row_src) = src.get(src_start..src_start.saturating_add(copy_w * 2)) else {
                break;
            };
            let dst_start = ((c.y as usize + ry) * w + c.x as usize) * cpp;
            let Some(dst_row) = out.get_mut(dst_start..dst_start + copy_w) else {
                break;
            };
            for (o, pair) in dst_row.iter_mut().zip(row_src.chunks_exact(2)) {
                *o = order.u16([pair[0], pair[1]]);
            }
        }
    }
    Ok(RawData::U16(out))
}

#[cfg(test)]
pub(crate) mod tests {
    use craft_tiff::{Tiff, tags as t};

    pub(super) fn huge_strip_counts(mut file: Vec<u8>) -> Vec<u8> {
        let tiff = Tiff::parse(&file).unwrap();
        let o = tiff.order;
        let ifd = tiff.all_ifds().into_iter().find(|i| i.contains(t::STRIP_OFFSETS)).unwrap();
        let (base, rows, offset) = (ifd.offset as usize, ifd.u32(t::IMAGE_LENGTH).unwrap(), ifd.u32(t::STRIP_OFFSETS).unwrap());
        assert!(rows >= 2);
        let at = file.len() as u32;
        let mut tail = Vec::new();
        o.put_u32(&mut tail, offset);
        o.put_u32(&mut tail, offset);
        o.put_u64(&mut tail, u64::MAX);
        o.put_u64(&mut tail, 1);
        for i in 0..usize::from(o.read_u16(&file, base).unwrap()) {
            let e = base + 2 + 12 * i;
            let (ty, count, value) = match o.read_u16(&file, e).unwrap() {
                t::STRIP_OFFSETS => (4u16, 2u32, at),
                t::ROWS_PER_STRIP => (4, 1, rows.div_ceil(2)),
                t::STRIP_BYTE_COUNTS => (16, 2, at + 8),
                _ => continue,
            };
            let mut entry = Vec::new();
            o.put_u16(&mut entry, ty);
            o.put_u32(&mut entry, count);
            o.put_u32(&mut entry, value);
            file[e + 2..e + 12].copy_from_slice(&entry);
        }
        file.extend_from_slice(&tail);
        file
    }
}
