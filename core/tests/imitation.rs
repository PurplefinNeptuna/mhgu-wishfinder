//! Tests for `wishfinder_core::imitation`.
use wishfinder_core::imitation::*;
use wishfinder_core::{
    quest_build::{ArcTable, Fingerprint, Romfs, arc_table, arc_unpack},
    texture::{Cut, Rect, rect},
};
#[test]
fn a_saved_copy_reads_back_only_whole_and_for_its_fingerprint() {
    let places = pack(&[(48, 48); PIECES]).unwrap().try_into().unwrap();
    let atlas = Atlas { pixels: (0..ATLAS_WIDTH * ATLAS_HEIGHT * 4).map(|i| i as u8).collect(), places };
    let list = |s: &[&str]| s.iter().map(|s| String::from(*s)).collect::<Vec<_>>();
    let names = Names {
        weapons: list(&["Bone Staff", "刀"]),
        items: list(&[]),
        common: list(&["%dz"]),
        menu: list(&["Manual"]),
        quests: list(&["A", "B"]),
    };
    let bytes = cache_bytes(7, &atlas, &names);
    let (back, back_names) = from_cache(&bytes, 7).unwrap();
    assert!(back.pixels == atlas.pixels && back.places == atlas.places && back_names == names);
    assert!(from_cache(&bytes, 8).is_none());
    assert!(from_cache(&bytes[..bytes.len() - 1], 7).is_none());
    assert!(from_cache(&[bytes.as_slice(), &[0]].concat(), 7).is_none());
    let sizes = |n| vec![(String::from("eng/arc/resident_eng.arc"), n)];
    assert_ne!(fingerprint("eng", &sizes(1)), fingerprint("eng", &sizes(2)));
    assert_ne!(fingerprint("eng", &sizes(1)), fingerprint("fre", &sizes(1)));
}
#[test]
fn every_piece_fits_the_atlas_once_in_piece_order() {
    let mut sizes: Vec<(Piece, Rect)> = SOURCES.iter().flat_map(|(_, _, p)| p.iter().copied()).collect();
    assert_eq!(sizes.len(), PIECES);
    sizes.sort_by_key(|(p, _)| *p as usize);
    assert!(sizes.iter().enumerate().all(|(i, (p, _))| *p as usize == i));
    let places = pack(&sizes.iter().map(|(_, r)| (r.w, r.h)).collect::<Vec<_>>()).unwrap();
    for (i, a) in places.iter().enumerate() {
        assert!(a.x + a.w <= ATLAS_WIDTH && a.y + a.h <= ATLAS_HEIGHT);
        for b in &places[i + 1..] {
            assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} {b:?}");
        }
    }
}
#[test]
fn a_gmd_string_by_index() {
    let mut gmd = vec![0u8; 0x28];
    gmd[..4].copy_from_slice(b"GMD\0");
    gmd[0x18..0x1c].copy_from_slice(&3u32.to_le_bytes());
    let text = "%dz\0Insect Glaive\0刀\0".as_bytes();
    gmd[0x20..0x24].copy_from_slice(&(text.len() as u32).to_le_bytes());
    gmd.extend_from_slice(text);
    assert_eq!(gmd_string(&gmd, 1), Some("Insect Glaive"));
    assert_eq!(gmd_string(&gmd, 2), Some("刀"));
    assert_eq!(gmd_string(&gmd, 3), None);
    assert_eq!(gmd_string(&gmd[1..], 0), None);
}
