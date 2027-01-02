//! Tests for `wishfinder_core::part_names`.
use wishfinder_core::{
    part_names::{Expansion::*, *},
    quest_words::{Word, how},
    ways::BREAK,
};

/// Large monsters' IDs: a species byte and a variant, 0 to 15.
fn monsters() -> impl Iterator<Item = u16> {
    (0..0x1000).filter(|id| id & 0xff != 0)
}
#[test]
fn an_expansion_reads_only_its_own_list_then_the_games() {
    for id in monsters() {
        let game = game::parts(id).unwrap_or(&[]);
        assert_eq!(parts(None, id), game, "{id:#x}");
        assert_eq!(parts(DefinitiveEdition, id), definitive_edition::parts(id).unwrap_or(game), "{id:#x}");
        assert_eq!(parts(Umhguex, id), umhguex::parts(id).unwrap_or(game), "{id:#x}");
    }
}
#[test]
fn the_lists_hold_their_own_monsters() {
    // Dalamadur and Rukodiora, each beside the other mod and without one.
    assert_eq!([None, DefinitiveEdition, Umhguex].map(|mod_| parts(mod_, 0x5a).len()), [0, 4, 0]);
    assert_eq!([None, DefinitiveEdition, Umhguex].map(|mod_| parts(mod_, 0xa8).len()), [0, 0, 3]);
    // Great Jaggi is 0x5d in one and 0x35 in the other.
    assert_eq!((parts(DefinitiveEdition, 0x5d), parts(Umhguex, 0x35)), (&[Word::Head][..], &[Word::Head][..]));
    assert!(parts(Umhguex, 0x5d).is_empty() && parts(DefinitiveEdition, 0x35).is_empty());
}
/// Shogun Ceanataur's three shells, Valstrax's back, and Ahtal-Neset's chest and the two pieces on its back.
#[test]
fn breaks_without_a_part_record_are_named() {
    for expansion in [None, DefinitiveEdition, Umhguex] {
        let part = |monster, n| how(expansion, monster, BREAK + n).1;
        for n in 1..=3 {
            assert!(part(0x14, n) == Word::Shell && part(0x414, n) == Word::Shell);
        }
        assert!(part(0x56, 2) == Word::Back && part(0x57, 1) == Word::Chest);
        assert!(part(0x57, 4) == Word::Back && part(0x57, 5) == Word::Back);
    }
}
/// Every break that pays a reward in umhguex beta 0.0.5, by monster.
#[test]
fn umhguex_monsters_name_every_break() {
    let breaks: [(u16, &[u16]); 9] = [
        (0x28, &[1, 2]),
        (0x29, &[1, 2, 3]),
        (0x35, &[1]),
        (0x36, &[1]),
        (0x3b, &[1]),
        (0xa8, &[1, 2, 3]),
        (0xaa, &[1, 2, 3, 4, 5]),
        (0xab, &[1, 3, 4]),
        (0xac, &[1]),
    ];
    for (monster, numbers) in breaks {
        for &n in numbers {
            assert!(how(Umhguex, monster, BREAK + n).1 != Word::Break, "{monster:#x} break {n}");
        }
    }
    assert!(how(Umhguex, 0xaa, BREAK + 5).1 == Word::HindLegs && how(Umhguex, 0x29, BREAK + 1).1 == Word::Body);
}
#[test]
fn a_number_no_mod_has_reads_the_games_list() {
    assert_eq!([0, 1, 2, 3, 255].map(Expansion::from_u8), [None, DefinitiveEdition, Umhguex, None, None]);
}
