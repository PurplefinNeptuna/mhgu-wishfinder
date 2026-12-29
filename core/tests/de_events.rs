//! Tests for `de_events`: Definitive Edition's event quest IDs from a file built here in its layout.
use wishfinder_core::{de_events::de_events, quest_build::Romfs};

struct File(Vec<u8>);
impl Romfs for File {
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
        let at = offset as usize;
        let Some(bytes) = self.0.get(at..at + out.len()).filter(|_| path == "mhgu_de/events.bin") else { return false };
        out.copy_from_slice(bytes);
        true
    }
    fn inflate(&mut self, _: &[u8], _: &mut [u8]) -> bool {
        false
    }
}

fn file(count: u32, quests: &[u32]) -> File {
    let mut bytes = b"MH4P\x01\0\x02\0".to_vec();
    bytes.resize(0x20, 0);
    let mut chunk = count.to_le_bytes().to_vec();
    for quest in quests {
        chunk.extend_from_slice(&quest.to_le_bytes());
        chunk.extend_from_slice(&[7; 12]);
    }
    for (tag, at, size) in [(b"NAME", 0x38, 0), (b"EVTQ", 0x38, chunk.len() as u32)] {
        bytes.extend_from_slice(tag);
        bytes.extend_from_slice(&u32::to_le_bytes(at));
        bytes.extend_from_slice(&u32::to_le_bytes(size));
    }
    bytes.extend_from_slice(&chunk);
    File(bytes)
}

#[test]
fn the_files_event_quests_are_read_in_order() {
    assert_eq!(de_events(&mut file(3, &[1_010_001, 301, 1_010_113])), [1_010_001, 1_010_113], "301 is no event quest");
}

#[test]
fn a_missing_or_broken_file_gives_none() {
    assert!(de_events(&mut File(Vec::new())).is_empty());
    assert!(de_events(&mut file(u32::MAX, &[1_010_001])).is_empty(), "a count past the chunk");
    let mut cut = file(2, &[1_010_001, 1_010_002]);
    cut.0.truncate(cut.0.len() - 14);
    assert!(de_events(&mut cut).is_empty(), "a file that ends early");
}
