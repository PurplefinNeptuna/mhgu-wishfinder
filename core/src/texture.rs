//! Pieces of the game's own textures, cut while the `rTexture` entry streams past, so nothing but the pieces is held.
//! `rTexture`: `TEX\0`, a 24-byte header whose byte 13 is the format (`0x07` RGBA8, `0x13` BC1, `0x17` BC3) and whose
//! word at +8 holds the mip count, width and height (bits 0..5, 6..18, 19..31); then level 0 in the Tegra
//! block-linear layout: 64-byte by 8-row GOBs, 16 GOBs to a block, over texels (RGBA8) or 4x4 blocks (BC). A mod may
//! ship a texture larger than the base game's (Modern Weapon Controls' icon atlas is twice the size), so pieces are
//! given in base-size texels, cut at the file's size, and reduced back to the base size by averaging.
use alloc::{vec, vec::Vec};

const HEADER: usize = 24;
const BLOCK_GOBS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
pub const fn rect(x: usize, y: usize, w: usize, h: usize) -> Rect {
    Rect { x, y, w, h }
}

/// A texture's bytes per element and element side in texels.
fn format(code: u8) -> Option<(usize, usize)> {
    match code {
        0x07 => Some((4, 1)),
        0x13 => Some((8, 4)),
        0x17 => Some((16, 4)),
        _ => None,
    }
}

/// The 16 RGBA texels of a BC1 colour block (`alpha`: BC3's colour half, always four colours).
fn bc1(block: &[u8], alpha: bool, out: &mut [[u8; 4]; 16]) {
    let c0 = u16::from_le_bytes([block[0], block[1]]);
    let c1 = u16::from_le_bytes([block[2], block[3]]);
    let rgb = |c: u16| -> [u32; 3] {
        let (r, g, b) = ((c >> 11) as u32 & 31, (c >> 5) as u32 & 63, c as u32 & 31);
        [(r * 255 + 15) / 31, (g * 255 + 31) / 63, (b * 255 + 15) / 31]
    };
    let (a, b) = (rgb(c0), rgb(c1));
    let mix = |p: u32, q: u32, d: u32| [(a[0] * p + b[0] * q) / d, (a[1] * p + b[1] * q) / d, (a[2] * p + b[2] * q) / d];
    let colours: [[u32; 4]; 4] = if c0 > c1 || alpha {
        let (m, n) = (mix(2, 1, 3), mix(1, 2, 3));
        [[a[0], a[1], a[2], 255], [b[0], b[1], b[2], 255], [m[0], m[1], m[2], 255], [n[0], n[1], n[2], 255]]
    } else {
        let m = mix(1, 1, 2);
        [[a[0], a[1], a[2], 255], [b[0], b[1], b[2], 255], [m[0], m[1], m[2], 255], [0, 0, 0, 0]]
    };
    let indices = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    for (i, texel) in out.iter_mut().enumerate() {
        let c = colours[(indices >> (2 * i)) as usize & 3];
        *texel = [c[0] as u8, c[1] as u8, c[2] as u8, c[3] as u8];
    }
}
/// BC3: an 8-byte interpolated alpha block, then a BC1 colour block.
fn bc3(block: &[u8], out: &mut [[u8; 4]; 16]) {
    bc1(&block[8..16], true, out);
    let (a0, a1) = (block[0] as u32, block[1] as u32);
    let alphas: [u32; 8] = if a0 > a1 {
        [a0, a1, (6 * a0 + a1) / 7, (5 * a0 + 2 * a1) / 7, (4 * a0 + 3 * a1) / 7, (3 * a0 + 4 * a1) / 7, (2 * a0 + 5 * a1) / 7, (a0 + 6 * a1) / 7]
    } else {
        [a0, a1, (4 * a0 + a1) / 5, (3 * a0 + 2 * a1) / 5, (2 * a0 + 3 * a1) / 5, (a0 + 4 * a1) / 5, 0, 255]
    };
    let bits = block[2..8].iter().rev().fold(0u64, |v, &b| v << 8 | b as u64);
    for (i, texel) in out.iter_mut().enumerate() {
        texel[3] = alphas[(bits >> (3 * i)) as usize & 7] as u8;
    }
}

/// Pieces cut as the entry streams past.
pub struct Cut {
    header: [u8; HEADER],
    base_width: usize,
    pieces: Vec<Rect>,
    /// Each piece at the file's size, RGBA8, before `finish` reduces it.
    out: Vec<Vec<u8>>,
    written: usize,
    total: usize,
    width: usize,
    scale: usize,
    element: (usize, usize),
    /// A BC block a piece boundary split: its bytes so far and its offset.
    carry: [u8; 16],
    carry_at: usize,
    bad: bool,
}
impl Cut {
    /// `base_width`: the base game's width of this texture; `pieces` in base texels.
    pub fn new(base_width: usize, pieces: &[Rect]) -> Self {
        Self {
            header: [0; HEADER],
            base_width,
            pieces: pieces.to_vec(),
            out: Vec::new(),
            written: 0,
            total: 0,
            width: 0,
            scale: 0,
            element: (0, 0),
            carry: [0; 16],
            carry_at: usize::MAX,
            bad: false,
        }
    }
    fn start(&mut self) {
        let word = u32::from_le_bytes(self.header[8..12].try_into().unwrap()) as usize;
        let (mips, width, height) = (word & 63, (word >> 6) & 0x1fff, word >> 19);
        let scale = width / self.base_width.max(1);
        let Some(element) = format(self.header[13]) else {
            self.bad = true;
            return;
        };
        // Element rows under a whole block (128) would use a smaller block height, which no source here has.
        if &self.header[..4] != b"TEX\0" || mips == 0 || width % self.base_width != 0 || !(1..=4).contains(&scale)
            || height / element.1 < 8 * BLOCK_GOBS
            || self.pieces.iter().any(|p| (p.x + p.w) * scale > width || (p.y + p.h) * scale > height)
        {
            self.bad = true;
            return;
        }
        (self.width, self.scale, self.element) = (width, scale, element);
        self.out = self.pieces.iter().map(|p| vec![0; p.w * p.h * scale * scale * 4]).collect();
        self.total = self.out.iter().map(Vec::len).sum();
    }
    /// Element (column, row) of byte `o` of GOB `gob`.
    fn element_at(&self, gob: usize, o: usize) -> (usize, usize) {
        let gobs_per_row = self.width / self.element.1 * self.element.0 / 64;
        let (block, inside) = (gob / BLOCK_GOBS, gob % BLOCK_GOBS);
        let gx = (o / 256) * 32 + ((o % 64) / 32) * 16 + o % 16;
        let gy = ((o % 256) / 64) * 2 + (o % 32) / 16;
        ((block % gobs_per_row) * 64 / self.element.0 + gx / self.element.0, (block / gobs_per_row) * 8 * BLOCK_GOBS + inside * 8 + gy)
    }
    /// Write texel (x, y) of the file into every piece holding it.
    fn put(&mut self, x: usize, y: usize, texel: [u8; 4]) {
        for (piece, out) in self.pieces.iter().zip(self.out.iter_mut()) {
            let (px, py, s) = (piece.x * self.scale, piece.y * self.scale, self.scale);
            if x >= px && y >= py && x < px + piece.w * s && y < py + piece.h * s {
                let at = ((y - py) * piece.w * s + (x - px)) * 4;
                out[at..at + 4].copy_from_slice(&texel);
                self.written += 4;
            }
        }
    }
    fn wanted(&self, x0: usize, y0: usize, w: usize, h: usize) -> bool {
        self.pieces.iter().any(|p| {
            let s = self.scale;
            x0 < (p.x + p.w) * s && x0 + w > p.x * s && y0 < (p.y + p.h) * s && y0 + h > p.y * s
        })
    }
    /// The entry's bytes from `at`. False once the header shows a layout this cannot cut.
    pub fn feed(&mut self, at: usize, bytes: &[u8]) -> bool {
        let end = at + bytes.len();
        if at < HEADER {
            let n = (HEADER - at).min(bytes.len());
            self.header[at..at + n].copy_from_slice(&bytes[..n]);
            if at + n == HEADER {
                self.start();
            }
        }
        if self.bad || self.width == 0 {
            return !self.bad;
        }
        let (size, side) = self.element;
        let mut offset = at.max(HEADER);
        while offset < end {
            let gob = (offset - HEADER) / 512;
            let gob_end = (HEADER + (gob + 1) * 512).min(end);
            let (ex, ey) = self.element_at(gob, 0);
            // A GOB covers 64 bytes of elements by 8 element rows; most hold no piece and are skipped whole.
            let first = ex - ex % (64 / size);
            if !self.wanted(first * side, ey * side, 64 / size * side, 8 * side) {
                offset = gob_end;
                continue;
            }
            if side == 1 {
                for byte in offset..gob_end {
                    let o = (byte - HEADER) % 512;
                    let (x, y) = self.element_at(gob, o - o % 4);
                    // RGBA8: a texel's four bytes arrive whole or across two pieces; each byte lands where it belongs.
                    for (piece, out) in self.pieces.iter().zip(self.out.iter_mut()) {
                        let (px, py, s) = (piece.x * self.scale, piece.y * self.scale, self.scale);
                        if x >= px && y >= py && x < px + piece.w * s && y < py + piece.h * s {
                            out[((y - py) * piece.w * s + (x - px)) * 4 + o % 4] = bytes[byte - at];
                            self.written += 1;
                        }
                    }
                }
            } else {
                // BC: a block's bytes are contiguous (16-byte aligned within the GOB); one split by a piece boundary
                // is gathered in `carry`.
                let mut byte = offset;
                while byte < gob_end {
                    let start = byte - (byte - HEADER) % size;
                    let have = (start + size).min(end);
                    let from = byte.max(start);
                    if self.carry_at != start {
                        self.carry_at = start;
                    }
                    self.carry[from - start..have - start].copy_from_slice(&bytes[from - at..have - at]);
                    byte = have;
                    if have < start + size {
                        break;
                    }
                    let (bx, by) = self.element_at(gob, (start - HEADER) % 512);
                    if self.wanted(bx * 4, by * 4, 4, 4) {
                        let mut texels = [[0u8; 4]; 16];
                        if size == 16 {
                            bc3(&self.carry, &mut texels);
                        } else {
                            bc1(&self.carry[..8], false, &mut texels);
                        }
                        for (i, texel) in texels.iter().enumerate() {
                            self.put(bx * 4 + i % 4, by * 4 + i / 4, *texel);
                        }
                    }
                    self.carry_at = usize::MAX;
                }
            }
            offset = gob_end;
        }
        true
    }
    /// The pieces at base size, RGBA8, in the order given, once every texel arrived.
    pub fn finish(self) -> Option<Vec<Vec<u8>>> {
        if self.bad || self.width == 0 || self.written != self.total {
            return None;
        }
        let s = self.scale;
        Some(
            self.pieces
                .iter()
                .zip(self.out)
                .map(|(piece, out)| {
                    if s == 1 {
                        return out;
                    }
                    // Average each s x s square back to one texel, alpha-weighted so edges keep their colour.
                    let mut small = vec![0u8; piece.w * piece.h * 4];
                    for y in 0..piece.h {
                        for x in 0..piece.w {
                            let mut sum = [0u32; 4];
                            for dy in 0..s {
                                for dx in 0..s {
                                    let at = ((y * s + dy) * piece.w * s + x * s + dx) * 4;
                                    let a = out[at + 3] as u32;
                                    for c in 0..3 {
                                        sum[c] += out[at + c] as u32 * a;
                                    }
                                    sum[3] += a;
                                }
                            }
                            let at = (y * piece.w + x) * 4;
                            for c in 0..3 {
                                small[at + c] = if sum[3] == 0 { 0 } else { (sum[c] / sum[3]) as u8 };
                            }
                            small[at + 3] = (sum[3] / (s * s) as u32) as u8;
                        }
                    }
                    small
                })
                .collect(),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    /// Byte offset of element (x, y) in block-linear data `row_bytes` bytes wide, as the game tiles it.
    pub fn tiled(row_bytes: usize, size: usize, x: usize, y: usize) -> usize {
        let bx = x * size;
        let block = (y / (8 * BLOCK_GOBS)) * (row_bytes / 64) + bx / 64;
        let gob = block * BLOCK_GOBS + (y % (8 * BLOCK_GOBS)) / 8;
        let (gx, gy) = (bx % 64, y % 8);
        gob * 512 + (gx / 32) * 256 + (gy / 2) * 64 + ((gx % 32) / 16) * 32 + (gy % 2) * 16 + gx % 16
    }
    pub fn header(code: u8, w: usize, h: usize) -> Vec<u8> {
        let mut head = vec![0u8; HEADER];
        head[..4].copy_from_slice(b"TEX\0");
        head[13] = code;
        head[8..12].copy_from_slice(&((1 | w << 6 | h << 19) as u32).to_le_bytes());
        head
    }
    /// RGBA8 whose texels hold their own coordinates.
    pub fn rgba(w: usize, h: usize) -> Vec<u8> {
        let mut tex = header(0x07, w, h);
        tex.resize(HEADER + w * h * 4, 0);
        for y in 0..h {
            for x in 0..w {
                let at = HEADER + tiled(w * 4, 4, x, y);
                tex[at..at + 4].copy_from_slice(&[(x & 0xff) as u8, (x >> 8) as u8, (y & 0xff) as u8, (y >> 8) as u8]);
            }
        }
        tex
    }
    /// BC3 where each block is one opaque colour, c0 = c1 = its RGB565 from the block's coordinates.
    fn bc3_solid(w: usize, h: usize) -> Vec<u8> {
        let mut tex = header(0x17, w, h);
        let (bw, bh) = (w / 4, h / 4);
        tex.resize(HEADER + bw * bh * 16, 0);
        for by in 0..bh {
            for bx in 0..bw {
                let at = HEADER + tiled(bw * 16, 16, bx, by);
                let c = (((bx & 31) << 11) | ((by & 63) << 5) | 7) as u16;
                let block = &mut tex[at..at + 16];
                block[0] = 255;
                block[1] = 255;
                block[8..10].copy_from_slice(&c.to_le_bytes());
                block[10..12].copy_from_slice(&c.to_le_bytes());
            }
        }
        tex
    }
    fn cut(tex: &[u8], base: usize, pieces: &[Rect], piece: usize) -> Option<Vec<Vec<u8>>> {
        let mut cut = Cut::new(base, pieces);
        for (i, chunk) in tex.chunks(piece).enumerate() {
            if !cut.feed(i * piece, chunk) {
                return None;
            }
        }
        cut.finish()
    }
    #[test]
    fn rgba_pieces_hold_their_texels_in_any_chunking() {
        let tex = rgba(512, 1024);
        let pieces = [rect(0, 0, 3, 2), rect(430, 610, 48, 48), rect(416, 352, 32, 32)];
        let whole = cut(&tex, 512, &pieces, tex.len()).unwrap();
        for (piece, out) in pieces.iter().zip(&whole) {
            for (x, y) in [(0, 0), (piece.w - 1, piece.h - 1)] {
                let at = (y * piece.w + x) * 4;
                assert_eq!(out[at..at + 4], [((piece.x + x) & 0xff) as u8, ((piece.x + x) >> 8) as u8, ((piece.y + y) & 0xff) as u8, ((piece.y + y) >> 8) as u8]);
            }
        }
        for chunk in [5, 4093, 65536] {
            assert_eq!(cut(&tex, 512, &pieces, chunk).unwrap(), whole, "{chunk}");
        }
    }
    #[test]
    fn bc3_pieces_decode_each_block_in_any_chunking() {
        let tex = bc3_solid(1024, 1024);
        let pieces = [rect(0, 0, 72, 42), rect(0, 48, 64, 35), rect(1000, 1020, 24, 4)];
        let whole = cut(&tex, 1024, &pieces, tex.len()).unwrap();
        let expect = |x: usize, y: usize| {
            let (r, g) = ((x / 4) & 31, (y / 4) & 63);
            [((r * 255 + 15) / 31) as u8, ((g * 255 + 31) / 63) as u8, ((7 * 255 + 15) / 31) as u8, 255]
        };
        for (piece, out) in pieces.iter().zip(&whole) {
            for (x, y) in [(0, 0), (piece.w - 1, piece.h - 1), (5, 2)] {
                let at = (y * piece.w + x) * 4;
                assert_eq!(out[at..at + 4], expect(piece.x + x, piece.y + y), "{piece:?} ({x}, {y})");
            }
        }
        for chunk in [7, 4093, 65536] {
            assert_eq!(cut(&tex, 1024, &pieces, chunk).unwrap(), whole, "{chunk}");
        }
    }
    #[test]
    fn a_double_size_texture_is_cut_at_its_size_and_averaged_back() {
        // Opaque texels holding x and y: each base texel is the mean of its 2x2 square.
        let (w, h) = (1024, 2048);
        let mut tex = header(0x07, w, h);
        tex.resize(HEADER + w * h * 4, 0);
        for y in 0..64 {
            for x in 0..64 {
                let at = HEADER + tiled(w * 4, 4, x, y);
                tex[at..at + 4].copy_from_slice(&[x as u8, y as u8, 0, 255]);
            }
        }
        let small = cut(&tex, 512, &[rect(2, 3, 4, 4)], 65536).unwrap();
        assert_eq!(small[0].len(), 4 * 4 * 4);
        // Base texel (1, 1) of the piece is file texels (6..7, 8..9): means 6 (6.5 truncated) and 8.
        assert_eq!(small[0][(4 + 1) * 4..(4 + 1) * 4 + 4], [6, 8, 0, 255]);
    }
    #[test]
    fn another_format_size_or_a_short_entry_is_refused() {
        let tex = rgba(512, 1024);
        assert!(cut(&tex[..tex.len() / 2], 512, &[rect(0, 600, 4, 4)], 65536).is_none());
        let mut other = tex.clone();
        other[13] = 0x19;
        assert!(cut(&other, 512, &[rect(0, 0, 4, 4)], 65536).is_none());
        assert!(cut(&tex, 512, &[rect(510, 0, 4, 4)], 65536).is_none(), "a piece past the edge");
        assert!(cut(&tex, 500, &[rect(0, 0, 4, 4)], 65536).is_none(), "not a multiple of the base width");
    }
}
