//! The API examples (`examples/`): the Rust client driven through a table built as WishFinder's own
//! `api::Api` over a small fake WishFinder, and every copy of the table against the core's.
use std::collections::BTreeSet;
use std::sync::Mutex;
use wishfinder_core::api::{self, ApiEntry, SmithyNode, VERSION};
use wishfinder_core::store::key;

#[path = "../../examples/rust/wishfinder_client.rs"]
#[allow(dead_code)]
mod client;
use client::Toggle;

/// The fake WishFinder: the player's list, what a chain target protects, the Smithy row and what
/// it was asked.
#[derive(Default)]
struct Fake {
    listed: BTreeSet<u32>,
    targets: BTreeSet<u32>,
    protected: BTreeSet<u32>,
    node: Option<SmithyNode>,
    piece: Option<ApiEntry>,
    adds: Vec<u32>,
    removes: Vec<u32>,
    syncs: Vec<(u32, Vec<ApiEntry>)>,
    sounds: Vec<u8>,
    refuse_sync: bool,
}
static FAKE: Mutex<Option<Fake>> = Mutex::new(None);
fn fake<R>(f: impl FnOnce(&mut Fake) -> R) -> R {
    f(FAKE.lock().unwrap().get_or_insert_with(Fake::default))
}
fn entry(key: u32, item: u16) -> ApiEntry {
    ApiEntry { key, items: [item, 0, 0, 0], counts: [1, 0, 0, 0], name: [0; 48] }
}

// Weapons of table 7 (category 14): number 2 has levels 1..4 and the player owns level 1; number 6
// has levels 1..3, owns none, and its level 1 derives from number 2 at level 2; number 7 has levels
// 1..6, owns none, derives from number 2 at level 2 too, and the Forge list makes its level 4, as
// Great Nova's forge makes Super Nova 5.
fn levels(category: u32, number: u16) -> u8 {
    match (category, number) {
        (14, 2) => 4,
        (14, 6) => 3,
        (14, 7) => 6,
        _ => 0,
    }
}
unsafe extern "C" fn weapon_step(category: u32, number: u16, level: u8, out: *mut ApiEntry) -> bool {
    if level == 0 || level > levels(category, number) {
        return false;
    }
    let kind = if (category, number, level) == (14, 7, 4) { 0 } else { 1 };
    unsafe { *out = entry(key(kind, category as u16, number, level - 1), 100 + level as u16) };
    true
}
extern "C" fn weapon_owned(category: u32, number: u16) -> u8 {
    if (category, number) == (14, 2) { 1 } else { 0 }
}
unsafe extern "C" fn weapon_parent(category: u32, number: u16, level: u8, out: *mut u32) -> bool {
    if !matches!((category, number, level), (14, 6, 1) | (14, 7, 1)) {
        return false;
    }
    unsafe { *out = 14 << 16 | 2 << 8 | 2 };
    true
}
unsafe extern "C" fn add(entry: *const ApiEntry) -> bool {
    let key = unsafe { (*entry).key };
    fake(|f| {
        f.adds.push(key);
        f.listed.insert(key);
    });
    true
}
unsafe extern "C" fn target(entry: *const ApiEntry) -> bool {
    let key = unsafe { (*entry).key };
    fake(|f| {
        f.listed.insert(key);
        f.targets.insert(key);
    });
    true
}
extern "C" fn remove(key: u32) -> bool {
    fake(|f| {
        f.removes.push(key);
        f.listed.remove(&key);
        f.targets.remove(&key);
    });
    true
}
unsafe extern "C" fn sync(owner: u32, entries: *const ApiEntry, count: u32) -> bool {
    let list = unsafe { std::slice::from_raw_parts(entries, count as usize) }.to_vec();
    fake(|f| {
        f.syncs.push((owner, list));
        !f.refuse_sync
    })
}
extern "C" fn search(owner: u32, key: u32) -> bool {
    owner == 0 && fake(|f| f.listed.contains(&key))
}
extern "C" fn protected(key: u32) -> bool {
    fake(|f| f.protected.contains(&key))
}
unsafe extern "C" fn smithy_node(out: *mut SmithyNode) -> bool {
    let Some(node) = fake(|f| f.node) else { return false };
    unsafe { *out = node };
    true
}
extern "C" fn smithy_sound(kind: u8) -> bool {
    fake(|f| f.sounds.push(kind));
    kind <= 2
}
unsafe extern "C" fn smithy_entry(out: *mut ApiEntry) -> bool {
    let Some(piece) = fake(|f| f.piece) else { return false };
    unsafe { *out = piece };
    true
}
// Set 1 has head, chest, waist and legs, and no arms.
unsafe extern "C" fn armor_piece(category: u32, number: u16, out: *mut ApiEntry) -> bool {
    if number != 1 || !(1..=5).contains(&category) || category == 3 {
        return false;
    }
    unsafe { *out = entry(key(0, category as u16, number, 0), 200 + category as u16) };
    true
}
fn table(version: u32) -> *const client::Api {
    let table: &'static api::Api = Box::leak(Box::new(api::Api {
        version,
        add,
        remove,
        sync,
        search,
        smithy_node,
        weapon_owned,
        weapon_step,
        weapon_parent,
        smithy_sound,
        target,
        protected,
        smithy_entry,
        armor_piece,
    }));
    (table as *const api::Api).cast()
}
fn node(category: u16, number: u16, frame: u16) -> SmithyNode {
    SmithyNode { state: 3, category, number, reserved: [0; 2], frame, reserved_tail: [0; 4] }
}

#[test]
fn the_rust_example_does_its_four_jobs_through_the_table() {
    assert_eq!(size_of::<client::Api>(), size_of::<api::Api>());
    assert_eq!((size_of::<client::Entry>(), size_of::<client::SmithyNode>()), (size_of::<ApiEntry>(), size_of::<SmithyNode>()));
    assert_eq!(client::WISHFINDER_API_VERSION, VERSION);
    let list = [client::Entry::new(1, &[(318, 5), (321, 5)], "Defender"), client::Entry::new(2, &[(323, 3)], "Defender II")];

    // Before WishFinder calls, and with an older or a null table, nothing happens.
    assert!(!client::connected() && !client::keep(&list) && client::toggle_armor_piece().is_none() && client::add_armor_set(1) == 0);
    unsafe { client::wishfinder_on_register(table(VERSION - 1)) };
    unsafe { client::wishfinder_on_register(std::ptr::null()) };
    assert!(!client::connected());
    unsafe { client::wishfinder_on_register(table(VERSION)) };
    assert!(client::connected());

    // 1. The mod's own list goes out once, tagged, and reads back as WishFinder reads an entry.
    assert!(client::keep(&list) && client::keep(&list));
    let syncs = fake(|f| std::mem::take(&mut f.syncs));
    assert_eq!(syncs.len(), 1, "an unchanged list is not sent again");
    assert_eq!((syncs[0].0, syncs[0].1.len()), (u32::from_le_bytes(*b"EXA\0"), 2));
    assert!(api::valid_owner(syncs[0].0));
    let kept = api::to_entry(syncs[0].0, &syncs[0].1[0], 2990);
    assert_eq!((kept.key, kept.name_str(), kept.materials[1].item, kept.materials[1].count), (1, "Defender", 321, 5));
    fake(|f| f.refuse_sync = true);
    assert!(!client::keep(&list[..1]), "a refused list");
    fake(|f| f.refuse_sync = false);
    assert!(client::keep(&list[..1]), "is sent again");
    assert!(client::keep(&[]) && fake(|f| f.syncs.last().unwrap().1.is_empty()), "an empty list clears");

    // 4. A weapon line: number 2's level 2 (it owns level 1), then number 6's levels 1 to 3, the last
    // a chain target. A row seen once has not settled.
    let tower = key(1, 14, 6, 2);
    fake(|f| f.node = Some(node(14, 6, 10)));
    client::read_node();
    assert_eq!(client::toggle_weapon_line(), None, "one read is not settled");
    client::read_node();
    assert_eq!(client::toggle_weapon_line(), Some(Toggle::Added));
    fake(|f| {
        assert_eq!(f.adds, [key(1, 14, 2, 1), key(1, 14, 6, 0), key(1, 14, 6, 1)], "oldest step first");
        assert!(f.targets.contains(&tower) && f.listed.contains(&tower));
        assert_eq!(f.sounds.pop(), Some(client::SOUND_ACCEPT));
        f.adds.clear();
    });
    // Pressed again, the target goes (WishFinder takes its chain), unless another target needs it.
    fake(|f| {
        f.protected.insert(tower);
    });
    assert_eq!(client::toggle_weapon_line(), Some(Toggle::Refused));
    fake(|f| {
        f.protected.clear();
    });
    assert_eq!(client::toggle_weapon_line(), Some(Toggle::Removed));
    fake(|f| {
        assert_eq!(f.removes, [tower]);
        assert_eq!(f.sounds, [client::SOUND_DENY, client::SOUND_CANCEL]);
        f.removes.clear();
        f.sounds.clear();
    });
    // A row that moved between two reads, and an armor row, are not weapon lines.
    fake(|f| f.node = Some(node(14, 2, 11)));
    client::read_node();
    assert_eq!(client::toggle_weapon_line(), None);
    fake(|f| f.node = Some(node(2, 1, 12)));
    client::read_node();
    client::read_node();
    assert_eq!(client::toggle_weapon_line(), None);
    let mut steps = [client::Entry::EMPTY; client::MAX_STEPS];
    assert_eq!(client::weapon_line(14, 2, &mut steps), 3, "levels 2 to 4 of a weapon owned at level 1");
    assert_eq!(client::weapon_line(14, 6, &mut steps), 4, "number 2's levels 1 and 2, then levels 1 to 3");
    assert_eq!(client::weapon_line(14, 7, &mut steps), 3, "the forge at level 4, then 5 and 6: no derive");
    assert_eq!(steps[0].key, key(0, 14, 7, 3), "the line starts with the forge");

    // 2. The armor piece under the cursor: added, refused while protected, then removed.
    assert_eq!(client::toggle_armor_piece(), None, "no armor row");
    let vest = entry(key(0, 2, 1, 0), 202);
    fake(|f| f.piece = Some(vest));
    assert_eq!(client::toggle_armor_piece(), Some(Toggle::Added));
    fake(|f| {
        f.protected.insert(vest.key);
    });
    assert_eq!(client::toggle_armor_piece(), Some(Toggle::Refused));
    fake(|f| {
        f.protected.clear();
    });
    assert_eq!(client::toggle_armor_piece(), Some(Toggle::Removed));
    fake(|f| assert_eq!(f.sounds, [client::SOUND_ACCEPT, client::SOUND_DENY, client::SOUND_CANCEL]));

    // 3. A set: the four pieces set 1 has, then nothing more once they are listed.
    assert_eq!(client::add_armor_set(1), 4);
    assert_eq!(client::add_armor_set(1), 0);
    assert!(fake(|f| f.listed.contains(&key(0, 5, 1, 0)) && !f.listed.contains(&key(0, 3, 1, 0))));

    let long = client::Entry::new(3, &[(1, 1); 6], &"x".repeat(60));
    assert_eq!((long.name[46], long.name[47], long.counts), (b'x', 0, [1; 4]), "cut at 47 bytes and four materials");
    assert_eq!(client::key(0, 14, 59, 1), key(0, 14, 59, 1));
}

/// The table's entries in `api::Api`'s order, in `API.md`'s header, the book's record page, the C header and the Rust example.
#[test]
fn every_copy_of_the_table_has_the_same_entries() {
    let file = |path: &str| std::fs::read_to_string(format!("{}/../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let entries = [
        "add", "remove", "sync", "search", "smithy_node", "weapon_owned", "weapon_step", "weapon_parent", "smithy_sound",
        "target", "protected", "smithy_entry", "armor_piece",
    ];
    let c_table = |text: &str| {
        let table = &text[..text.find("} WishFinderApi;").unwrap()];
        let table = &table[table.rfind("typedef struct {").unwrap()..];
        table
            .match_indices("(*")
            .map(|(at, _)| table[at + 2..].split(')').next().unwrap().trim_end_matches('_').to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(c_table(&file("API.md")), entries, "API.md");
    assert_eq!(c_table(&file("book/src/records/api.md")), entries, "book/src/records/api.md");
    let header = file("examples/cpp/wishfinder.h");
    assert_eq!(c_table(&header), entries, "wishfinder.h");
    assert!(header.contains(&format!("#define WISHFINDER_API_VERSION {VERSION}u")));
    assert!(file("examples/cpp/example.cpp").contains("extern \"C\" void wishfinder_on_register(const WishFinderApi *api)"));
    let rust = file("examples/rust/wishfinder_client.rs");
    let rust = &rust[rust.find("pub struct Api {").unwrap()..];
    let rust = &rust[..rust.find('}').unwrap()];
    let fields: Vec<&str> = rust.lines().skip(1).filter_map(|l| l.trim().strip_prefix("pub ")?.split(':').next()).collect();
    assert_eq!(fields[0], "version");
    assert_eq!(fields[1..], entries, "wishfinder_client.rs");
    assert!(file("API.md").contains(&format!("// version {VERSION} (r142)")), "API.md names the version");
}
