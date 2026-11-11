//! Host check: the plugin's weapon step builder over a dump's `nativeNX/table/` files, written out so
//! `./build.sh test` can compare it with `weaponPath.bin` from `scripts/generate_weapon_path.py`. The
//! plugin reads the same records from the tables the game has loaded; here they come from the files
//! those tables are loaded from (the loose files equal `arc/facility/blacksmith.arc` and
//! `loc/arc/resident.arc`'s entries, all 47).
use std::path::Path;
use wishfinder_core::weapon_build::{ARMOR_TYPES, ArmorCreate, Create, Process, TABLES, Weapons, build};

/// The records after an `{f32 version, u32 count}` head, each `size` bytes.
fn records(path: &Path, size: Option<usize>) -> Vec<Vec<u8>> {
    let data = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let count = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
    let size = size.unwrap_or((data.len() - 8) / count);
    assert_eq!(data.len(), 8 + size * count, "{}", path.display());
    data[8..].chunks_exact(size).map(<[u8]>::to_vec).collect()
}
fn u16_at(r: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([r[at], r[at + 1]])
}
fn items(r: &[u8], at: usize, stride: usize) -> [(u16, u8); 4] {
    core::array::from_fn(|k| (u16_at(r, at + k * stride), r[at + k * stride + 2]))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(romfs), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: build_weapon_path ROMFS OUTPUT");
        std::process::exit(2);
    };
    let dir = Path::new(&romfs).join("nativeNX/table");
    let weapons: [Weapons; 14] = core::array::from_fn(|i| {
        let t = format!("{:02}", TABLES[i]);
        Weapons {
            create: records(&dir.join(format!("weaponCreateW{t}.wcd")), Some(38))
                .iter()
                .map(|r| Create { level: u16_at(r, 0), number: u16_at(r, 2), items: items(r, 6, 4) })
                .collect(),
            process: records(&dir.join(format!("weaponProcessW{t}.wpd")), Some(32))
                .iter()
                .map(|r| Process { number: u16_at(r, 0), level: u16_at(r, 2), items: items(r, 4, 3) })
                .collect(),
            // The record's last ten bytes are its five {mDeriveLv, mDeriveID} pairs.
            derive: records(&dir.join(format!("weapon{t}BaseData.w{t}d")), None)
                .iter()
                .map(|r| {
                    let tail = &r[r.len() - 10..];
                    core::array::from_fn(|k| (tail[k * 2], tail[k * 2 + 1]))
                })
                .collect(),
        }
    });
    let armor: [Vec<ArmorCreate>; ARMOR_TYPES] = core::array::from_fn(|p| {
        records(&dir.join(format!("armorCreateA0{p}.acrd")), Some(42))
            .iter()
            .map(|r| ArmorCreate { numbers: core::array::from_fn(|k| u16_at(r, k * 2)), items: items(r, 10, 4) })
            .collect()
    });
    let table = build(&weapons, &armor).unwrap_or_else(|e| panic!("{}", e.message()));
    std::fs::write(&output, &table).expect("write output");
    println!("{} bytes", table.len());
}
