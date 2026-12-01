//! Host check: run the plugin's quest table builder over a dumped RomFS and write its bytes, so
//! `tests/quest_build.py` can compare them with `scripts/generate_quests.py`'s. The plugin reads
//! the same files through `nn::fs` and unpacks them with the game's `nn::util::DecompressZlib`;
//! here `std::fs` and the system zlib stand in for those two.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::raw::{c_int, c_ulong},
    path::PathBuf,
};
use wishfinder_core::quest_build::{Builder, QUEST_DIR, Romfs};

#[link(name = "z")]
unsafe extern "C" {
    fn uncompress(dest: *mut u8, dest_len: *mut c_ulong, source: *const u8, source_len: c_ulong) -> c_int;
}

struct Dump(PathBuf);

impl Romfs for Dump {
    fn read(&mut self, path: &str, offset: u32, out: &mut [u8]) -> bool {
        let Ok(mut f) = File::open(self.0.join(path)) else { return false };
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
        eprintln!("usage: build_quests ROMFS OUTPUT");
        std::process::exit(2);
    };
    let root = PathBuf::from(romfs).join("nativeNX");
    let names = std::fs::read_dir(root.join(QUEST_DIR))
        .expect("quest directory")
        .map(|e| e.expect("directory entry").file_name().into_string().expect("UTF-8 name"));
    let packages = std::fs::read_dir(root.join(wishfinder_core::quest_build::DE_DIR))
        .map(|d| d.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut builder = Builder::new(names).with_de_packages(packages);
    let mut fs = Dump(root);
    let mut steps = 0;
    while !builder.step(&mut fs, 8).unwrap_or_else(|e| panic!("{}", e.message())) {
        steps += 1;
    }
    let table = builder.finish(&mut fs).unwrap_or_else(|e| panic!("{}", e.message()));
    std::fs::write(&output, &table).expect("write output");
    println!(
        "{} quest files in {} steps, {} skipped, {} bytes",
        builder.total(),
        steps + 1,
        builder.skipped,
        table.len()
    );
}
