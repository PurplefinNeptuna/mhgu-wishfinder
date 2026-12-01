//! Tests for `wishfinder_core::api`.
use wishfinder_core::api::*;
use wishfinder_core::store::{Entry, MAX_EXTERNAL, Material, OWN, name_from};
#[test]
fn entries_keep_real_items_and_cut_the_name() {
    let mut name = [0u8; 48];
    name[..9].copy_from_slice(b"Defender\n");
    let api = ApiEntry { key: 9, items: [318, 0, 0xbaf, 321], counts: [5, 3, 1, 0], name };
    let entry = to_entry(7, &api, 0xbae);
    assert_eq!((entry.key, entry.owner, entry.name_str()), (9, 7, "Defender"));
    assert_eq!(entry.materials[0], Material { item: 318, count: 5 });
    assert!(entry.materials[1..].iter().all(|m| *m == Material::default()));
    let full = ApiEntry { name: [b'x'; 48], ..api };
    assert_eq!(to_entry(7, &full, 0xbae).name_str().len(), 47, "an unterminated name stops at the buffer");
    let appended = to_entry(7, &api, 0xc2e);
    assert_eq!(appended.materials[2], Material { item: 0xbaf, count: 1 }, "a mod's appended item is kept");
}
#[test]
fn owner_tags_read_as_text() {
    let mut out = [0; 4];
    assert_eq!(owner_label(u32::from_le_bytes(*b"MWT\0"), &mut out), "MWT");
    assert_eq!(owner_label(u32::from_le_bytes([b'A', 1, b'B', b'C']), &mut out), "A");
    assert!(!valid_owner(0) && valid_owner(1));
}
