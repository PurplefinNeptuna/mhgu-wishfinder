use std::env;
// Supply native linker flags and the version label.
fn main() {
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg=-T{dir}/link/switch32.ld");
    println!("cargo:rustc-link-arg=-Wl,--build-id=sha1");
    println!("cargo:rerun-if-changed=link/switch32.ld");
    println!("cargo:rerun-if-env-changed=WISHFINDER_VERSION");
    println!(
        "cargo:rustc-env=WISHFINDER_VERSION={}",
        env::var("WISHFINDER_VERSION").unwrap()
    );
}
