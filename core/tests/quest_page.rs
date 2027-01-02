//! Tests for `wishfinder_core::quest_page` and `quest_words`.
use wishfinder_core::{letters::width, quest_page::*, quest_words::*, quests::*, ways::*};

const WIDE: Screen = Screen { lines: 11, width: 5000.0 };
fn way(need: u16, source: usize, how: u16, percent: u8, monster: u16, areas: u128) -> Way {
    Way { need, source: source as u8, how, percent, monster, areas, chance: 0 }
}
fn material(id: u16) -> Material {
    Material { name: format!("Item {id}"), owned: 1, needed: 3 }
}
fn monster(id: u16) -> Option<String> {
    let name = [(0x1, "Rathian"), (0x17, "Rajang"), (0x56, "Ahtal-Ka"), (0x101b, "Zamite"), (0x5a, "Dalamadur")];
    name.iter().find(|n| n.0 == id).map(|n| n.1.to_string())
}
fn show(ways: &[Way], screen: Screen) -> Vec<String> {
    pages(ways, screen, &Words::ENGLISH, material, monster)
}
#[test]
fn every_way_has_its_own_wording() {
    let ways = [
        way(1, GUARANTEED, 0, 100, 0, 0),
        way(2, REWARD, 0, 12, 0, 0),
        way(2, LARGE_MONSTER, BREAK + 1, 68, 0x17, 0),
        // A break with no known part.
        way(2, LARGE_MONSTER, BREAK + 5, 40, 0x56, 0),
        way(2, LARGE_MONSTER, BREAK + 4, 30, 0x5a, 0),
        way(2, LARGE_MONSTER, SEVERED, 9, 0x2c, 0),
        Way { chance: 35, ..way(2, LARGE_CHANCE, TAIL, 5, 0x1, 0) },
    ];
    let expected = "Item 1 1/3\r\n  Reward (100%)\r\nItem 2 1/3\r\n  Reward (12%)\r\n  Rajang: break Horn (68%)\r\n  \
                    Ahtal-Ka: break (40%)\r\n  Dalamadur: break Claws (30%)\r\n  Monster: break Head (9%)\r\n  \
                    Rathian (Intruder 35%): sever Tail (5%)";
    assert_eq!(show(&ways, WIDE), [expected]);
    let ways = [
        way(3, SMALL_MONSTER, BODY, 40, 0x101b, 0b1100),
        way(3, SMALL_MONSTER, DROP, 7, 0x101b, 0b10),
        way(3, SMALL_MONSTER, SHED, 6, 0x101b, 0),
        way(3, LARGE_MONSTER, CAPTURE, 20, 0x17, 0),
        way(3, LARGE_MONSTER, FRENZY, 60, 0x17, 0),
        way(3, GATHERING, 0, 35, 0, 0b1010_0100),
        way(3, FISHING, 0, 8, 0, 0b11),
        way(3, FISHING, 1, 100, 0, 1 << 3),
        way(3, GATHERING, 0, 2, 0, 0),
        way(3, SECRET_GATHERING, 0, 90, 0, 1 << 9),
    ];
    let expected = "Item 3 1/3\r\n  Zamite: carve (40%) - Areas 2, 3\r\n  Zamite: shiny drop (7%) - Area 1\r\n  \
                    Zamite: shed (6%)\r\n  Rajang: capture (20%)\r\n  Rajang: frenzy (60%)\r\n  \
                    Gathering (35%): Areas 2, 5, 7\r\n  Fishing (8%): Camp, Area 1\r\n  \
                    Fishing with Item 264 (100%): Area 3\r\n  Gathering (2%)\r\n  \
                    Gathering (90%): Secret area";
    assert_eq!(show(&ways, WIDE), [expected]);
}
/// Shogun Ceanataur's three shells, Valstrax's back, and Ahtal-Neset's chest and the two pieces on its back.
#[test]
fn breaks_without_a_part_record_are_named() {
    for n in 1..=3 {
        assert!(how(0x14, BREAK + n).1 == Word::Shell && how(0x414, BREAK + n).1 == Word::Shell);
    }
    assert!(how(0x56, BREAK + 2).1 == Word::Back && how(0x57, BREAK + 1).1 == Word::Chest);
    assert!(how(0x57, BREAK + 4).1 == Word::Back && how(0x57, BREAK + 5).1 == Word::Back);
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
            assert!(how(monster, BREAK + n).1 != Word::Break, "{monster:#x} break {n}");
        }
    }
    assert!(how(0xaa, BREAK + 5).1 == Word::HindLegs && how(0x29, BREAK + 1).1 == Word::Body);
}
#[test]
fn the_same_line_shows_once() {
    // Nakarkos's left and right blowholes.
    let ways = [way(1, LARGE_MONSTER, BREAK + 1, 50, 0x54, 0), way(1, LARGE_MONSTER, BREAK + 2, 50, 0x54, 0)];
    assert_eq!(show(&ways, WIDE), ["Item 1 1/3\r\n  Monster: break Blowholes (50%)"]);
}
#[test]
fn a_material_stays_on_one_page_when_it_fits() {
    let many = |need, n| (0..n).map(move |i| way(need, REWARD, 0, i + 1, 0, 0));
    // 6, 6 and 5 lines: the last fits under the first.
    let ways: Vec<Way> = many(1, 5).chain(many(2, 5)).chain(many(3, 4)).collect();
    let pages = show(&ways, WIDE);
    assert_eq!(pages.iter().map(|p| p.lines().count()).collect::<Vec<_>>(), [11, 6]);
    assert!(pages[0].contains("\r\nItem 3 1/3\r\n") && pages[1].starts_with("Item 2 1/3\r\n"));
    // 26 lines do not fit on any page: each page it takes starts with its name.
    let pages = show(&many(1, 25).collect::<Vec<_>>(), WIDE);
    assert_eq!(pages.iter().map(|p| p.lines().count()).collect::<Vec<_>>(), [11, 11, 6]);
    assert!(pages.iter().all(|p| p.starts_with("Item 1 1/3\r\n  Reward (")));
    assert!(show(&[], WIDE).is_empty());
}
#[test]
fn long_lines_wrap_inside_the_screen() {
    let ways = [way(1, GATHERING, 0, 35, 0, 0b0111_1111_1111_1110)];
    assert_eq!(
        show(&ways, INFO),
        ["Item 1 1/3\r\n  Gathering (35%): Areas 1, 2, 3, 4, 5, 6, 7, 8,\r\n    9, 10, 11, 12, 13, 14"]
    );
    let chinese = "此任務無法獲得願望清單中的素材。此任務無法獲得願望清單中的素材。";
    let page = &note(chinese, INFO)[0];
    assert_eq!(page.replace("\r\n  ", ""), chinese);
    assert!(page.lines().all(|l| width(l, 22.0, false) <= 410.0), "{page}");
    // The Korean patch's font has wider digits.
    let korean = &note("채집 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15", INFO)[0];
    assert!(korean.lines().count() == 2 && korean.lines().all(|l| width(l, 22.0, true) <= 410.0), "{korean}");
}
#[test]
fn a_line_that_fits_is_not_wrapped() {
    // Lines of a page seen in play, which has room for each in Quest Info.
    for line in ["shiny drop (23%)", "break Back (50%)", "sever Tail (55%)", "capture (20%)"] {
        let text = format!("Diablos (Intruder 18%): {line}");
        assert_eq!(note(&text, INFO), [text]);
    }
    let long = "Savage Deviljho (Intruder 11%): shiny drop (23%)";
    assert_eq!(note(long, INFO), ["Savage Deviljho (Intruder 11%): shiny drop\r\n  (23%)"]);
}
#[test]
fn the_text_for_the_game_ends_at_a_whole_character() {
    let mut out = [0xffu8; 12];
    fill(&mut out, &["<a>", "願望清單", "</a>"]);
    // 11 bytes of room: the tag and two 3-byte characters; what is left of the room takes the closing tag's start.
    assert_eq!(&out[..12], "<a>願望</\0".as_bytes());
    let mut exact = [0xffu8; 6];
    fill(&mut exact, &["ab", "c"]);
    assert_eq!(&exact[..4], b"abc\0");
    fill(&mut [], &["ab"]);
    let mut one = [0xffu8; 1];
    fill(&mut one, &["ab"]);
    assert_eq!(one, [0]);
}
#[test]
fn each_word_sits_at_its_index() {
    let keys = [
        (Word::Percent, "quest.percent"),
        (Word::FishingBait, "quest.fishing_bait"),
        (Word::Areas, "quest.areas"),
        (Word::BreakPart, "quest.break_part"),
        (Word::Back, "part.back"),
        (Word::Head, "part.head"),
        (Word::TopFin, "part.top_fin"),
        (Word::Wings, "part.wings"),
    ];
    for (word, key) in keys {
        assert_eq!(WORDS[word as usize].0, key);
    }
    // The names in the enum are the names in the keys.
    for i in Word::Back as usize..WORDS.len() {
        assert!(WORDS[i].0.starts_with("part.") && WORDS[i].1.replace(' ', "_").to_lowercase() == WORDS[i].0[5..]);
    }
}
#[test]
fn breaks_are_named_by_monster() {
    let part = |monster, n| how(monster, BREAK + n);
    assert_eq!(part(0x1, 2), (Word::Break, Word::Wings));
    assert_eq!(part(0x101, 2), part(0x1, 2), "a variant breaks its base monster's parts");
    assert_eq!((part(0x47, 1).1, part(0x547, 1).1), (Word::Feelers, Word::Head), "except Chaotic Gore Magala");
    assert_eq!(part(0x1001, 1), (Word::Break, Word::Break), "a small monster is not its number's large one");
    assert_eq!(part(0x1, 5), (Word::Break, Word::Break), "a break it does not have");
    let severed = [0x2c, 0x42d, 0x407].map(|monster| how(monster, SEVERED).1);
    assert_eq!(severed, [Word::Head, Word::Jaw, Word::Horn]);
}
