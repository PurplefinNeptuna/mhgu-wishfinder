//! The game files the quest table builder reads, made in memory.
#![allow(dead_code)]
use std::collections::BTreeMap;
use wishfinder_core::quest_build::*;

/// An in-memory RomFS whose "compressed" entries are stored as-is.
#[derive(Default)]
pub struct Files(pub BTreeMap<String, Vec<u8>>, pub u32);
impl Romfs for Files {
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
        let Some(f) = self.0.get(path) else { return false };
        let at = offset as usize;
        match f.get(at..at + out.len()) {
            Some(s) => {
                out.copy_from_slice(s);
                true
            }
            None => false,
        }
    }
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool {
        self.1 += 1;
        packed.len() == out.len() && {
            out.copy_from_slice(packed);
            true
        }
    }
}
pub fn arc(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::from(&b"ARC\0"[..]);
    out.extend_from_slice(&17u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    let mut offset = 12 + entries.len() * ENTRY;
    let mut body = Vec::new();
    for (name, kind, data) in entries {
        let mut n = [0u8; 64];
        n[..name.len()].copy_from_slice(name.as_bytes());
        out.extend_from_slice(&n);
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32 | 0x4000_0000).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += data.len();
        body.extend_from_slice(data);
    }
    out.extend_from_slice(&body);
    out
}
pub fn fish() -> Vec<u8> {
    let mut d = vec![0u8; 8];
    d[4] = 1;
    let mut row = [0u8; 24];
    row[0] = 1; // map
    row[3] = 0; // level
    row[4 + 2] = 5; // rate for fish 364
    d.extend_from_slice(&row);
    d
}
pub fn quest(id: u32, monster: u16) -> Vec<u8> {
    let mut m = vec![0u8; 213];
    m[12..16].copy_from_slice(&id.to_le_bytes());
    m[20] = 1; // map
    m[46] = 0; // hagi
    m[47] = 1; // pick: low
    m[100..102].copy_from_slice(&monster.to_le_bytes());
    let mut link = vec![0u8; 8 + 15 * 20];
    let name = b"rem_a";
    link[8 + 8 * 20 + 4..8 + 8 * 20 + 4 + name.len()].copy_from_slice(name);
    // One flag-1 frame of two rows: 1300 (weight 50) first, 1301 (weight 0, dead), then the end.
    let mut rem = vec![0u8; 24 + 16];
    rem[8] = 1;
    rem[9] = 3;
    rem[24..28].copy_from_slice(&[0x14, 0x05, 1, 50]);
    rem[28..32].copy_from_slice(&[0x15, 0x05, 1, 0]);
    rem[32..36].copy_from_slice(&[0, 0, 0, 255]);
    arc(&[("q\\data", TYPE_MIB, m), ("q\\link", TYPE_LINK, link), ("quest\\rem\\rem_a", TYPE_REM, rem)])
}
/// One body carve list (slot 1) of item 1302, ended at rate 255; every other slot empty.
pub fn hagi() -> Vec<u8> {
    let mut d = vec![0u8; 26 + 80 * 4];
    d[4..26].fill(255);
    d[5] = 0;
    d[26] = 10;
    d[28..30].copy_from_slice(&1302u16.to_le_bytes());
    d[30] = 255;
    d
}
pub fn ipl() -> Vec<u8> {
    let mut d = vec![0u8; 0x24 + 8 + 8];
    d[0x10] = 1; // one point in the first list
    d[0x14] = 8; // first list size
    d[0x24..0x28].copy_from_slice(&8u32.to_le_bytes());
    d[0x28] = 2; // two draws
    d[0x24 + 8] = 30;
    d[0x24 + 10..0x24 + 12].copy_from_slice(&1303u16.to_le_bytes());
    d[0x24 + 12] = 255;
    d
}
/// One `bui_s0` with a record for em007_00: capture 1400, then a break of 1401 and 1402 at rate 0.
pub fn bui() -> Vec<u8> {
    let mut r = vec![0u8; BUI_RECORD];
    r[0] = 7;
    r[2..6].copy_from_slice(&[10, 1, 20, 2]);
    let row = |r: &mut Vec<u8>, k: usize, rate: u8, item: u16| {
        r[38 + k * 4] = rate;
        r[38 + k * 4 + 1] = 1;
        r[38 + k * 4 + 2..38 + k * 4 + 4].copy_from_slice(&item.to_le_bytes());
    };
    row(&mut r, 0, 100, 1400);
    row(&mut r, 1, 255, 0);
    row(&mut r, 2, 60, 1401);
    row(&mut r, 3, 0, 1402);
    row(&mut r, 4, 255, 0);
    let mut d = vec![0u8; 8];
    d[..4].copy_from_slice(&2.0f32.to_le_bytes());
    d[4] = 1;
    d.extend_from_slice(&r);
    d
}
pub fn romfs() -> Files {
    let mut f = Files::default();
    f.0.insert(QUEST_LIST.into(), arc(&[("fish", TYPE_FISH, fish())]));
    f.0.insert(format!("{QUEST_DIR}/q0000101.arc"), quest(101, 7));
    f.0.insert(format!("{QUEST_DIR}/q0000102.arc"), quest(102, 0));
    f.0.insert(format!("{ENEMY_DIR}/em007_00.arc"), arc(&[("em\\hagi_s0", TYPE_HAGI, hagi())]));
    f.0.insert(format!("{MAP_DIR}/m01.arc"), arc(&[("m01\\m01_low", TYPE_IPL, ipl())]));
    f.0.insert(RESULT_LIST.into(), arc(&[("quest\\bui\\bui_s0", TYPE_BUI, bui())]));
    f
}
/// Area info with one point of `kind` (`rStageAreaInfo` v6: points from +0x1c, kind at +16).
pub fn sis(kind: u16) -> Vec<u8> {
    let mut d = vec![0u8; 0x1c + 28 + 12];
    d[..4].copy_from_slice(b"SIS\0");
    d[0x18] = 1;
    d[0x1c + 16..0x1c + 18].copy_from_slice(&kind.to_le_bytes());
    d
}
