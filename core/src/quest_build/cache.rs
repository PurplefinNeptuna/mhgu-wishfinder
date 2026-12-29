//! The table's fingerprint and its cache file beside the save.
use super::*;

/// FNV-1a 64 over what decides the table: the builder's format and each listed file's
/// directory, name and size, in a fixed order whatever order the listing came in.
pub struct Fingerprint(u64);

impl Default for Fingerprint {
    fn default() -> Self {
        let mut f = Fingerprint(0xcbf2_9ce4_8422_2325);
        f.bytes(MAGIC);
        f.bytes(&VERSION.to_le_bytes());
        f.bytes(&CACHE_VERSION.to_le_bytes());
        f
    }
}

impl Fingerprint {
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    /// One directory's files as (name, size); sorted here.
    pub fn directory(&mut self, dir: &str, files: &mut [(String, u64)]) {
        files.sort();
        self.bytes(dir.as_bytes());
        self.bytes(&(files.len() as u64).to_le_bytes());
        for (name, size) in files.iter() {
            self.bytes(name.as_bytes());
            self.bytes(&[0]);
            self.bytes(&size.to_le_bytes());
        }
    }
    pub fn file(&mut self, path: &str, size: u64) {
        self.bytes(path.as_bytes());
        self.bytes(&[0]);
        self.bytes(&size.to_le_bytes());
    }
    pub fn value(&self) -> u64 {
        self.0
    }
}

/// The saved table: `WLQC`, u32 version, u64 fingerprint, u32 table length, then the table. The version is part of the
/// fingerprint and names the build rules, so a table saved under other rules is built again: 2 the Definitive Edition
/// stand-ins and areas (`definitive_edition`), 3 captures and part breaks (`RESULT_LIST`), 4 the version 3 table
/// (secret
/// areas, origins), 5 `FISH_ITEMS`, 6 reward percents, 7 and 9 Definitive Edition 3.0.0 and 3.1.0, 8 `data_stage`,
/// 10 Definitive Edition's quests read from its code (`de_scan`), 11 its added intruders, upgrades and frenzy
/// crystals (`de_frenzy`), 12 its module read only up to its bss (`nro::module_data_size`), 13 a table the scan
/// takes from the array that holds the most hits (`de_scan`), 14 its map table found among stray records.
pub const CACHE_MAGIC: &[u8; 4] = b"WLQC";
pub const CACHE_VERSION: u32 = 14;
pub(super) const CACHE_HEAD: usize = 20;

pub fn cache_bytes(fingerprint: u64, table: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(CACHE_HEAD + table.len());
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&CACHE_VERSION.to_le_bytes());
    out.extend_from_slice(&fingerprint.to_le_bytes());
    out.extend_from_slice(&(table.len() as u32).to_le_bytes());
    out.extend_from_slice(table);
    out
}

/// The table inside a saved file, only for this fingerprint and with its whole length present.
pub fn cache_table(bytes: &[u8], fingerprint: u64) -> Option<&[u8]> {
    if bytes.get(..4)? != CACHE_MAGIC || u32_at(bytes, 4)? != CACHE_VERSION {
        return None;
    }
    let saved = u64::from_le_bytes(bytes.get(8..16)?.try_into().ok()?);
    let len = u32_at(bytes, 16)? as usize;
    (saved == fingerprint && bytes.len() == CACHE_HEAD + len).then(|| &bytes[CACHE_HEAD..])
}
