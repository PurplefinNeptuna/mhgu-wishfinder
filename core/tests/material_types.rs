//! Material types: what the player owns toward each, and the type each recipe asks for.
mod support;
use support::entry;
use wishfinder_core::material_types::*;
use wishfinder_core::store::{KIND_CRAFT, KIND_UPGRADE, Material, Need, Store, key};
use wishfinder_core::text::{self, List, Settings};

const ORE: u16 = TYPE | 1;
const STONE: u16 = TYPE | 2;

/// Types 0 to 2, and items `(item, value, types)`.
fn types(items: &[(usize, u8, &[u16])]) -> Types {
    let mut data = [0; TYPE_BYTES * 3];
    data[TYPE_BYTES + 4] = 7;
    data[TYPE_BYTES + 8..TYPE_BYTES + 11].copy_from_slice(&[9, 3, 1]);
    let mut records = vec![0; ITEM_BYTES * 400];
    for &(item, value, fits) in items {
        let record = &mut records[item * ITEM_BYTES..];
        record[0x24] = value;
        for (slot, number) in fits.iter().enumerate() {
            record[0x26 + slot * 2..0x28 + slot * 2].copy_from_slice(&number.to_le_bytes());
        }
    }
    Types::read(&data, &records)
}
fn need(item: u16, count: u32) -> Need {
    Need { item, count }
}

#[test]
fn the_tables_read_as_the_game_lays_them_out() {
    let types = types(&[(318, 1, &[1, 2]), (320, 0, &[1]), (321, 5, &[1, 1])]);
    assert_eq!(types.get(1), Some(TypeData { text: 7, icon: 9, color: 3, level: 1 }));
    assert_eq!(types.get(3), None);
    assert_eq!(types.fitting(1), [(318, 1), (321, 5)], "no worthless item, none twice");
    assert_eq!(types.fitting(2), [(318, 1)]);
}
/// Iron Ore wanted itself and as Ore: 8 owned, 5 for its own need, so 3 count as Ore.
#[test]
fn a_piece_an_item_needs_gives_no_points() {
    let types = types(&[(318, 1, &[1])]);
    let have = |item: u16| if item == 318 { 8 } else { 0 };
    assert_eq!(types.owned(&[need(318, 5), need(ORE, 10)], have), [8, 3]);
    assert_eq!(types.owned(&[need(318, 9), need(ORE, 10)], have), [8, 0]);
    assert_eq!(types.owned(&[need(ORE, 10)], have), [8]);
}
#[test]
fn a_piece_fitting_two_types_counts_for_one() {
    let types = types(&[(318, 2, &[1, 2]), (319, 2, &[1])]);
    // Four points of 319 cover Ore, so every 318 is left for Stone.
    let have = |item: u16| if matches!(item, 318 | 319) { 2 } else { 0 };
    assert_eq!(types.owned(&[need(ORE, 4), need(STONE, 4)], have), [4, 4]);
    // One piece short: Ore first, then what is left.
    assert_eq!(types.owned(&[need(ORE, 5), need(STONE, 4)], have), [6, 2]);
    // Points past every need stay on the first type.
    assert_eq!(types.owned(&[need(ORE, 1), need(STONE, 1)], have), [6, 2]);
}
#[test]
fn a_recipe_type_is_found_by_key() {
    let mut costs = Costs::default();
    costs.add(KIND_UPGRADE, 14, 6, 2, (1, 10));
    costs.add(KIND_UPGRADE, 0, 798, 3, (2, 60));
    costs.add(KIND_CRAFT, 2, 798, 1, (1, 5));
    for (number, cost) in [(0, (1, 5)), (7, (0, 5)), (7, (1, 0))] {
        costs.add(KIND_CRAFT, 2, number, 1, cost);
    }
    costs.sort();
    assert_eq!(costs.len(), 3, "no number, type or points: no cost");
    assert_eq!(costs.get(key(KIND_UPGRADE, 14, 6, 1)), Some(Material { item: ORE, count: 10 }));
    assert_eq!(costs.get(key(KIND_UPGRADE, 14, 6, 2)), None);
    // Every armor kind shares the upgrade table; a craft keeps its own kind.
    for category in 1..=5 {
        assert_eq!(costs.get(key(KIND_UPGRADE, category, 798, 2)), Some(Material { item: STONE, count: 60 }));
    }
    assert_eq!(costs.get(key(KIND_UPGRADE, 0, 798, 2)), None, "a mod's own key names no equipment");
    assert!(costs.get(key(KIND_CRAFT, 2, 798, 0)).is_some() && costs.get(key(KIND_CRAFT, 3, 798, 0)).is_none());
}
#[test]
fn a_type_is_added_up_and_saved_with_its_entry() {
    let step = key(KIND_UPGRADE, 14, 6, 1);
    let mut store = Store::default();
    store.add(entry(step, &[(318, 5)], "Step"));
    let mut costs = Costs::default();
    costs.add(KIND_UPGRADE, 14, 6, 2, (1, 10));
    costs.fill(&mut store.entries);
    let needs = |store: &Store| store.needs().iter().map(|n| (n.item, n.count)).collect::<Vec<_>>();
    assert_eq!(needs(&store), [(318, 5), (ORE, 10)]);
    let list = List { entries: store.entries.clone(), ..List::default() };
    let file = text::format(&Settings::DEFAULT, &[list, List::default(), List::default()]);
    assert!(file.contains(&format!("type = {step:08X} 1:10\n")), "{file}");
    let read = |file: &str| Store { entries: text::parse(file).1[0].entries.clone(), ..Store::default() };
    assert_eq!(needs(&read(&file)), [(318, 5), (ORE, 10)]);
    // A damaged line leaves the entry without a type.
    for bad in ["0:10", "1:0", "40000:10", "1", "x:10"] {
        assert_eq!(needs(&read(&file.replace("1:10", bad))), [(318, 5)], "{bad}");
    }
}
