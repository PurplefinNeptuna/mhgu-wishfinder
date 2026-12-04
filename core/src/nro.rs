//! A loaded NRO's symbol table, read through checked memory: how WishFinder finds each plugin's
//! `wishfinder_on_register`. The same reader as Purple-lib's `core/src/nro.rs`.

/// Reads `out.len()` bytes at `address`, or returns false without touching unmapped memory.
pub trait Memory {
    fn read(&mut self, address: u32, out: &mut [u8]) -> bool;
    fn word(&mut self, address: u32) -> Option<u32> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes).then(|| u32::from_le_bytes(bytes))
    }
}

/// The address of a defined symbol of the NRO mapped at `base`.
///
/// Forge maps an NRO's segments at their file offsets, so every offset in its dynamic table is an
/// offset from `base`: the header's word +4 locates MOD0, MOD0's word +4 locates the dynamic table,
/// and its tags give the hash table (4), the string table (5), the symbol table (6) and the string
/// table's size (10). Each 16-byte symbol holds its name's offset and its value; imports have
/// value 0 and are skipped. Offsets come from memory that may be no NRO at all, so they wrap
/// instead of overflowing and every read is checked.
pub fn nro_symbol(m: &mut impl Memory, base: u32, name: &[u8]) -> Option<u32> {
    let at = |offset: u32| base.wrapping_add(offset);
    // "NRO0" at +0x10.
    if name.is_empty() || name.len() > 64 || m.word(at(0x10))? != u32::from_le_bytes(*b"NRO0") {
        return None;
    }
    let mod0 = m.word(at(4))?;
    if m.word(at(mod0))? != u32::from_le_bytes(*b"MOD0") {
        return None;
    }
    let dynamic = mod0.wrapping_add(m.word(at(mod0.wrapping_add(4)))?);
    let (mut hash, mut strtab, mut symtab, mut strsz) = (None, None, None, None);
    for i in 0..32 {
        let entry = at(dynamic.wrapping_add(i * 8));
        let (tag, value) = (m.word(entry)?, m.word(entry.wrapping_add(4))?);
        match tag {
            0 => break,
            4 => hash = Some(value),
            5 => strtab = Some(value),
            6 => symtab = Some(value),
            10 => strsz = Some(value),
            // Only 16-byte ELF32 symbols.
            11 if value != 16 => return None,
            _ => {}
        }
    }
    let (hash, strtab, symtab, strsz) = (hash?, strtab?, symtab?, strsz?);
    // The hash table's second word is the symbol count.
    let count = m.word(at(hash.wrapping_add(4)))?;
    if !(2..=4096).contains(&count) {
        return None;
    }
    let mut found = [0u8; 65];
    for i in 1..count {
        let symbol = at(symtab.wrapping_add(i * 16));
        let (st_name, st_value) = (m.word(symbol)?, m.word(symbol.wrapping_add(4))?);
        if st_value == 0 || st_name >= strsz || !m.read(at(strtab.wrapping_add(st_name)), &mut found[..=name.len()]) {
            continue;
        }
        if &found[..name.len()] == name && found[name.len()] == 0 {
            return Some(at(st_value));
        }
    }
    None
}

/// The size of the module mapped at `base` up to its uninitialized data (bss): its code, read-only data and data,
/// the bytes its file holds. Every module, NRO or NSO, starts with a word +4 that locates MOD0, and MOD0's word +8
/// locates the bss start, both relative to MOD0. None without a MOD0.
pub fn module_data_size(m: &mut impl Memory, base: u32) -> Option<u32> {
    let mod0 = m.word(base.wrapping_add(4))?;
    if m.word(base.wrapping_add(mod0))? != u32::from_le_bytes(*b"MOD0") {
        return None;
    }
    let bss = mod0.wrapping_add(m.word(base.wrapping_add(mod0).wrapping_add(8))?);
    (bss > mod0).then_some(bss)
}
