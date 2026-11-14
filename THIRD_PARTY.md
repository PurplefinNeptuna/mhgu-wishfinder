# Development provenance

- forge-rs 1.5.0, revision `d1865b68e9b194eb3eacc8bd71bbf601a5fac63e`,
  https://github.com/Fexty12573/forge-rs. Vendored source and MIT license are unchanged.
- Forge native Hook declaration matches the maintained 1.5.0 ordinary-hook API;
  https://github.com/Fexty12573/forge, Fexty's fork of Jeffi's original Forge.
  Its copied header supplies the independent compiler layout fixture, not a second
  hook implementation.
- `src/svc.S` derives from libnx ARM32 syscall wrappers, licensed MIT by the
  Hydrosphere Developers; https://github.com/switchbrew/libnx. Private entry names
  avoid conflicting loader exports. Applicable MIT text is included.
- Vendored registry packages retain their own license files and Cargo checksums.
  `research/sysroot-Cargo.lock` records the prepared nightly's build-std resolver.
  The Rust toolchain itself is an externally supplied build tool.
- The native GUI insertion in `src/gui.rs` follows this workspace's Key Quest
  Markers, by the same project owner.
- `core/src/definitive_edition.rs` lists quest, monster, stand-in and area numbers taken from
  MHGU Definitive Edition's `allocations.toml` (https://github.com/Scrimas/MHGU-Definitive-Edition,
  commit e38a25d, GPL-3.0-or-later). Only those numbers are used; none of its code or data is copied.
- The Wilds-style pin idea follows Monster Hunter Wilds' wishlist, as described at
  https://www.monsterhunterwiki.org/wiki/WishFinder_(MHWilds). No Wilds asset is used.
- `assets/cjk-hant.otf`, `assets/cjk-hans.otf` and `assets/cjk-kore.otf` are subsets of Noto Sans CJK TC, SC and KR Medium
  (`NotoSansCJK-Medium.ttc`, Arch Linux `noto-fonts-cjk` 20240730), © 2014-2021 Adobe, SIL Open Font
  License 1.1 (`licenses/NOTO-CJK-OFL.txt`), cut by `scripts/cjk_fonts.py` with the whole name table kept.
  `assets/FONTS.json` records the source file's hash and each subset's.
- `lang/lang_kor.txt` is the Korean translation a Korean player sent on 2026-11-14 (`lang_kor.zip`), shipped
  unchanged. The Korean font's example names were read from MHGU-Korean 1.0.5's `eng/arc/resident_eng.arc` and
  `loc/arc/quest/gq.arc` (hashes in `assets/FONTS.json`); neither archive ships, and the adapter's Korean case reads
  that `resident_eng.arc`'s CommonMsg table from the inputs.
- The welcome window's layout follows the project owner's mockup (`work/wishfinder/welcome-mockup/`).
