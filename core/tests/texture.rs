//! Tests for `wishfinder_core::texture`.
use wishfinder_core::texture::*;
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
            assert_eq!(
                out[at..at + 4],
                [
                    ((piece.x + x) & 0xff) as u8,
                    ((piece.x + x) >> 8) as u8,
                    ((piece.y + y) & 0xff) as u8,
                    ((piece.y + y) >> 8) as u8
                ]
            );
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
