use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::Path,
};

pub const MAX_PNG: usize = 8 * 1024 * 1024;
pub const ALLOWED: [(u32, u32); 2] = [(1200, 630), (1080, 1080)];

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

struct Bits<'a> {
    data: &'a [u8],
    byte: usize,
    bits: u32,
    left: u8,
}
impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte: 0,
            bits: 0,
            left: 0,
        }
    }
    fn bit(&mut self) -> Result<u32, &'static str> {
        if self.left == 0 {
            if self.byte >= self.data.len() {
                return Err("PNG compression stream is truncated");
            }
            self.bits = self.data[self.byte] as u32;
            self.byte += 1;
            self.left = 8;
        }
        let v = self.bits & 1;
        self.bits >>= 1;
        self.left -= 1;
        Ok(v)
    }
    fn int(&mut self, n: u8) -> Result<u32, &'static str> {
        let mut v = 0u32;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Ok(v)
    }
    fn align(&mut self) -> Result<(), &'static str> {
        self.bits = 0;
        self.left = 0;
        Ok(())
    }
    fn byte(&mut self) -> Result<u8, &'static str> {
        if self.left != 0 {
            return Err("PNG compression stream is misaligned");
        }
        if self.byte >= self.data.len() {
            return Err("PNG compression stream is truncated");
        }
        let b = self.data[self.byte];
        self.byte += 1;
        Ok(b)
    }
    fn bytes(&mut self, n: usize, out: &mut Vec<u8>) -> Result<(), &'static str> {
        if self.left != 0 || self.byte + n > self.data.len() {
            return Err("PNG compression stream is truncated");
        }
        out.extend_from_slice(&self.data[self.byte..self.byte + n]);
        self.byte += n;
        Ok(())
    }
}

struct Huff {
    counts: [u16; 16],
    symbols: Vec<u16>,
    max: u8,
}
impl Huff {
    fn build(lengths: &[u8]) -> Result<Self, &'static str> {
        let mut counts = [0u16; 16];
        let mut max = 0u8;
        for &l in lengths {
            if l > 15 {
                return Err("Invalid PNG Huffman table");
            }
            if l > 0 {
                counts[l as usize] += 1;
                max = max.max(l);
            }
        }
        let mut left = 1i32;
        for &count in counts.iter().skip(1) {
            left <<= 1;
            left -= count as i32;
            if left < 0 {
                return Err("Oversubscribed PNG Huffman table");
            }
        }
        if max == 0 {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
                max: 0,
            });
        }
        let mut offsets = [0usize; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + counts[len] as usize;
        }
        let mut symbols = vec![0u16; lengths.iter().filter(|&&l| l > 0).count()];
        let mut cursor = offsets;
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                symbols[cursor[len as usize]] = sym as u16;
                cursor[len as usize] += 1;
            }
        }
        Ok(Self {
            counts,
            symbols,
            max,
        })
    }
    fn decode(&self, bits: &mut Bits) -> Result<u16, &'static str> {
        let mut code = 0u32;
        let mut first = 0u32;
        let mut index = 0usize;
        for len in 1..=self.max as usize {
            code = (code << 1) | bits.bit()?;
            let count = self.counts[len] as u32;
            if code >= first && code < first + count {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first = (first + count) << 1;
        }
        Err("Invalid PNG Huffman code")
    }
}

fn inflate_zlib(data: &[u8], expected: usize) -> Result<Vec<u8>, &'static str> {
    if data.len() < 6 {
        return Err("PNG compression data is too short");
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0f != 8 || cmf >> 4 > 7 || !((cmf as u16) << 8 | flg as u16).is_multiple_of(31) {
        return Err("Unsupported PNG compression header");
    }
    if flg & 0x20 != 0 {
        return Err("Unsupported PNG preset dictionary");
    }
    let mut bits = Bits::new(&data[2..]);
    let mut out = Vec::with_capacity(expected.min(4 << 20));
    let mut final_block = false;
    while !final_block {
        final_block = bits.bit()? != 0;
        let kind = bits.int(2)?;
        match kind {
            0 => {
                bits.align()?;
                let len = bits.byte()? as u16 | ((bits.byte()? as u16) << 8);
                let nlen = bits.byte()? as u16 | ((bits.byte()? as u16) << 8);
                if len != !nlen {
                    return Err("Invalid stored PNG block length");
                }
                if out.len() + len as usize > expected {
                    return Err("PNG decoded data exceeds expected size");
                }
                bits.bytes(len as usize, &mut out)?;
            }
            1 | 2 => {
                let (lit, dist) = if kind == 1 {
                    let lit = vec![8u8; 144]
                        .into_iter()
                        .chain(vec![9u8; 112])
                        .chain(vec![7u8; 24])
                        .chain(vec![8u8; 8])
                        .collect::<Vec<u8>>();
                    (Huff::build(&lit)?, Huff::build(&[5u8; 32])?)
                } else {
                    let hlit = bits.int(5)? as usize + 257;
                    let hdist = bits.int(5)? as usize + 1;
                    let hclen = bits.int(4)? as usize + 4;
                    if hlit > 286 || hdist > 30 {
                        return Err("Invalid dynamic PNG block header");
                    }
                    let order = [
                        16usize, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut cl = [0u8; 19];
                    for i in 0..hclen {
                        cl[order[i]] = bits.int(3)? as u8;
                    }
                    let clh = Huff::build(&cl)?;
                    let mut lengths = Vec::with_capacity(hlit + hdist);
                    while lengths.len() < hlit + hdist {
                        let sym = clh.decode(&mut bits)?;
                        match sym {
                            0..=15 => lengths.push(sym as u8),
                            16 => {
                                let Some(&prev) = lengths.last() else {
                                    return Err("Invalid PNG repeat code");
                                };
                                let n = bits.int(2)? as usize + 3;
                                if lengths.len() + n > hlit + hdist {
                                    return Err("PNG code lengths overflow");
                                }
                                lengths.extend(std::iter::repeat_n(prev, n));
                            }
                            17 => {
                                let n = bits.int(3)? as usize + 3;
                                if lengths.len() + n > hlit + hdist {
                                    return Err("PNG code lengths overflow");
                                }
                                lengths.extend(std::iter::repeat_n(0, n));
                            }
                            18 => {
                                let n = bits.int(7)? as usize + 11;
                                if lengths.len() + n > hlit + hdist {
                                    return Err("PNG code lengths overflow");
                                }
                                lengths.extend(std::iter::repeat_n(0, n));
                            }
                            _ => return Err("Invalid PNG code length symbol"),
                        }
                    }
                    let dist_lengths = lengths[hlit..].to_vec();
                    lengths.truncate(hlit);
                    (Huff::build(&lengths)?, Huff::build(&dist_lengths)?)
                };
                let len_base = [
                    3u16, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67,
                    83, 99, 115, 131, 163, 195, 227, 258,
                ];
                let len_extra = [
                    0u8, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5,
                    5, 5, 0,
                ];
                let dist_base = [
                    1u16, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513,
                    769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
                ];
                let dist_extra = [
                    0u8, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11,
                    11, 12, 12, 13, 13,
                ];
                loop {
                    let sym = lit.decode(&mut bits)? as usize;
                    if sym < 256 {
                        if out.len() >= expected {
                            return Err("PNG decoded data exceeds expected size");
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else if sym <= 285 {
                        let li = sym - 257;
                        let len = len_base[li] as usize + bits.int(len_extra[li])? as usize;
                        let ds = dist.decode(&mut bits)? as usize;
                        if ds >= dist_base.len() {
                            return Err("Invalid PNG distance symbol");
                        }
                        let distance = dist_base[ds] as usize + bits.int(dist_extra[ds])? as usize;
                        if distance == 0 || distance > out.len() {
                            return Err("Invalid PNG back reference");
                        }
                        if out.len() + len > expected {
                            return Err("PNG decoded data exceeds expected size");
                        }
                        for _ in 0..len {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    } else {
                        return Err("Invalid PNG length symbol");
                    }
                }
            }
            _ => return Err("Reserved PNG block type"),
        }
    }
    bits.align()?;
    let mut tail = [0u8; 4];
    for b in &mut tail {
        *b = bits.byte()?;
    }
    if bits.byte != data[2..].len() {
        return Err("Unexpected data after PNG compression stream");
    }
    let want = u32::from_be_bytes(tail);
    if adler32(&out) != want {
        return Err("PNG checksum mismatch");
    }
    Ok(out)
}

#[allow(dead_code)]
pub struct Decoded {
    pub width: u32,
    pub height: u32,
}

pub fn validate_png(bytes: &[u8]) -> Result<Decoded, &'static str> {
    if bytes.is_empty() || bytes.len() > MAX_PNG {
        return Err("PNG file size is out of bounds");
    }
    if !bytes.starts_with(&[137, 80, 78, 71, 13, 10, 26, 10]) {
        return Err("Not a PNG file");
    }
    let mut at = 8usize;
    let mut header: Option<(u32, u32, u8, u8)> = None;
    let mut idat = Vec::new();
    let mut ended = false;
    let mut idat_seen = false;
    let mut idat_closed = false;
    while at < bytes.len() {
        if at + 12 > bytes.len() {
            return Err("PNG chunk is truncated");
        }
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let kind = &bytes[at + 4..at + 8];
        if len > bytes.len() - at - 12 {
            return Err("PNG chunk length is out of bounds");
        }
        let data = &bytes[at + 8..at + 8 + len];
        let want_crc = u32::from_be_bytes(bytes[at + 8 + len..at + 12 + len].try_into().unwrap());
        let mut crc_input = Vec::with_capacity(4 + len);
        crc_input.extend_from_slice(kind);
        crc_input.extend_from_slice(data);
        if crc32(&crc_input) != want_crc {
            return Err("PNG chunk checksum mismatch");
        }
        if ended {
            return Err("Unexpected data after PNG end");
        }
        match kind {
            b"IHDR" => {
                if header.is_some() || at != 8 || len != 13 {
                    return Err("Invalid PNG header");
                }
                let width = u32::from_be_bytes(data[0..4].try_into().unwrap());
                let height = u32::from_be_bytes(data[4..8].try_into().unwrap());
                let depth = data[8];
                let color = data[9];
                if depth != 8
                    || !matches!(color, 2 | 6)
                    || data[10] != 0
                    || data[11] != 0
                    || data[12] != 0
                {
                    return Err("Unsupported PNG format");
                }
                if !ALLOWED.contains(&(width, height)) {
                    return Err("PNG dimensions are not allowed");
                }
                header = Some((width, height, depth, color));
            }
            b"IDAT" => {
                if header.is_none() || idat_closed {
                    return Err("PNG image data is out of order");
                }
                idat_seen = true;
                if idat.len() + len > MAX_PNG {
                    return Err("PNG compressed data is too large");
                }
                idat.extend_from_slice(data);
            }
            b"IEND" => {
                if header.is_none() || len != 0 || !idat_seen {
                    return Err("Invalid PNG end chunk");
                }
                ended = true;
            }
            _ => return Err("PNG contains unsupported or metadata chunks"),
        }
        if kind != b"IDAT" && idat_seen && !ended {
            idat_closed = true;
        }
        at += 12 + len;
    }
    if !ended || at != bytes.len() {
        return Err("PNG file is incomplete");
    }
    let (width, height, _, color) = header.ok_or("PNG header is missing")?;
    let channels = if color == 6 { 4usize } else { 3usize };
    let stride = width as usize * channels;
    let expected = height as usize * (stride + 1);
    let raw = inflate_zlib(&idat, expected)?;
    if raw.len() != expected {
        return Err("PNG decoded size does not match its dimensions");
    }
    // Validate scanline filters and reconstruct rows (bounded by allowed geometry).
    let mut previous = vec![0u8; stride];
    let mut current = vec![0u8; stride];
    for row in 0..height as usize {
        let line = &raw[row * (stride + 1)..(row + 1) * (stride + 1)];
        let filter = line[0];
        if filter > 4 {
            return Err("Invalid PNG scanline filter");
        }
        for i in 0..stride {
            let x = line[i + 1];
            let a = if i >= channels {
                current[i - channels]
            } else {
                0
            };
            let b = previous[i];
            let c = if i >= channels {
                previous[i - channels]
            } else {
                0
            };
            let value = match filter {
                0 => x,
                1 => x.wrapping_add(a),
                2 => x.wrapping_add(b),
                3 => x.wrapping_add(((a as u16 + b as u16) / 2) as u8),
                _ => x.wrapping_add(paeth(a, b, c)),
            };
            current[i] = value;
        }
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(Decoded { width, height })
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let pa = (p - a as i16).abs();
    let pb = (p - b as i16).abs();
    let pc = (p - c as i16).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

pub fn save_new_png(path: &Path, bytes: &[u8]) -> Result<(), String> {
    validate_png(bytes)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                "A file with that name already exists. Choose a new file name".to_owned()
            } else {
                format!("Could not create the PNG file: {e}")
            }
        })?;
    if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(format!("Could not write the PNG file: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..start + 4 + data.len()]);
        out.extend_from_slice(&crc.to_be_bytes());
    }

    fn stored_zlib(data: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78, 0x01];
        let mut at = 0usize;
        loop {
            let part = &data[at..(at + 65535).min(data.len())];
            let final_block = at + part.len() >= data.len();
            out.push(if final_block { 1 } else { 0 });
            let len = part.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(part);
            at += part.len();
            if final_block {
                break;
            }
        }
        out.extend_from_slice(&adler32(data).to_be_bytes());
        out
    }

    fn make_png(width: u32, height: u32, color: u8, extra: Option<(&[u8; 4], &[u8])>) -> Vec<u8> {
        let channels = if color == 6 { 4 } else { 3 };
        let stride = width as usize * channels;
        let mut raw = vec![0u8; height as usize * (stride + 1)];
        // One nonzero filtered row to exercise unfiltering.
        if height > 0 {
            raw[1..1 + stride].fill(7);
        }
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, color, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        if let Some((kind, data)) = extra {
            chunk(&mut out, kind, data);
        }
        let z = stored_zlib(&raw);
        for part in z.chunks(65535) {
            chunk(&mut out, b"IDAT", part);
        }
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn validates_allowed_png_and_rejects_metadata_or_bad_checksum() {
        let png = make_png(1200, 630, 6, None);
        assert_eq!(validate_png(&png).unwrap().width, 1200);
        assert_eq!(validate_png(&png).unwrap().height, 630);
        assert!(validate_png(&make_png(100, 100, 6, None)).is_err());
        let text = make_png(1080, 1080, 2, Some((b"tEXt", b"Comment\0secret")));
        assert!(validate_png(&text).is_err());
        let mut bad = png.clone();
        let n = bad.len();
        bad[n - 20] ^= 1;
        assert!(validate_png(&bad).is_err());
        let mut trailing = png.clone();
        trailing.push(0);
        assert!(validate_png(&trailing).is_err());
        let mut truncated = png;
        truncated.truncate(truncated.len() - 4);
        assert!(validate_png(&truncated).is_err());
        assert!(validate_png(&vec![0u8; MAX_PNG + 1]).is_err());
    }

    #[test]
    fn save_creates_new_files_only_and_cleans_own_failures() {
        let dir = std::env::temp_dir().join(format!("mnemis-png-{:032x}", crate::uuid_for_test()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = make_png(1080, 1080, 6, None);
        let path = dir.join("Mnemis-incident.png");
        save_new_png(&path, &png).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), png);
        assert!(save_new_png(&path, &png).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), png);
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
}
