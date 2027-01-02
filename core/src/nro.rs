//! A loaded NRO's symbol table, read through checked memory: how WishFinder finds each plugin's
//! `wishfinder_on_register`, and the quest and reward tables umhguex exports (`umhguex`).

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
    // Tag 0 ends the table, and an unreadable address ends the walk.
    for i in 0..u32::MAX / 8 {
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
    let (buckets, count) = (m.word(at(hash))?, m.word(at(hash.wrapping_add(4)))?);
    if buckets == 0 {
        return None;
    }
    let slot = |i: u32| at(hash.wrapping_add(8).wrapping_add(i.wrapping_mul(4)));
    let mut i = m.word(slot(elf_hash(name) % buckets))?;
    let mut found = [0u8; 65];
    // A chain holds each symbol once at most, so a longer walk is a loop in damaged data.
    for _ in 0..count {
        if i == 0 {
            return None;
        }
        let symbol = at(symtab.wrapping_add(i.wrapping_mul(16)));
        let (st_name, st_value) = (m.word(symbol)?, m.word(symbol.wrapping_add(4))?);
        if st_value != 0
            && st_name < strsz
            && m.read(at(strtab.wrapping_add(st_name)), &mut found[..=name.len()])
            && &found[..name.len()] == name
            && found[name.len()] == 0
        {
            return Some(at(st_value));
        }
        i = m.word(slot(buckets.wrapping_add(i)))?;
    }
    None
}

/// The ELF hash of a symbol name. The table holds {buckets, symbols}, each bucket's first symbol, then the next symbol
/// of the same bucket for each symbol; 0 ends a chain.
fn elf_hash(name: &[u8]) -> u32 {
    name.iter().fold(0, |h: u32, &b| {
        let h = (h << 4).wrapping_add(b as u32);
        let top = h & 0xf000_0000;
        (h ^ top >> 24) & !top
    })
}
