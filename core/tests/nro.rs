//! `nro::nro_symbol`, the reader that finds each plugin's `wishfinder_on_register`, over this build's
//! own NRO: every API export resolves to its nm address. `build.sh test` sets WISHFINDER_NRO and
//! WISHFINDER_SYMBOLS.
use wishfinder_core::{
    api::CLIENT_EXPORT,
    nro::{Memory, nro_symbol},
};

struct Bytes(Vec<u8>);
impl Memory for Bytes {
    fn read(&mut self, address: u32, out: &mut [u8]) -> bool {
        let Some(bytes) = self.0.get(address as usize..address as usize + out.len()) else { return false };
        out.copy_from_slice(bytes);
        true
    }
}

#[test]
fn the_symbol_reader_finds_exports_in_the_real_nro() {
    let (Ok(nro), Ok(symbols)) = (std::env::var("WISHFINDER_NRO"), std::env::var("WISHFINDER_SYMBOLS")) else {
        panic!("WISHFINDER_NRO not set: run ./build.sh test after a build");
    };
    let mut memory = Bytes(std::fs::read(nro).unwrap());
    let listing = std::fs::read_to_string(symbols).unwrap();
    let names =
        ["wishfinder_api_version", "wishfinder_sync", "wishfinder_add", "wishfinder_armor_piece", "forge_onUpdate"];
    for name in names {
        let nm = listing
            .lines()
            .find_map(|l| l.strip_suffix(&format!(" T {name}")).map(|a| u32::from_str_radix(a, 16).unwrap()))
            .unwrap_or_else(|| panic!("{name} not in nm"));
        assert_eq!(nro_symbol(&mut memory, 0, name.as_bytes()), Some(nm), "{name}");
    }
    // WishFinder does not export the plugins' function, so it never calls itself.
    assert_eq!(nro_symbol(&mut memory, 0, CLIENT_EXPORT), None);
    assert_eq!(nro_symbol(&mut memory, 0, b"forge_log"), None, "an import has no address");
    assert_eq!(nro_symbol(&mut memory, 0, b"wishfinder_syn"), None, "a prefix is not the symbol");
    assert_eq!(nro_symbol(&mut memory, 0x1000, b"forge_onInit"), None, "a wrong base");
    assert_eq!(nro_symbol(&mut Bytes(vec![0xff; 0x40]), 0, b"forge_onInit"), None);
}
