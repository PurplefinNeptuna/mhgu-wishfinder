//! Host check: whether a dumped RomFS's English text is a Korean patch's, as the plugin decides it
//! (`imitation::korean`; `std::fs` and the system zlib stand in for `nn::fs` and the SDK's zlib). Prints true or false.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    os::raw::{c_int, c_ulong},
    path::PathBuf,
};
use wishfinder_core::{imitation, quest_build::Romfs};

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
    let Some(romfs) = std::env::args().nth(1) else {
        eprintln!("usage: korean ROMFS");
        std::process::exit(2);
    };
    println!("{}", imitation::korean(&mut Dump(PathBuf::from(romfs).join("nativeNX"))).expect("CommonMsg_eng"));
}
