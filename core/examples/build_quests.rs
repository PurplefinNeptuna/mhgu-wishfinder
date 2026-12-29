//! Host check: run the plugin's quest table builder over a dumped RomFS and write its bytes, so
//! `tests/quest_build.py` can compare them with `scripts/generate_quests.py`'s. The plugin reads
//! the same files through `nn::fs` and unpacks them with the game's `nn::util::DecompressZlib`;
//! here `std::fs` and the system zlib stand in for those two.
//!
//! `--layer DIR` puts another RomFS over the dump, as a mod's files are (Definitive Edition's). It prints the event
//! quests that mod adds, one `event` line each.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::raw::{c_int, c_ulong},
    path::PathBuf,
};
use wishfinder_core::{
    quest_build::{Builder, QUEST_DIR, Romfs},
    quest_spawns,
};

#[link(name = "z")]
unsafe extern "C" {
    fn uncompress(dest: *mut u8, dest_len: *mut c_ulong, source: *const u8, source_len: c_ulong) -> c_int;
}

/// RomFS roots, the top layer first: a file is read from the first root that has it.
struct Dump(Vec<PathBuf>);

impl Romfs for Dump {
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
        let Some(mut f) = self.0.iter().find_map(|root| File::open(root.join(path)).ok()) else { return false };
        f.seek(SeekFrom::Start(offset as u64)).is_ok() && f.read_exact(out).is_ok()
    }
    fn inflate(&mut self, packed: &[u8], out: &mut [u8]) -> bool {
        let mut len = out.len() as c_ulong;
        // SAFETY: both buffers are valid for the lengths passed; zlib writes at most `len` bytes.
        let status = unsafe { uncompress(out.as_mut_ptr(), &mut len, packed.as_ptr(), packed.len() as c_ulong) };
        status == 0 && len as usize == out.len()
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(romfs), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: build_quests ROMFS OUTPUT [--layer ROMFS]...");
        std::process::exit(2);
    };
    let mut roots = vec![PathBuf::from(romfs).join("nativeNX")];
    while let Some(flag) = args.next() {
        let value = args.next().expect("a value after the flag");
        match flag.as_str() {
            "--layer" => roots.insert(0, PathBuf::from(value).join("nativeNX")),
            _ => panic!("unknown flag {flag}"),
        }
    }
    let list = |dir: &str| {
        let names = roots.iter().filter_map(|root| std::fs::read_dir(root.join(dir)).ok());
        names.flatten().filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>()
    };
    let builder = Builder::new(list(QUEST_DIR)).with_de_packages(list(wishfinder_core::quest_build::DE_DIR));
    let listed = roots.iter().find_map(|root| std::fs::read(root.join(quest_spawns::FILE)).ok());
    let spawns = listed.and_then(|bytes| quest_spawns::parse(&bytes));
    let mut fs = Dump(roots);
    let mut builder = builder.with_spawns(spawns.unwrap_or_default());
    let mut steps = 0;
    while !builder.step(&mut fs, 8).unwrap_or_else(|e| panic!("{}", e.message())) {
        steps += 1;
    }
    let table = builder.finish(&mut fs).unwrap_or_else(|e| panic!("{}", e.message()));
    std::fs::write(&output, &table).expect("write output");
    wishfinder_core::de_events::de_events(&mut fs).iter().for_each(|quest| println!("event {quest}"));
    println!(
        "{} quest files in {} steps, {} skipped, {} mismatched, {} bytes",
        builder.total(),
        steps + 1,
        builder.skipped,
        builder.mismatched,
        table.len()
    );
}
