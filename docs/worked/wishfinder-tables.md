# WishFinder: weapon and quest tables

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Live item count and weapon table

**Item limit.** `native::item_max`, refreshed once a second from `forge_onUpdate` (`refresh_item_max`): `[[[main+0x18583a8] + 0x1c] + 0x64] - 1`, the loaded `rItemData`'s record count, which the game's lookup `0x192530` (from `0x194228`) bounds IDs by; 1.4.0's 2990 while the table is not loaded. Of a count past 0x8000, where material type IDs start, the first 32,767 items are used and one line is logged. 2991 records in 1.4.0, 3063 with MHGU Definitive Edition 3.0.0 (its `allocations.toml`).
Captures, the smithy node, item names and API entries (`api::to_entry`) use it.

**Weapon table from the game's files.** `weapon_build::FromFiles`, at every start from the first update (the RomFS needs no save data), 8 table entries an update (6 updates), with no saved copy: it reads the 47 table entries by name, `table\weaponCreateWNN`, `weaponProcessWNN` and `armorCreateA00..04` from `arc/facility/blacksmith.arc` and `table\weaponNNBaseData` from `loc/arc/resident.arc`, the archives the game loads them from, in the file layouts above, and `weapon_build::build` makes the table.
A missing entry or archive leaves no table until a town load (`the game's smithy tables are not in its files`).
On 1.4.0 the two ARC headers and indexes cost 19,064 bytes. The 47 packed entries cost 212,460 bytes.
Together they read 231,524 bytes and unpack 560,838.

**Weapon table from the loaded tables.** `settings::build_weapon_table`, once a second after the list loads, until built once per session (`src/smithy_tables.rs` has the native contract):
- Each table comes from `0x152960(0, file ID)`, the Smithy window's own lookup (`0x6f0870`): file table `0x15a0ce0`, then the resource manager's find `0xbcba9c` (`sResource` vtable `0x1795948` slot 0x38), which never loads and returns a loaded resource with `+0x48` raised, or 0.
  Each is copied and released through `0x887660` (slot 0x3c, `0xbc8414`), as the window's destructor `0x6f02fc` does.
- File IDs, matched by `~crc32` of the archive path against the file table: `table\weaponCreateW..` 0xf4a4.., `armorCreateA00..04` 0xf4b2.., `decoCreate` 0xf4b7, `weaponProcessW..` 0xf4b8.., `armorProcessA00` 0xf4c6 in `arc/facility/blacksmith.arc` (loaded with a town area); `weaponNNBaseData` 0xdde4.. in `loc/arc/resident.arc`.
  Weapon runs follow `weapon_build::TABLES`.
- Count at `+0x64`, contiguous records at `[+0x6c]` (getters `0x192530`, `0x4c0090`).
  Offsets from the DTI: `cWeaponCreateData` 44 bytes (`mLv +4`, `mNo +6`, `mItem +10`, `mNum +18`), `cWeaponProcessData` 36 (`mNo +4`, `mLv +6`, `mItem +8`, `mNum +16`), `cArmorCreateData` 48 (`mNo[4] +4`, `mItem +14`, `mNum +22`), `cWeaponNNBaseData` 40 (`mDeriveLv[5] +28`, `mDeriveID[5] +33`; `+26`/`+31` for tables 04 and 06, `cLongWeaponBase`).
- A build waits for two reads with the same record count, then `weapon_build::build` (the generator's rules) replaces the one from the files behind `native::WEAPON_TABLE` and the list is republished.
  All 47 loose nativeNX/table files match their unpacked ARC entries on 1.4.0.
  The saved WLWP version 7 weaponPath.bin holds 390,608 bytes. Compare with core/examples/build_weapon_path.rs for generator parity.
  Runtime tables may change in memory. Equal record counts alone do not establish byte equality.

## Quest table

Table version 9; the byte layout is in `core/src/quests.rs`. Areas, lists and counts are stored at any size. An area mask is 128 bits, past the two digits an area name has.

- **Record.** Eight item lists: guaranteed, reward, large monster, small monster, large intruder, gathering, fishing, secret area gathering. Pins read only these.
- **Facts.** Map, gathering map, mHagiLv, mPickLv, mFishingLv, mStartType, the five monsters with their Deviant levels, the intruder roll, the frenzy slots, the secret area, each small monster with its area bits, and the reward frames.
- **Sections.** Gathering per (map, mPickLv), fishing per (gathering map, mFishingLv with the bait) and monster lists per (monster, rank, level). Each list has a tag: an area mask, or how the monster gives it (`core/src/ways.rs`).
- **Percents.** Each item keeps its weight over its list's own total (`ways::drops`). Item 0 counts, an item named twice adds up, and the result is rounded, at least 1. It is the chance of one try: one draw, carve, break, gather or catch. A reward shows its best frame.
- **Intruder chance.** `intruders::Pool` keeps the first roll, each slot's weight and its hunter rank limit; the game's rule is the mhgu-understanding quest-files reference, "Intruders". `Pool::chance` works at the rank `native::hunter_rank` reads when a page or mark is drawn. A slot above that rank gives no line, no mark, and its share to the others. A monster that always comes is an ordinary large monster. An intruder Definitive Edition adds uses its own weight from `s_guest_adds` with no limit (`Pool::add`).
- **Limited items.** After the intruders' items, the ones only rank-limited monsters give, each with its lowest limit, so marks need no monster lists.
- **Do not** count Felyne Gamechanger (food skill 51), which skips the first roll: left out at the tester's request.
- **Deviant level.** 0 to 2, from `mEmSubType` modulo 3. Each level has its own lists, so an icon names only what that quest's Deviant can give.
- **Secret area.** The game wraps a map past its 28 onto one of them (main+0x3ad988). A map a mod adds gets none here, so all its gathering shows.
- **Small monster areas.** Every spawn set of the quest counts, since what switches sets is unread.
- **Fishing rows.** A row's rate index i is item `FISH_ITEMS[i]`, main+0x162a7b0's 20 u16s. They are not a run of item IDs: Wanchovy sits at 5 and Goldenfish to Premium Sashimi at 14..18.
- **Baits.** Every spot has a row per bait, and the table keeps 0 (none) to 3 (`ways::BAITS`, item `ways::bait_item`).
  - A fish caught without bait shows only that chance. One that no spot of the quest gives without bait shows the bait, in 10 quests of 1.4.0.
  - Row 4 is the Prowler skill Goldenfish Catcher's and is left out. That drops Brocadefish or Small Goldenfish from 74 quests no hunter can catch it in.
  - The icon counts baits 0 to 3.

The plugin builds it (`quest_build`, run by `settings::start_quests` and `build_quests`):
- **Start**, once a second after the list loads, up to 30 tries: list `app:/nativeNX/loc/arc/quest`, `arc/enemy` and `loc/arc/stage/map_com` (`nn::fs::OpenDirectory`, files only, 32 entries a call) and take the sizes of `loc/arc/quest.arc` and `loc/arc/result.arc`.
  Hash the table and cache versions, sorted directory entries (name, size), both file paths and sizes and the optional mhgu_de listing with FNV-1a 64.
  When a DE image is available, mix the fingerprint with its code mapping (src/settings/builds.rs).
  A saved `savedata:/WishFinder/wishfinder_quests.bin` (`WLQC`, u32 cache version 17, u64 fingerprint, u32 length, the table) with that fingerprint is published as is.
- **Building**, every update: 8 `q*.arc` files in name order, 232 updates for 1.4.0's 1,854.
  Each archive's table is read, then only the wanted entries at their offsets, unpacked by the game's `nn::util::DecompressZlib` (sdk `0x42024`) with a 64 KiB work buffer (zlib 1.2.8 inflate state and 32 KiB window, bump-allocated by `0x41ee0`, NULL past the end).
  Unpacked size is flags & 0x1fff_ffff. All 34,111 entries in those quest archives inflate to their declared sizes.
  The four desired types account for 13,045 entries. arc_unpack refuses packed or unpacked sizes above 1 MiB.
- **Progress window**, while the quest table builds: one bar for both builds (`settings::publish_progress`: the 47 weapon table entries and the quest files, done counted together, so it only fills; none when only the weapon table builds, 6 updates).
  `settings::progress` from `forge_onImGuiFreeRender` (render thread) reads `native::BUILD_DONE` / `BUILD_TOTAL` only and draw an input-less, auto-sized window 16 px from the main viewport's bottom-left work corner (pivot 0, 1): one text line and an `igProgressBar` `-FLT_MIN` wide, which fills the content width so both sides keep the window padding.
  It calls nothing that mints an object in MHGU Recomp's 8192-slot ImGui mirror pool (`igGetMainViewport` reuses one mirror).
  Plugin and Forge are both soft-float (`llvm-floatabi soft`, Forge `-mfloat-abi=softfp`), so `ImVec2` and `float` arguments pass in core registers.
- **Done**: the table is published, then saved only with 1 MiB of save data left free after it (`nn::fs::GetFreeSpaceSize`). A failed unpack or an unreadable fishing table stops the build with no table; an unreadable quest, monster or map file is left out and counted (`skipped`).

**Definitive Edition's stand-in quests.** The mod's quests name a game boss it swaps for its own monster at spawn (Kushala 0x18 for Gogmazios 0x59, Zinogre 0x39 for Stygian Zinogre 0x139, Gendrome 0xf for Dalamadur's tail, Crimson Fatalis 0x10d for G-rank Crimson Fatalis 0x60d ...).
Some run on an area of its own in place of a game stage: the Fortress (26) loads `m28` (Battlequarters), the Sanctuary (18) `m29` (Speartip Crag), the Ruined Pinnacle (24) `m30` (Heaven's Mount) and in 4.0.0 the Primal Forest (13) `m31` (Sunken Hollow).
Their map files keep the game stage's internal names.
The mod writes the result of all this into `mhgu_de/quest_spawns.bin` from 6.1.0 on, and the plugin reads only that (`core/src/quest_spawns.rs`). Its `COMPATIBILITY.md`, "Quest data for other mods", gives the format:
- A 32-byte `MH4P` header with the section count at +6, then {char[4] tag, u32 offset, u32 size} entries. `RELE` is the release as text.
- `QUST`, `SPWN` and `DROP` are tables: u32 version, count and row size, then the rows.
  Step by the row size: later releases add fields at a row's end. A table of another version than 1 refuses the whole list.
- `QUST`: {u32 quest, u8 stage, u8 folder, u8 chance}. Folder 0 keeps the game's area. 6.1.0 lists 385 quests.
- `SPWN`: {u32 quest, u16 monster, u16 stand-in, u16 drops, u8 slot, u8 state, u8 weight}, one per large monster, 686 of them.
  Stand-in 0 is a slot the file leaves empty and the mod fills. Weight 0 is no intruder.
- `DROP`: five {u8 chance, u8 count, u16 item}, the frenzy crystals. One item can fill two entries with different counts.

`Quest::apply` puts the list's monsters, intruder roll and weights in place of the file's:
- It applies only when the quest file has the listed stage and exactly the listed stand-ins. Any other file belongs to another mod: it keeps what it names, and the build counts and logs it.
- The list has no hunter rank limits. A slot keeps the file's, and a slot the mod fills has none.
- A crystal roll joins that monster's carves and breaks, at the quest's mHagiLv. In 6.1.0 each monster has one roll per rank.
- Without the list (before 6.1.0), nothing is applied, and the window and log say so.
- `scripts/generate_quests.py` reads the base game only.
- On the alias stage, with `m<folder>` installed, gathering comes from that map file. A map with its own fish uses those (next point). Any other keeps the stage's fish rows (the mod keeps the stage number), only for areas whose `m<folder>` area info (`rStageAreaInfo`, type `0x065375d5`) holds a fishing spot.
  Fishing spots are points of kind 10 or 11 (points from +0x1c, 28 bytes, kind at +16): 24 of the fish table's 25 map-area pairs hold one and no other area does (map 12 area 2 is the exception, so the rule stays off for game stages).
  The original three alias maps had none.
  Check each installed map independently.
- From 7.0.0 the Sandy Plains (`m38`, stage 5), Flooded Forest (`m39`, stage 13) and Volcano (`m40`, stage 12) have their own fish, in chunk `FI3U` of `mhgu_de/{sandy_plains,flooded_forest,volcano}.bin`.
  `COMPATIBILITY.md` does not describe it; the layout is read from 7.0.0-pre.1's files (`lists::de_fish`): u32 count, then 36-byte rows {u8 folder, u8 area, u8 bait, u8 mFishingLv bits, up to 8 {u8 percent, u8 1, u16 item}}, ended by percent 255.
  Item 0 is a catch of nothing. Another layout adds nothing and counts as `skipped`; that map then falls back to its stage's rows.
  `Builder::folder_fishing` files both cases under the folder, so `Table::ways` reads one key.
- Its monsters' captures and breaks are in `mhgu_de/*.bin` (`MH4P`: u16 chunk count at 6, u32 monster at 0x1c, chunks {char[4] tag, u32 offset, u32 size} from 0x20).
  Its hook on `0x3a3874` (subsdk1 +0x9458) finds the package by `mEmType` (or by a leased save ID 0x1064..0x106a), tries the chunk `BUI` + the mHagiLv digit (a space past 9), then `BUI `, and builds the game's 468-byte record from it: u32 sections (at most 18), u32 records (at most 106), u8 codes[n], u8 counts[n], padding to 4 bytes, the records; with neither chunk the game's own lookup runs.
  Both builders read the packages first (`de_package`, `breaks_table`); the plugin lists `mhgu_de` (absent without DE: an empty listing, in the fingerprint).
  Capture appears for every capturable DE monster, none for Gogmazios or the Dalamadurs.
- An alias map's pop set is named after the stage (`m30` holds `stage\m24d\m24d`, `m28` `m26d`, `m29` `m18d`, the last with no gathering); both builders take the set name from the pop list's own name.
  The game asks for the stage's file IDs (`0xd6cf + 24`), resolved by path hash to those names; DE's file hook (subsdk1 +0x71d8 through the stub at +0x148, subsdk1 at main + 0x2715000) returns 0 below ID 0x10700 and serves only its packages' `FILE` chunk IDs.
- DE's IPS leaves the start code `0x3ad988`, the pop file choice `0x31a404` and the pop set readers alone, and the early release’s map_com files are only `m28`..`m30`, so the secret area rule holds beside it. Alias stages skip the rule: their quests' random starts reach every area.
- The file test (a clear target no quest's boss record spawns) missed 10776 and 10782 and picked the wrong stand-in in 10778 (`0x439`) and 10780 (`0x4`), so it is not used.
- `quest_build::CACHE_VERSION` names these rules; a table saved under other rules is built again.

On the dump the builder gives `quests.bin`'s bytes (725,181, 1,854 files, 1,849 quests). Over Definitive Edition 6.1.0 every monster list adds up to 100, and all 385 quests match its list (`tests/definitive_edition.py`). Over 7.0.0-pre.1 all 418 do, and the 22 quests on maps with their own fish list exactly those.
`Builder::finish` writes the sections in the last building update from the monster, map and bui data the quests already loaded.
Definitive Edition ships no `result.arc`.
A mod's edit that keeps every file size is not seen until the saved file is deleted.

The game rules and files the builders follow (intruder slots, captures and part breaks, the quest, monster, gathering, fishing and result file layouts, carve slots and material origins, the secret area and gathering areas, which rewards are guaranteed) are in `.agents/skills/mhgu-understanding/references/quest-files.md` and `rewards-and-luck.md` (Which rewards a quest guarantees).
Stages 101 to 104 gather, fish and take secret areas as stages 1 to 4 (`quest_build::data_stage`, `generate_quests.data_stage`; reason in the quest-files reference, Stages 101 to 104); `gather_map` holds the stage read.
Without it the 184 quests on them had no gathering or fishing lists.
The user decisions applied on top: a repel reward is never counted as guaranteed (the top mark is for a slay), and a secret-area-only item is secret area gathering on start type 1 quests and dropped otherwise.
Research notes: `work/wishfinder/{BREAKS_CAPTURES,MATERIAL_ORIGINS,SECRET_AREAS}.md`.
