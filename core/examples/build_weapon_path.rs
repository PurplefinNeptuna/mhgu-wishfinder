//! Host check: the plugin's weapon step builder over a dump's `arc/facility/blacksmith.arc` and
//! `loc/arc/resident.arc`, the archives the game loads the Smithy tables from, written out so
//! `./build.sh test` can compare it with `weaponPath.bin` from `scripts/generate_weapon_path.py`
//! (which reads the loose `nativeNX/table/` copies of the same 48 entries). The plugin reads them
//! through `nn::fs` and the game's `nn::util::DecompressZlib`; `std::fs` and the system zlib stand in.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::raw::{c_int, c_ulong},
    path::PathBuf,
};
use wishfinder_core::{quest_build::Romfs, weapon_build::FromFiles};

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
        eprintln!("usage: build_weapon_path ROMFS OUTPUT");
        std::process::exit(2);
    };
    let mut fs = Dump(PathBuf::from(romfs).join("nativeNX"));
    let mut files = FromFiles::default();
    let mut steps = 0;
    while !files.step(&mut fs, 8).unwrap_or_else(|e| panic!("{}", e.message())) {
        steps += 1;
    }
    let (table, skipped, costs) = files.finish().unwrap_or_else(|e| panic!("{}", e.message()));
    println!("skipped: {skipped:?}");
    println!("{} recipes with a material type", costs.len());
    std::fs::write(&output, &table).expect("write output");
    println!("{} table entries in {} steps, {} bytes", files.total(), steps + 1, table.len());
}
