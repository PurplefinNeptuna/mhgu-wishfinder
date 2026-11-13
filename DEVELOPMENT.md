# WishFinder: development and research

**Current state.** r68 READY_TO_DISTRIBUTE at `build/wishfinder/releases/r68/`, approved 2026-11-13 (DISTRIBUTION.json `approval`), and the last gameplay-accepted build: the tester accepted it on MHGU Recomp in French and English ("ok, r68 works good", not itemized; `EVIDENCE.json` runtime_r68_recomp_2026_11_13). It keeps an entry the player listed on their own when a chain that uses it is removed (`own = KEY` lines), fits page 4's popup in MHGU Recomp's fallback font, and draws no page number in the welcome pictures. Beside the NRO ship `manifest.txt`, two CJK font subsets and seven text files. Sixteen hooks; it needs Key Quest Markers r20 or later beside it.

## What it does

- **Quest counters** pin the list's materials (section Quest row).
- **Smithy R3** toggles entries; the right stick's "Toggle WishFinder" shows in the game's button guide on every list R3 serves, under KatSmithy only the upgrade and decoration lists (section Button guide). The smithy screen is split by owner (state 5, state 7, `native::SMITHY_OWNER`): the smithy hook arrives when `hooks::smithy_covered` sees the other plugin's branch at `0x6f1ae8`, or after 90 updates if their probe is off.
- **Hunter's Notes** gets a seventh row, "WishFinder", opening the game's own Item Pouch screen: entries on L, materials as owned/needed on R (`native::owned_needed`, written over the count text the pouch draw `0x56fde0` sets each frame), in the game's language, closing with the menu on (+) (section Hunter's Notes).
- **Arrival popup**, on unless turned off (`[Popup] notify = off`; an older file's `ready` line is ignored, because r42 to r44 saved their default of off there): after loading a save and after each quest, every own entry that can be made now and is not a chain's step, up to six to a popup, "**Giant's Tower lv5** is ready to craft." for crafts and upgrades alike (section Arrival popups).
- **Welcome window**, once per launch at the first arrival after loading a save, unless `[Welcome] show = off` (its "Never show this window again", or the panel's "Welcome window after loading a save"): four pages on using the smithy, the Wishlist page and the quest icons, in the game's language (section Welcome window). Loading a file that lacks a setting's line (`text::complete`) marks the list dirty, so the next save tick writes every setting.
- **Decoration keys**: level 1 is the second of a decoration's two recipes (`native::second_recipe`: the row keeps its recipe index at +4, `decoCreate.dcd` is sorted by item and its 33 two-recipe decorations sit side by side), so each recipe pins, toggles and clears on its own row.
- **Entry names** in the panel give the kind and, for every weapon key, the level it reaches, level 1 included (`Craft: Defender lv1`, `Upgrade: Petrified Blade lv2`).
- **Chain targets** (`wishfinder_target`, `wishfinder_protected`, `Store::targets`, saved as `target = KEY` lines): a target's chain comes from `weaponPath.bin` (`impl Chains for Table`: the same number below the target's level, then each derive parent up to its derive level, six parents at most, kinds not compared). A listed step another target needs refuses removal from the panel, the Smithy's R3 (`native::PROTECTED`, published beside `KEYS`) and `wishfinder_remove`. Removing a target takes every step of its chain that is not a target, not the player's own and that no other target needs (`Store::withdraw`); a finished craft still clears anything (`Store::remove`). The player's own entries (`Store::own`, saved as `own = KEY` lines) are those the Smithy's R3 adds, and a plugin's adds (`Store::fresh`) that no target reaches once an update passes with no request (`Store::settle`), so a chain whose steps and target arrive over two updates keeps its steps. A file without `own` lines keeps the older rule: every step goes with its chain.

## Game knowledge for the KatSmithy bridge

WishFinder owns the game knowledge; `mods/wishfinder-katsmithy-bridge` reads it (`work/wishfinder-katsmithy-bridge/PLAN.md`). `wishfinder_api_version()` is 7, the version 1 calls and the 64-byte entry are unchanged, and the contract is `API.md`. It ships `weaponPath.bin` version 5 and reads it (`core/src/weapon_path.rs`).

- `wishfinder_smithy_node`: state, equipment type, weapon number and a fill counter, filled inside the `0x6f1ae8` hook before the screen gate, so it answers while a Kat-style mod drives that list; two reserved zero bytes, because the game has no selected level there. It also fills on an armor row (types 1..5).
- `wishfinder_smithy_entry` hands out that armor row's craft (`NODE_KEY`/`NODE_ITEMS`, filled with the node from `selected(this, KIND_CRAFT, index)`, so it is the key the forge finish reports) only when the row's number equals window `+0x5e`. KatSmithy moves the game's cursor onto the real armor row and forges through the game's list handler there (its `ARMUI synced … idx … page … row` and `ARMUI A: forge … W+0x6C |= 0x2000` lines), while a weapon row is a slot it rewrites, so weapon rows never give an entry.
- `wishfinder_armor_piece` gives any armor piece's craft from `weaponPath.bin`'s armor classes (`ARMOR_CLASS + type`, one level-1 create row per piece from `armorCreateA00..04.acrd`), keyed kind 0 at row level 0, the finish key the game reports for Leather Headgear (`00010001`, `EVIDENCE.json`).
- `wishfinder_weapon_owned`: the highest level owned, from the `sEquipBox` records plus the weapon in hand, reached by loading the pointer the game keeps at `uPlayerBase + 0x13c4` (`main+0x275d78`); each record's level bits plus one, because the game stores the level counting from 0.
- `wishfinder_weapon_step`: one Smithy step per call, keyed as the Smithy makes it: kind 0 where a create row prices the level, kind 1 for a process step, with the game's 0-based row level. That is the key the Forge screen's finish reports for a craft and the Upgrade Equipment screen's for an upgrade; `native::finished` also clears the other kind's twin for an upgrade finish.
- `wishfinder_weapon_parent`: the weapon a derived first level comes out of. `wishfinder_smithy_sound` plays the Smithy's tone on request.
- `wishfinder_add` and `wishfinder_remove` carry a whole list in one update; `wishfinder_add` answers false rather than promise more than the list has room for.

## Build and validate

Copy `build.local.example.json` to `build.local.json` and set the tools, the input folder and `romfs`. Inputs are copied `main`, `sdk`, a matching Forge NSO named `forge`, `common_eng.arc` (read-only row fixture), `quests.bin` (the test input the plugin's quest table builder must equal) and `weaponPath.bin`.

```sh
./build.sh fetch    # once: downloads forge-rs and crates into vendor/
./build.sh table    # regenerate quests.bin and weaponPath.bin from romfs; update their pins in dependencies.lock.json
./build.sh doctor
./build.sh build
./build.sh test
./build.sh verify
./build.sh package
```

`quests.bin` and `weaponPath.bin` hold game-derived IDs, so they are generated from the user's dump and stay out of
Git, and neither ships: they are the test inputs the in-game builders are held to. `./build.sh test` runs `core/examples/build_quests.rs` and
`core/examples/build_weapon_path.rs`, the plugin's builders over `romfs` with `std::fs` and the system zlib, and fails unless their bytes equal `quests.bin` and
`weaponPath.bin`. `weaponPath.bin` version 5 comes from the Smithy's own RomFS tables, **one row per step of the
weapon list**, with an eight-byte head `{u16 number, u16 level | 0x8000, u8 items, 3 parent bytes}`
and four bytes per item; the `0x8000` bit says a create row prices that step, and levels stay 1..15. Level 1 of a number the `weaponCreateW<table>.wcd` file prices (`rWeaponCreateData`, 38-byte rows
keyed `mLevel, mNo`, four items `{u16 item, u8 count, u8 key}` at +6) is **crafted** and takes that row. Every
other level takes its `weaponProcessW<table>.wpd` row (`rWeaponProcessData`, 32-byte rows keyed `mNo, mLevel`,
four three-byte items `{u16 item, u8 count}` at +4, then `mCategory` and `mRank`) as its upgrade or derive
step. All 127 create rows above level 1 also have a priced process row: that create row is a separate shortcut
to the level, and a chain walking up from level 1 pays the upgrade. A process row with no materials stays as a
step with no items: 807 process rows are empty, a create row replaces 771 of them, and 36 steps stay free, 22
at level 1 and 14 at level 2. A level neither file lists is absent, and the mod reads that as a refusal.
The three parent bytes name the
weapon a level-1 process step derives from, and are zero where the create file prices that level itself;
they come from the last ten bytes of each record of `weaponNNBaseData.wNNd`, five `{u8 deriveLv,
u8 deriveID}` pairs read as the end of the record, inverted so each number knows the weapon it comes out
of at the lowest level any weapon lists for it. The row's three piece slots are left out: they hold no
item ID any item slot holds (measured over all 14 classes in the mhgu-understanding equipment reference).
Armor follows as five classes `0x101..0x105` (`ARMOR_CLASS` + armor type), one flagged level-1 row per
piece from `armorCreateA00..04.acrd` (42-byte records: up to four series numbers u16 at +0 that share the recipe, such as a blademaster set and its gunner twin (Bnahabra X 798, 799), each a piece of its own; four `{u16 item, u8 count, u8}`
at +10, piece slots after them, left out; the u16 at +8 varies and is not a level).
On 1.4.0 it is 348,220 bytes, 19 classes, 1,592 weapon
numbers, 10,911 weapon step rows and 5,787 armor pieces, levels to 15, at most four items in a row, and
its header says version 5 so a wrong table is refused.
`tests/table.py` checks the quest table and the reward rules, `tests/weapon_path.py` the craft rows, the process row above level 1, two upgrade steps, the no-double-count rule, the four-items-in-one-step limit and that no step row holds a Scrap. `tests/arm.py` runs each detour in all sixteen GE patterns. `tests/native_adapter.py` runs the compiled NRO over real game code for the draw walker, constructors, setters, cleanup and destructors, with Forge, the kernel, file system, allocators and GPU as doubles. It proves no pixels.

## Files

| File | Holds |
| --- | --- |
| `core/src/store.rs` | The list, keys, summed needs |
| `core/src/quests.rs` | Quest table reader and source order |
| `core/src/definitive_edition.rs` | MHGU Definitive Edition 2.0.0's stand-in quests and areas, read by both quest builders |
| `core/src/quest_build.rs` | The quest table from the game's files, as `generate_quests.py` builds it; fingerprint and saved-file format |
| `core/examples/build_quests.rs` | Host run of that builder over a dump, compared with `quests.bin` |
| `core/src/weapon_build.rs` | The weapon step table from Smithy records, as `generate_weapon_path.py` builds it; `FromFiles` reads them from the game's archives |
| `src/smithy_tables.rs` | The game's loaded Smithy and BaseData tables, taken and released through its own lookup |
| `core/examples/build_weapon_path.rs` | Host run of `FromFiles` over a dump's two archives, compared with `weaponPath.bin` |
| `core/src/weapon_path.rs` | `weaponPath.bin` reader: refuses a wrong magic or version and any offset past the file, then answers one step by `(number, level)` and whether a create row prices it |
| `tests/weapon_path.py` | `weaponPath.bin` craft rows, two upgrade steps, no double count, one step per row and no Scrap |
| `core/src/text.rs` | `wishfinder.ini` format, load and save order |
| `core/src/mailbox.rs` | Lock-free hook to update hand-off |
| `src/native.rs` | Everything the hooks do |
| `src/gui.rs` | Pin creation on a row |
| `src/settings.rs` | List ownership, file I/O and the panel, under a mutex |
| `src/hooks.rs` | Install, rollback and detours |
| `src/welcome.rs` | The welcome window: its words from the text file, input, the imitation pages (render thread) |
| `core/src/lang.rs` | The text files' format and parser |
| `core/src/texture.rs` | Cutting pieces from a streamed `rTexture` (RGBA8, BC1, BC3, block-linear, any multiple of the base size) |
| `core/src/imitation.rs` | The pictures' pieces and example names, the GMD reader, the atlas packing |
| `core/src/wrap.rs` | Line wrapping for Latin and CJK text |
| `scripts/cjk_fonts.py` | Cuts `assets/cjk-hant.otf` and `assets/cjk-hans.otf` from Noto Sans CJK Medium to the characters the Chinese text files and example names show; `assets/FONTS.json` records the source and hashes |
| `lang/lang_<code>.txt` | Every word WishFinder shows in the game, English beside each translation |
| `scripts/generate_quests.py` | `quests.bin` from a dumped RomFS: the reference the plugin's builder is held to |
| `scripts/generate_weapon_path.py` | `weaponPath.bin` from a dumped RomFS |

Hooks take no locks and do no file I/O. They read the published atomics and push to two mailboxes; `forge_onUpdate` applies those, publishes, and saves.

## Hooks

Entry hooks that run code before or after the original and call it once, so each accepts another plugin's Forge hook; the start menu page runner is the one exception, and only for the row WishFinder adds. Nothing branches to entry+4 (`research xref`), and the prologues have no PC use. No SEL, MRS or MSR in the hooked bodies (`tests/arm.py`).

| Site | Function | Arguments | Detour |
| --- | --- | --- | --- |
| `0x616cb0` | Normal quest row builder | 7: UI, selected, page, new, other, cursor, eight quest pointers | After: pins |
| `0x6f1ae8` | `uUIBlackSmith` update, vtable `0x177d988` slot 0x24 | this | Before: R3 capture |
| `0x6fbcfc` | Pays and consumes for a confirmed row; called by craft `0x6fb224` and upgrade `0x70301c` | this | Before: finished |
| `0x6fdf14` | Decoration: consumes, pays, adds the item; called from `0x6f513c` | this | Before: finished |
| `0x7918d8` / `0x6793d0` | Start menu slot 0x9c, fills the submenu rows: village and hub `uUILobbyStartMenu` (vtable `0x177e424`) / in-quest `uUIQuestStartMenu` (`0x177aeb8`) | this | After: Hunter's Notes row 6 |
| `0x792490` / `0x6786d0` | Slot 0xb0, "has a submenu" for a top index; sizes the submenu cursor | this, top index | After: cursor 6 rows to 7 |
| `0x66fd7c` | Slot 0x8c, the submenu help line, both menus | this | After: row 6's line |
| `0x79119c` / `0x6783bc` | Slot 0x78, the open page's close, run at level 3 by the close-all `0x66ffb4` ((+)); Hunter's Notes' case is `0x678598`, the pouch page's `0x671a04` | this | Before: closes WishFinder's page (`0x188bec`, `release`) |
| `0x790414` / `0x677ee0` | Slot 0x68, runs the open page each frame; 0 stays, 2 goes back | this | Instead, for row 6 only: the WishFinder page |
| `0xbaade4` | `sPad::move`, called each frame only from `sFestaPad::move` `0x3ddf1c` (vtable `0x1754954` slot 0x1c, `bl` at `0x3ddf24`) | pad | After: empties the pad records while the welcome window blocks input |
| `0x782af8` | `uUIQuestCounter` list draw, tail-called by its update `0x781e34` (vtable `0x177e2d4` slot 9); runs the rank, star or quest row builder for the page | counter | After: rank and star row pins |

`0x6fd690` is the box-space check before confirm, so a finish hook runs only for a craft that proceeds.

## Hunter's Notes

The start menu (base `uUIStartMenu`) keeps the top index at `+0x4c` (5 is Hunter's Notes), the chosen submenu row at `+0x50`, the page step at `+0x58`, the submenu rows at `+0xb0` (8-byte {u8 enabled, u32 text} entries, count `+0xb4`, 7 from the base constructor `0x66de60`) and their help lines at `+0xc8` (12-byte entries, flag byte `+4`, count `+0xcc`; its allocation is unread). Slot 0x9c copies one default entry over all seven rows and then writes its own: six for Hunter's Notes, two in the in-quest tutorial mode. WishFinder's fill hook then writes row 6 {1, "WishFinder"} and help flag 0xff, which the submenu help reader `0x66fd7c` (slot 0x8c, run from `0x66f834` at menu level `+0x48` = 1; the lobby's slot is a branch to it) treats as "no help line" (`cmp r1,#255; bxeq lr`) and leaves the previous line up, so WishFinder's hook on it writes the row's own line (`Words::row_help`) when the reader's index, cursor row `+0x109` + page `+0x10a` × rows per page `+0x10c`, is 6; the fill writes row 6 only when rows 5 and 6 differ (six-row mode) and both counts hold 7, because that reader indexes the help array by the cursor row with no bound. The count hook re-sizes the submenu cursor (`+0xfc`, row count u16 at cursor `+0x14`) from 6 to 7 through the game's own `0x670098(menu, rows, 1)`. The page runner opens with +0x58 = 1, stays with 0, and returns 2 on B with the cancel tone; the game's open step `0x67655c` would turn row 6 into row 0 (`if (+0x50 >= 6) +0x50 = 0`), so the original never runs for that row.

The page is the game's Item Pouch screen, start menu slot 4 `cUIOItemPouch` (vtable `0x1770b50`), with the pouch page's controller embedded at menu `+0x220` (vtable `0x173ee50`): WishFinder runs its open `0x1869ec` (cursors, the screen's links into the controller, rows from the pouch, shown) and its close `0x188bec` (hidden), never its step, so nothing reads the pouch after the open. The screen draws its eight rows every frame (slot 0x4c `0x5bb5ac`, then `0x5bb5c4`) from `+0x62 + row*6` = {u16 item, s16 count, u8, u8}: item 0 hides the row's icon and count. Names go through the text setter `0x56e808(screen, row instance, 2, char*)` (instances at `0x1770bb0`), because the game's own fill `0x5bb938` sets a name only when the row's item changed. The title is the `char*` at `+0xb8` (the game's text when 0). The controller's cursor (`+0x220+0xc`) runs as the game's: 8 rows a page (`0x54edec(c, 8, 1, 0)`, row mode 1: D-pad up/down), the list's length (`0x54ee34(c, n, 3)`, page mode 3: D-pad left/right) and its moves `0x54ee98`; the header's `n / N` is that cursor's page. L and R (`0x65f8c4` / `0x65f914`, ZL and ZR when the game's L/R setting swaps them) open the entries with L ("WishFinder": equipment by name with no icon, decorations as items) and the materials with R ("WishFinder Materials": what is owned, pouch plus box); a press on the list already open does nothing. The description window is `+0x9c` (the game's fill shows it through its slot 0x18, sets the item with `0x5ba1b4(window, item, 2)`, places it with `0x5ba2b8(window, node 0 + node 39)` from the screen's GUI positions `0x545a04(screen +0x24, node)`, and hides it through slot 0x1c; byte `+0x18` says shown). The window is shared with other screens, so WishFinder places it on every refill (`place_description`), or it stays where its last user left it: it follows the row, hidden on an equipment row. `0x5bc4a0` / `0x5ba2e8` set that window's Yes/No text, not an item; `0x5bc490` clears it. `+0xb4` is the delivery-and-item window, which a quest's open switches to delivery (`+0x4c` 1); `0x5bc304(screen, 0)` closes it. The help bar is `0x65e5bc(4, 0, file, message, 0, 1, args…)`: CommonMsg 14 is `%s`, so WishFinder passes its own line, as `0x65e67c` does; `0x65e7e4(3, 0)` takes down the Sort guide `0x188aec` puts up. Each row's byte `+0x66` is "usable": normal colours when set, grey when clear. A material row is always usable; an entry is usable when it can be crafted now (the tester's rule: white when craftable, grey when not, independent of the material totals): pouch plus box covers its four materials (`native::KEY_ITEMS`) together with those of every listed step its chain has to make first (`native::KEY_BEFORE`, a 64-bit mask per entry of the listed entries `chains.reaches(entry, step)`, built in `publish_list`). Entry rows read `[C] name` (a craft or a decoration) or `[U] name` (an upgrade, from the key's kind) with ` lvN` for a weapon and for any upgrade, as the panel's level label. An item-0 row has its icon part hidden by the draw; after it, WishFinder shows that part and sets the equipment's own icon through the equipment list's setter `0x56ea38(screen, instance, 1, record, 0, 1)` with a 44-byte record holding only +4 (type, level counted from 0 in bits 5..9) and +6 (number). Entry rows are named with the name stored with the entry (`Entry::name`, published as `native::KEY_NAMES` beside `KEYS`), and the game's lookup only when that is empty: in a quest the equipment names' message table, cell `0x1856b1c`, is 0, and the name virtual (`+0xbc`, armor `0xcf0b8` then `+0x3c` `0xd02c4`: `getMessage(*0x1856b1c, series * 10 + part)`) gives nothing; the r24 run logged 4 of 4 equipment names empty in a quest and 0 of 4 in the village. The name part is also shown after each draw (`0x56e530(screen, instance, 2, 1)`), as the equipment list's own name setter `0x56e810` does. The page's words (menu row, titles, help lines, Remove) follow the game's language, the session's byte `+0xa5` as `cQuestData::getMessage` `0x37a2e4` reads it (2 French, 3 Spanish, 4 German, 5 Italian, 7 Traditional and 8 Simplified Chinese, else English); the translations are WishFinder's own (`native::WORDS`). On the entries list a decoration's count part is hidden after each draw (the draw shows it for any item). A weapon or armor row fills the description window as its own item draw (`0x5ba1e0`, instance 0) would: part 2 the equipment icon (`0x56ea38`), part 6 the stored rarity (`0x56e704`, from the equipment object's virtual `+0x1c`: weapon `+0xf`, armor `mRare +0x73`), part 5 the description (virtual `+0xc0(level)`, beside `+0xbc(level)` the name), parts 3 and 4 hidden, its pending redraw `+0x52` cleared. The description reads the equipment text table at cell `0x1856b1c`, empty in a quest, so `native::cache_descriptions` (from `forge_onUpdate`, once per list change while that cell is set) copies each listed weapon and armor description, 384 bytes, keyed by entry; a quest uses the copies made before it. A on an entry opens the pouch's side menu (screen `+0xa4`, opened and closed by `0x5bc188(screen, show, 0)`, its cursor the controller's second one at `+0x30`, state through `0x54ecc0`) as a one-entry menu: `0x5c5500(list, 1)`, `0x5c55b0(list, 0, "Remove")`, enabled byte `+5` of the first entry of the vector at menu `+0x588`. A there pushes `Request::Remove(key)` (the deny tone for a protected chain step, as the store refuses it), B closes it; the page refills when `GENERATION` changes, keeping the cursor's place. The pouch's open pushes button guide preset 0xb (with Sort); WishFinder sets preset 2 (`0x65e794(2, 1)`), the one the start menu sets for itself, and adds its L and R entries (section Button guide) on every runner step that keeps the page, none while the side menu is open; `release` takes them off. The game colours a count red at the carry limit (`0x550388`, itemData +0xe); an after-hook on `0x5bb5ac` recolours each material count with palette index 3 (red) below what the list needs and 0 (normal) at or above, the pair `0x550388` uses for a usable row, through `0x560e90` and `0x56e6fc(screen, instance, 3, colour)`. B and that hook give the screen back (title 0, blank rows and names), the hook doing it when the screen draws with WishFinder's title but not under WishFinder's page, as after a menu closed under it. The research behind this, and the planned pages, are in `work/wishfinder/PLAN.md`.

## Button guide

The guide at the bottom right is UI object 5 of the manager in cell `0x1899458`, reached as every guide wrapper reaches it: `0x65cb3c(0x55d2b4(*cell, 0), 5)` (the wrappers load the cell through GOT word `0x1838bd8`). A preset (`0x65e794(preset, flags)` -> `0x643814` -> `0x6439ec`, presets up to 217, current preset `+0x4c`, flags `+0x50`) fills ten per-button labels at `+0x248` (8 bytes each, -1 for the default text) and clears the four extra entries at `+0x228`: {s32 icon, char* label}, icon -1 for free. `0x65e8cc(icon, label)` puts one in the first free extra (`0x644c34`, nothing when all four are taken or the pair is already there) and lays the guide out again (`0x6439ec(guide, +0x4c, +0x50, 1)`); the layout draws extra 0 lowest and each next one above it, then the per-button labels above those (inference from `0x643ce8`: extras go to positions 3 down, buttons 0..3 from `3 - extras`). The icon is a message id in table 18, `buttonName` (`resident_<lang>.arc`), whose text is the glyph, joined to the label through CommonMsg 13: 4 `PAD_L`, 5 `PAD_R`, 14 `PAD_START`, 15 `PAD_SELECT` (the smithy's Help), 128 `PAD_ZL`, 129 `PAD_ZR`, 130 `ANALOG_LB`, 131 `ANALOG_RB`, 132 `ANALOG_RS`; WishFinder takes 131 for the right stick's click (the glyph is unverified in game). The start menu's own R label (`0x678214`) picks 5 or 129 by `0x65f858`, the L/R swap byte `+0x446e`, and so does WishFinder. No game call drops one extra (`0x6437d8` drops all four), so `native::guide_sync` frees a WishFinder entry by hand (icon -1, label 0) and lays the guide out again with its current preset; it touches only entries whose label is one of WishFinder's own strings (`wishfinder_label`), so the game's Help stays. The smithy hook calls `smithy_guide` after the original each frame: the label shows on the list screens `r3_list` accepts, the same test R3 uses, so under KatSmithy only the upgrade and decoration lists. The page shows the other list's button with `Words::guide`, short labels the guide's width fits.

Per-button labels cannot carry WishFinder's text. The preset record (table `0x1639d5c`, 20 bytes per preset: ten u16) holds a `buttonName` label id in the low byte and the icon in the flags: `0x400` X (id 1), `0x800` Y (id 0), `0x1000` L or ZL, `0x2000` R or ZR (by byte `+0x446c`), `0x4000` id 7, `0x8000` START (14), `0x100` lets slots 0 and 1 show; the word at `+0x248 + 8 * slot` is the UI instance the label draws into, not text (`0x643ebc`). The smithy's weapon forge preset 53 is {`0x11` Back, `0x51a` Toggle Display, `0x927` Skills, `0x815b` Resort}. Slots are laid out 3, 2, 0, 1 from the bottom up, above the extras (`0x6442b0`), so an extra entry always sits below the game's own buttons.

## Arrival popups

Arrival: the main hunter (`main_player`, as `sPlayer::getMainPlayer` finds it) is in the village or hub when its vtable slot 0x360, the add-item, is `0x28806c` (`uPlayerLobby`, vtable `0x1748534`); every `uPlayerQuestNN` has `0x3015e0` there (both checked by `verify.py`). After 90 updates in a row there (`ARRIVAL_UPDATES`), and only when armed (`NOTICE_ARMED`: set at start-up and whenever the main hunter is a quest hunter, used up by the arrival), `notices_update` (from `forge_onUpdate`) builds one line for each own entry that `craftable` passes and that is not `PROTECTED` (a step a chain target needs; the target itself counts), and hands each to the centre popup, `cUIOInfoWindow` (UI object 1 of the manager in cell `0x1899458`), through the game's type-2 request `0x65ddc4(0, 99, text, 0)`. DialogMsg 99 is `<COL FF0000FF>%s</COL>` in all seven languages, and `text` is formatted into it when the popup builds the line, so the lines are static (`NOTICE_TEXT`) and close the colour after the name: `Defender lv1</COL> is ready to craft.<COL FF0000FF>` (`notice_text`, wording in `Words::notice`, one wording for crafts and upgrades because an upgrade is named by the level it reaches, the name and level as `label` gives them without the tag). A request the game refuses returns -1 and is tried again on the next update; lines not taken when the hunter leaves are dropped. Lines share one popup only inside a group: `0x65dce4` begins one (`0x5b4ba0` sets byte `+0x6c` and empties the head window), each request then adds a line to that window and the seventh is refused (`0x5b4d40`: `count > 5` gives no window), and `0x65dd24` ends it (`0x5b4c44` moves the window to the shown list, nothing for an empty one). The game's own list popup `0x3f0f24` does the same, a header and five lines. Outside a group each request takes a window of its own, one popup per line. WishFinder sends up to six lines (`POPUP_LINES`) per group, one group per update. The popup runs only when `Settings::popup` is on (`native::POPUP`, default on).

## Welcome window

- **When.** `notices_update` opens it at the arrival (`ARRIVAL_UPDATES` in town) when it is still pending this launch (`WELCOME_PENDING`), the list file is loaded (`SETTINGS_LOADED`), `[Welcome] show` is on, and a free-render frame was drawn during the stay (`RENDER_FRAMES`). It stores `language()` for the render thread. The ready-to-craft lines wait while it is open and go out on the update after it closes.
- **Text.** `lang/lang_<code>.txt` (`lang::CODES`, the game's language folders), shipped at `romfs/nativeNX/plugins/wishfinder/lang/`: `[key]` sections with the English (`eng = `) and the translation (`<code> = `), an empty or missing translation showing the English (`core::lang`). `settings::load_language` reads the game language's file on the settings tick after the session shows the language, and again if it changes, and publishes the in-game words (`native::publish_words`: the Hunter's Notes row and help, the page titles and help, Remove, the guide labels, Toggle Wishlist, the popup's `{name}` line; their English stays compiled in as the fallback, and every published set is kept because the game's UI and the `ours` checks hold their addresses) and the window's (`welcome::publish`, keys `welcome.*`; the window opens only once they are). A missing language file falls back to English's.
- **Pictures.** When the window opens, `settings::read_imitation` reads what the pages imitate from the user's game (`core::imitation`): twelve pieces of three `eng/arc/resident_eng.arc` textures (`HD_cmn_icon_GSM_NOMIP` RGBA8: the eight 48-texel cells 36, 13, 21, 2, 9, 14, 22, 68 and the hunt icon at (416, 352); `HD_questCounter_BM_NOMIP` BC3: the star ribbon (0, 0, 72, 42) and quest row (0, 48, 64, 35), each a 26-texel notched cap and a stretched body (no picture draws a page number: the counter and the menu panels leave out their page boxes, and the smithy picture its detail strip, so both scale up); `HD_lobby00_BM_NOMIP` BC3: the pin shield (425, 272, 20, 26); base-size rectangles measured on the decoded atlases), each entry streamed 64 KiB at a time through the SDK's zlib (`GameFiles::inflate_each`) by `core::texture::Cut`, which reads the size from the header, decodes only the BC blocks and texels a piece covers, and averages a larger texture back to base size; packed into one 256x144 atlas. Then the example names in the window's language from the game's text tables (`resident_<code>.arc` `weapon13MsgData`, `itemData`, `CommonMsg` (0, the price format `%dz`; 98, the weapon type), `StartMenuMsg`, and eight `gq.arc` quest names; each index is the same in all seven languages, checked by string count). `rTexture`: format byte 13 (`0x07` RGBA8, `0x13` BC1, `0x17` BC3), the word at +8 holding mip count, width and height (bits 0..5, 6..18, 19..31), Tegra block-linear with 16-GOB blocks over texels or 4x4 blocks. A failure of either half logs once and the pages draw plain shapes or no names. Item tints and the weapon icon's colours are read off the game's screens, not from its data.
- **Drawing.** `welcome::render` from `forge_onImGuiFreeRender`, on the background draw list: the four pages in 1920x1080 units scaled to `io.DisplaySize`, each picture a `Panel` clipped to its rectangle. Text goes through `ImDrawList_AddText_FontPtr`, wrapped by `core::wrap`, at one of five sizes (16, 24, 28, 34, 48; `snap`), because ImGui bakes each size's glyphs into Forge's shared atlas. The legend's icons and the pins are the game's pieces in `native::COLORS` (ImGui multiplies the grey texel by the vertex colour, as the game does), faded for a source turned off.
- **Fonts.** Forge's only font is Roboto Medium, with no CJK glyphs. Traditional and Simplified Chinese use `cjk-hant.otf` / `cjk-hans.otf`, cut by `scripts/cjk_fonts.py` to every character the Chinese text files and the Chinese example names show (verify refuses a font missing one), loaded on first use per context with `NoLoadError`; a missing file logs once and the text falls back to Roboto.
- **Memory.** Everything comes from the game's own heap (Forge's `malloc` is main's), and an ImGui texture costs 8 bytes a texel (its pixels and Forge's GPU copy, `aligned_alloc`). Reading the pictures peaks under 1 MiB for one update (the pieces at file size, the 64 KiB stream buffers, one text table of at most 330 KB); the atlas's pixels are freed once its texture holds them. Measured with ImGui 1.92.8 over all four pages (`work/wishfinder/welcome-harness/`): the glyph atlas grows to 512x256 (Latin) or 512x512 (Chinese), plus the 256x144 picture texture: 1.3 MiB or 2.3 MiB while open. Closing gives the picture texture back (three frames later, marked `WantDestroy` with `UnusedFrames` set, since ImGui counts those only for its own atlases) and removes the CJK font (`ImFontAtlas_RemoveFont`); the glyph atlas is Forge's and stays.
- **Input.** The window reads `forge::input`, which Forge fills from `nn::hid` itself (`forge_input_update` in ImGui's new frame), not from the game: D-pad, L/R or ZL/ZR and the left stick turn pages, up/down move between the two rows, A acts, B or (+) closes. Forge never keeps a press from the game, so while `INPUT_BLOCKED` the hook after `sPad::move` zeroes each pad record's `On`, `Old`, `Trg`, `Rel`, `Chg`, `Rep`, sticks and triggers (66 bytes from +400 of the nine 2896-byte `sPad::Pad` records from `sFestaPad` +0x40; DTI). `sFestaPad::move` builds the gameplay view +0x6b98 and the menu view +0x6bf0 from the selected record's `On` (`0x3de064` reads +0x1d0) after that call, so both come out empty. The block lasts until every button is up after the window closes (or 180 frames), and ends with the window when 60 pad updates pass with no rendered frame.

## Plugin API

Exports in `src/api.rs`, types in `core/src/api.rs`; the contract for other mods' authors, with keys and examples, is `API.md`. A caller finds them in WishFinder's NRO symbol table: Forge exports no plugin symbol lookup, and the SDK's `nn::ro::LookupSymbol` resolves only the game's own modules, so it never finds a plugin's exports. The reader is `mods/wishfinder-mwt-bridge/core/src/lib.rs::nro_symbol` over the loaded NRO mappings, and its tests run it over a real `wishfinder.nro`. Forge loads every plugin before the first `forge_onInit`, so a caller that looks on a later update is unaffected by load order. Version 2 (r11) adds four calls: `wishfinder_smithy_node` answers the row the player is on, false once the Smithy closed or its list stopped changing more than two updates ago; `wishfinder_weapon_owned` the highest level owned; `wishfinder_weapon_step` one `WishFinderEntry` per step of a chain, its key being that step's; `wishfinder_smithy_sound` plays the Smithy's own accept, cancel or deny tone. None of them queues, locks or reads a file, so all four answer on the spot and may be called from a hook. `wishfinder_sync` checks the range is readable and aligned, converts it, and hands it to `forge_onUpdate` through a two-slot mailbox; nothing locks. `wishfinder_add` and `wishfinder_remove` queue requests for the player's own list through a mailbox with one slot per list entry (`api::REQUEST_SLOTS`), so one caller can move a whole line in one update, as R3 does: saved, removable, removed when crafted. Each sync owner's entries replace on every sync, share one limit of 64 apart from the player's 64, never save, show tagged in the panel without a Remove button, and are neither toggled by R3 nor removed by the finish hooks.

## Other mods in the checked windows

Each of the 84 windows in `src/signatures.rs` is 32 bytes and must match exactly, except for another plugin's Forge hook over the first eight bytes (`window_matches`), and except at the atlas lookup `0xb80fd0`, which WishFinder calls but does not hook. MHGU Definitive Edition 2.0.0's IPS (`FB08F1D20FD1204FE7070672777F869B.ips`, 252 records) writes `e28ff771` (`add pc, pc, #0x1c40000`) there. The jump lands at main+0x27c0fd8, which is its subsdk1 text +0xabfd8 when subsdk1 loads at main+0x2715000 (main image 0x2147000, then subsdk0 0x5ce000). There a `b` goes to the wrapper at +0x2b6c, which saves r0-r5, r12, lr and d0-d7 and calls +0xb610 with them. +0xb610 claims only ids whose top 24 bits are 0x4d4800 and whose low byte is below its count, and returns its own 64-byte record for those. For every other id the wrapper runs the displaced `ldr r3, [r0, #0x64]` and returns to main+0xb80fd4. WishFinder asks for ids 9 and 21, so it gets the game's record, and `gui.rs` still checks the record's id, size and texture word. No other record of that IPS falls inside a WishFinder window (`0xa4fb10` is just past the 32 bytes of `0xa4faf0`). Read from DE 2.0.0's files, not from a run.

## The smithy's other owners

My Weapon Tree replaces weapon crafting and upgrades and armor crafting, and hooks the
smithy update `0x6f1ae8` only if that entry still has its original bytes, in its
`forge_onInit`. KatSmithy takes the same entry later: it reads `katsmithy.ini` and
registers its probes in its first `forge_onUpdate`, its log calling that frame `f=1`.
Forge runs the callbacks of every plugin in mod-load order, and `wishfinder` is listed
before both of them, so any rule as weak as "install at the first update" gets there
first and owns the guarded site. WishFinder therefore installs the smithy hook when
`hooks::smithy_covered` reads `0xe51ff004` at `0x6f1ae8`, a Forge hook of someone else:
that install snapshots their branch, so its trampoline runs their hook before ours. If
no hook ever appears, because that mod's probe is switched off in its own ini, the hook
arrives after `SMITHY_WAIT_UPDATES`, 90 updates, a little over three seconds of the
game's 30 fps. `native::SMITHY_OWNER` names which mod it is, the two never being
installed together, and `native::our_screen` gates capture and pins by it: My Weapon
Tree leaves state 5 and state 7 with +0x5c below 7 (armor types; weapons are 7 plus
their table index, as the saved key `41140052` for a W13 rod shows), KatSmithy leaves
state 5 and all of state 7. My Weapon Tree's wish list layout is in
`work/wishfinder/PLAN.md`.

KatSmithy has no released source: it ships as `katsmithy.nro` beside KatLib's
`katlib.nro`, and what it hooks is read from that NRO, from the settings it writes to
`katsmithy.ini` in the save folder, and from the lines it logs. It replaces the smithy's
weapon tree and armor forge lists with its own, which is where it draws and steers; the
weapon upgrade screen stays the game's, its `UPG hook main+0x6f7220` only driving that
screen's own menus from its node list, so the upgrade screen is WishFinder's with
KatSmithy installed and is My Weapon Tree's without it. Its smithy-window probe
registers through KatLib's `katlib_register_hook` at `0x6f1ae8`, WishFinder's smithy site,
and it refuses a target whose first two words are not `E92D41F0 E24DD018`: its ini writes
`hook = 0x6F1AE8 smithy_win first=3 rate=1 guard=0xE92D41F0,0xE24DD018`, and its own log
line for a mismatch ends `NOT hooked`. Where it sets no guard it stacks on whatever is
there, so only the guarded site blocks it, not Forge. Its other ini probes are `0x6f31d8`
(`E92D47F0 E24DD010`), `0x55e4f8` (`E92D4830 E24DD010`) and `0x2831e0`
(`E92D4800 E3A0CC25`); the sites it builds as immediates in `katsmithy.nro` are `0x3de4f8`
(nav), `0x6f7220`, `0xbc0e98` (preview viewport), `0x86d34c` (pad poll), `0x6f2c90` (the
Forge category setter) and `0x70301c` (the upgrade pay WishFinder hooks). Its earlier
`smithyrise.nro` also hooked `0x86e1b4`, `0x86d588`, `0x86d7b4`, `0x86dc98`, `0x1c33c`,
`0x1c358`, `0xa3da50`, `0xa37988` and `0xa4f420`, so **the set moves between builds** and
nothing may key off it. None is one of WishFinder's other three sites, so only `0x6f1ae8`
needs the wait. Its right-stick use is the stick's axis, which rotates the smithy preview
model, not the click (`rotstick = 1`), so R3 is not a KatSmithy control, and it registers
no KatLib pad filter (it does not import `katlib_register_pad_filter`), so the menu-pressed
word at `+0x6bfc` reaches the smithy unmasked. Detection is the same file check as My
Weapon Tree, `app:/nativeNX/plugins/katsmithy.nro`, whose name has already changed once.

Its tree is drawn through the ImGui foreground draw list with the game's icons registered
as textures, so its nodes are draw calls and not native GUI rows: WishFinder's smithy pins
have nothing to attach to there. It exports nothing of its own — its NRO symbol table
defines only the Forge entry points — and its mutable state is bss (`0x2ba000`), so its selection cannot be read from the file; at run time the bridge reads it from the loaded bss of one pinned build. What it publishes is its log: `FULL sel(id*100+lv)=%d
'%s' ...` with `id` = the game's weapon number at window `+0x5e` and `lv` = the row level,
`ARM-WIN W+4=%08X 4C=%u 4D=%u 5C=%08X 5E=%u mode=%d cursor=%u page=%u` (the `5C` low half
is the category), `DIRECT rows(+2) ... cur=%u page=%u 5E=%u` (the eight row `+2` numbers of
the game's page) and `RISE mat id=%d '%s' need=%d box=%d pouch=%d ok=%d`. Its ini keeps
`nav_direct = 1` (it writes the game's page and cursor and checks them with the game's row
numbers; `0` steps the game cursor with injected presses), `upgrade_direct = 1` (A on a
level-above-one node runs the game's own upgrade), `hide_locked = 2` (grey `???` nodes) and
`owned_icons = 1` (the crate icon). It borrows an id for a frame for the preview
(`DIRECT scratch: ... id 11 := weapon 14`, then `... restored to 11`), so a reader takes the
node from `forge_onUpdate` and requires the same triple twice. R3 inside its tree is planned
in `work/wishfinder-katsmithy-bridge/PLAN.md`, with the findings in `FINDINGS.md` beside it.

## Smithy

| Field | Meaning |
| --- | --- |
| +4 byte 0 | State: 1 menu, 2 submenu, 3 weapon or armor list `0x6f31d8`, 5 decorations `0x6f5064`, 6 `0x6f5940`, 7 upgrade `0x6f7220` |
| +5, +6 | Sub-states. The list has focus at state 3 or 5 with +5 = 0, and state 7 with +5 = 0x19 and +6 = 0 (`0x7045dc`) |
| +0x44 | Row confirmed |
| +0x5c | Category: the equipment type (1..5 armor head..legs, 6 talisman/decorations, 7 + table for weapons). Forge sets it at `0x6f2c90` (weapons from byte table `0x1650022` by +0x4d, else +0x4d + 1); Upgrade copies the box item's type at `0x6f7e2c`. 2..6 gates armor's Resort; 1 picks the head preview |
| +0x1f71 | Cursor's row on the page |
| +0x28d4 + row * 0x30 | Row: +2 number, +9 level counted from 0 (the shown level minus one; `main+0x6f9f00` copies it straight into a new item's level bits), +0x14 four {u16 item, u8 count at +2} every 4 bytes. A Decorations row (builder `0x6fdb84`) has +2 the item, +4 the recipe index into the table at window +0x1f18 (`0x4c0e60`: count +0x64, 20-byte objects at +0x6c, item from virtual +0x18), +9 zero |

Key is kind, the row's 0-based level, category and number in one word. Equipment name: `0x13c208(sEquip, category, number)`, then virtual +0xbc with the level. Item name: `sItem::getItemData` `0x194228`, then `rGUIMessage::getMessage` `0xb84114` with data+8 times two on the table at cell `0x18583ac`.

Pad: `*0x188c670` +0x6bfc is menu pressed, the word the smithy copies to +0x6c. Table `0x162aa24` of {output, menu bit}, read by `0x3de4b0`, holds bits 0x2 and 0x4. Select 0x1 and Start 0x8 are verified by `0x65f808` and `0x65f830`; L3 0x2 and R3 0x4 are inference from that layout. No smithy handler, preview slot or cursor mode (table `0x162d0c0`) tests 0x2 or 0x4.

Sounds: `0x54f260(0, n)`, with 1 accept, 2 cancel, 3 deny, as the smithy uses them.

Enough: `0x54ff2c` is pouch `0x19c21c` (`*0x18584b8`) plus box `0x199048` (`*0x1858438`). Both only read their arrays (`0x525878`, called by the box count, reads a flag word), so `forge_onUpdate` re-reads them once a second and when the list changes, and does nothing until both cells are set. Pins use the result.

The row list is UI object slot 2 (`*(this+0x34)+8`), class `cUIOFacilityShopMenu`, in all three list screens. Its update `0x58b908` draws row i on instance `0x16254dc[i]`, which is 7+i, from `+0x2d50 + 0x10 + i*0x18`, the display side of the rows above. Each is `shop_menu.gui` animation 25: root plus Tex_icon (index 1, ID 2, 34x34, at -7,-2), Mes_name, Mes_num and Mes_runk, four sequences, four drawables, no cache prefix, all directly under the root. Atlas `HD_lobby00` is ID 9 there. The update hook checks rows when the page or list signature changes and every eighth frame, because row checks are syscalls.

## Quest row

Same builder and tree as Key Quest Markers, whose DEVELOPMENT.md has the native reference. The counter's update (vtable `0x177d808`, slot 0x24 `0x6e243c`, the slot the smithy's update uses) reaches `0x54d030`, which rebuilds every row with no change check, so the row hook runs each frame the list shows. A row with no pin needed gets no children. A row that needs one gets a shadow (ID `0x574c5331`, black, offset 2) and pin (ID `0x574c5032`), 24x24, created together or not at all, both on one rect.

- **Art.** Atlas ID 21 in `counter.gui`, `HD_cmn_icon_GSM_NOMIP`, 512x1024 in the base game (Modern Weapon Controls ships a 1024x2048 copy), which the row already loads; HD Project does not replace it. It holds the item icons as grey art the game tints by item colour: an item's `mIconType` (itemData record +16, record 44 bytes after an 8-byte header) is its 32-texel cell, ten per row. Ticket 36, head 13, pickaxe 21 and fish 2 match in every language's atlas. The swizzled texture is RGBA8 (4 bytes per texel, block height 16); Revil's converter reads it as 8-bit and shows noise.
- **Shape.** `quests::best_by_shape` gives each shape its first enabled source; `cycle` picks the shape for the second `forge_onUpdate` has counted from `nnosGetSystemTick`. The rect setter `0xa4fb58` stores and marks dirty only on a change, so calling it each frame is free.
- **Smithy rows** take the paw shield (425,272)-(445,298) on `HD_lobby00`, atlas ID 9 there, through `gui::SMITHY_ROW`, at 16x21 with a shadow offset of 1.5, coloured by the guaranteed source.

- **Sizes.** Map: live tree count `0xa38ffc`, plus two. Cache: the resource's drawables, plus nodes beyond its own, plus two, times sixteen, plus eight. Added nodes count as drawable, so a foreign non-drawable node only over-allocates.
- **Draw order.** Walker `0xa494a0` paints in link order: shadow is linked before pin. Priority 3 and 4 keep that through a `0xa4915c` re-sort, and the row's own objects use 0..2.
- **Colour.** The game multiplies vertex colour (`0xa4e0b8`, `0xAABBGGRR`) with the texture, so the art must be white or grey.
- **Position.** (4, 0) on quest rows and (-8, -4) on smithy rows, local to the row's parent node, accepted by the user on Eden.

## Rank and star rows

The counter's page byte `counter+0x3c` is 1 on the rank page and 2..4 on the star page; `info` is `counter+0x3c`. Both pages switch the quest list (`0x65cb3c(counter, 2)`, holder `+0x24`) to GUI identity 4, whose rows are `counter.gui` animation 1 (`Anm_list_v00..07`, instances 8..14 and 24; 18 objects, 9 sequences, 14 drawables), with the quest row's Null ID 14 at the same place and texture ID 7 (index 5) under it: `gui::LIST_ROW` keeps the quest pin's size, place and shadow. Research and addresses: `work/wishfinder/COUNTER_PAGES.md`.

- **Rank rows.** Five: label `info+0x1171+i` (0 Low, 1 High, 2 G Rank, 3 Special Permit, 4 Training, 5 Hunt of the Day, 6 hidden) and flag `info+0x116c+i` (0 locked: the confirm `0x7838c0` refuses it). The confirm sets the star code `info+0x59`: Low 0 in a village and 1 at the hub and pub (`0x508924(_, 2)`), High 2 or 3, G 4; Special Permit goes to page 17, Training 14, Hunt of the Day 19 (list 23).
- **Star codes.** `{s8 first, s8 last, special, special}` at `0x162cdc5 + 4 * code`: 0 village 1..6, 1 hub low 1..3, 2 village 7..10, 3 hub high 4..7, 4 G 1..4; specials 16 (urgent) everywhere, 15 (Event) at the hub. `0x78484c(counter, code, u8 rows[8])` writes the slots the page shows, stopping at a locked star or one with no available quest.
- **Star rows.** Bytes `info+0x61..0x68` (255 empty). Slot 0..13 is quest list `0x1650a2f[slot]` (slot + 1), listed by `0x3bc96c(selector, list)` with count `0x3bc9f8`, selector in cell `0x188ae38`, kept when `0x54af8c(quest, 0xff, 0)` is 1 (progression script `0x3b2174`, special encounter bits).
- **Urgent row (16).** Pool `[0, 2, 1, 3, 4][code]` (`0x1650aa0`): 16 IDs at `selector + 104 + 64 * pool`, count u16 at `selector + 424 + 2 * pool`; available and not cleared (`0x523da4([0x1897f78] + 0x42c, quest)` 0).
- **Event row (15).** The game fills lists 15..17 only when the row is opened (`0x54dcac` starts a save job, `0x3dfa2c`, then `0x3bc234(selector, code)` lists the job's set `[[0x188ad90] + 0xb4]`), and that set is empty at any other time. The downloaded event quests live in the game's save file `system`: header word `0x30` is a shared section (`0xb281`), whose `+0x4618` starts 200 slots of `0x1c00` bytes, `{u32 quest, u32 size, ARC}`; 165 used, 46 of them G, the 46 the game lists. Offset and count are read from saves, not code, so a slot counts only with the ARC magic and an event ID (`quests::event_slot`). `config::read_event_quests` reads the slot headers read-only from `forge_onUpdate` each time a counter page opens (`EVENT_WANTED`); `quests::event_on` is `0x3bc234`'s rule: millions digit 1, ten-thousands digit not 2, `(id / 100) % 100` 0, 1 or 10 for codes 1, 3, 4.
- **Special Permit.** 18 groups of up to 16 IDs at `0x3bc9e0(selector, i)` (`[selector + 0x1b4] + 64 * i`), counts u16 at `selector + 440 + 2 * i`, kept by `0x54af8c`.
- **Marks.** A row shows every source its counted quests have (`quests::source_mask`, cycled by `cycle_sources`), not only each shape's surest: a star of chance rewards is not shown as guaranteed. Worked out again when the page, its rows, the enabled sources, the short items or the counter change, or after two updates without the draw.

## Live item count and weapon table

**Item limit.** `native::item_max`, refreshed once a second from `forge_onUpdate` (`refresh_item_max`): `[[[main+0x18583a8] + 0x1c] + 0x64] - 1`, the loaded `rItemData`'s record count, which the game's lookup `0x192530` (from `0x194228`) bounds IDs by; 1.4.0's 2990 while the table is not loaded or reads past 4096. 2991 records in 1.4.0, 3055 with MHGU Definitive Edition 2.0.0 (its boot log). Captures, the smithy node, item names and API entries (`api::to_entry`) use it.

**Weapon table from the game's files.** `weapon_build::FromFiles`, at every start from the first update (the RomFS needs no save data), 8 table entries an update (6 updates), with no saved copy: it reads the 47 table entries by name, `table\weaponCreateWNN`, `weaponProcessWNN` and `armorCreateA00..04` from `arc/facility/blacksmith.arc` and `table\weaponNNBaseData` from `loc/arc/resident.arc`, the archives the game loads them from, in the file layouts above, and `weapon_build::build` makes the table. A missing entry or archive leaves no table until a town load (`the game's smithy tables are not in its files`). It reads 231,524 bytes and unpacks 560,838 on 1.4.0.

**Weapon table from the loaded tables.** `settings::build_weapon_table`, once a second after the list loads, until built once per session (`src/smithy_tables.rs` has the native contract):
- Each table comes from `0x152960(0, file ID)`, the Smithy window's own lookup (`0x6f0870`): file table `0x15a0ce0`, then the resource manager's find `0xbcba9c` (`sResource` vtable `0x1795948` slot 0x38), which never loads and returns a loaded resource with `+0x48` raised, or 0. Each is copied and released through `0x887660` (slot 0x3c, `0xbc8414`), as the window's destructor `0x6f02fc` does.
- File IDs, matched by `~crc32` of the archive path against the file table: `table\weaponCreateW..` 0xf4a4.., `armorCreateA00..04` 0xf4b2.., `decoCreate` 0xf4b7, `weaponProcessW..` 0xf4b8.., `armorProcessA00` 0xf4c6 in `arc/facility/blacksmith.arc` (loaded with a town area); `weaponNNBaseData` 0xdde4.. in `loc/arc/resident.arc`. Weapon runs follow `weapon_build::TABLES`.
- Count at `+0x64`, contiguous records at `[+0x6c]` (getters `0x192530`, `0x4c0090`). Offsets from the DTI: `cWeaponCreateData` 44 bytes (`mLv +4`, `mNo +6`, `mItem +10`, `mNum +18`), `cWeaponProcessData` 36 (`mNo +4`, `mLv +6`, `mItem +8`, `mNum +16`), `cArmorCreateData` 48 (`mNo[4] +4`, `mItem +14`, `mNum +22`), `cWeaponNNBaseData` 40 (`mDeriveLv[5] +28`, `mDeriveID[5] +33`; `+26`/`+31` for tables 04 and 06, `cLongWeaponBase`).
- A build waits for two reads with the same record count, then `weapon_build::build` (the generator's rules) replaces the one from the files behind `native::WEAPON_TABLE` and the list is republished. On 1.4.0 both are the same bytes (`core/examples/build_weapon_path.rs`, 348,220 bytes), the loose `nativeNX/table/` files equalling the archive entries (47 of 47).

## Quest table

Table version 3; the byte layout is in `core/src/quests.rs`. Record order: guaranteed, reward, large monster, small monster, large intruder, gathering, fishing, secret area gathering; then the quest's facts (map, gathering map, mHagiLv, mPickLv, mFishingLv, mStartType, monsters, intruder slots, small monsters). A large monster's list (and an intruder's) holds its carves and its capture and part break rewards (section Captures and part breaks). After the records: gathering areas per (map, mPickLv), fishing areas per (map, mFishingLv), and the material origins of every quest monster per rank (section Material origins). Pins read only the lists; the three sections are kept for later features.

The plugin builds it (`quest_build`, run by `settings::start_quests` and `build_quests`):
- **Start**, once a second after the list loads, up to 30 tries: list `app:/nativeNX/loc/arc/quest`, `arc/enemy` and `loc/arc/stage/map_com` (`nn::fs::OpenDirectory`, files only, 32 entries a call) and take the sizes of `loc/arc/quest.arc` and `loc/arc/result.arc`. FNV-1a 64 over the table and cache versions, each directory's sorted (name, size) and those two sizes is the fingerprint. A saved `savedata:/wishfinder_quests.bin` (`WLQC`, u32 version 1, u64 fingerprint, u32 length, the table) with that fingerprint is published as is.
- **Building**, every update: 8 `q*.arc` files in name order, 232 updates for 1.4.0's 1,854. Each archive's table is read, then only the wanted entries at their offsets, unpacked by the game's `nn::util::DecompressZlib` (sdk `0x42024`) with a 64 KiB work buffer (zlib 1.2.8 inflate state and 32 KiB window, bump-allocated by `0x41ee0`, NULL past the end). Unpacked size is `flags & 0x1fff_ffff`, and every entry read is zlib (14,154 of 14,154 in 1.4.0 with Definitive Edition 2.0.0).
- **Progress window**, while the quest table builds: one bar for both builds (`settings::publish_progress`: the 47 weapon table entries and the quest files, done counted together, so it only fills; none when only the weapon table builds, 6 updates). `settings::progress` from `forge_onImGuiFreeRender` (render thread) reads `native::BUILD_DONE` / `BUILD_TOTAL` only and draw an input-less, auto-sized window 16 px from the main viewport's bottom-left work corner (pivot 0, 1): one text line and an `igProgressBar` `-FLT_MIN` wide, which fills the content width so both sides keep the window padding. It calls nothing that mints an object in MHGU Recomp's 8192-slot ImGui mirror pool (`igGetMainViewport` reuses one mirror). Plugin and Forge are both soft-float (`llvm-floatabi soft`, Forge `-mfloat-abi=softfp`), so `ImVec2` and `float` arguments pass in core registers.
- **Done**: the table is published, then saved only with 1 MiB of save data left free after it (`nn::fs::GetFreeSpaceSize`). A failed unpack or an unreadable fishing table stops the build with no table; an unreadable quest, monster or map file is left out and counted (`skipped`).

**Definitive Edition's stand-in quests.** The mod's quests name a game boss it swaps for its own monster at spawn (Kushala 0x18 for Gogmazios 0x59, Zinogre 0x39 for Stygian Zinogre 0x139, Gendrome 0xf for Dalamadur's tail ...), and for three monsters run on an area of its own in place of a game stage: the Fortress (26) loads `m28` (Battlequarters), the Sanctuary (18) `m29` (Speartip Crag), the Ruined Pinnacle (24) `m30` (Heaven's Mount), whose map files keep the game stage's internal names. `core/src/definitive_edition.rs` lists its 39 quests from its `allocations.toml` (`standin_id`, `standin_alt`, `quests`, `stage_alias`; tails with their monster), and both builders read it:
- An entry applies only when every stand-in it names is one of the quest's boss records (all 39 do in 2.0.0); then each stand-in record reads as its monster for carves.
- On the alias stage, with `m<folder>` installed, gathering comes from that map file, and fishing keeps the stage's fish rows (the mod keeps the stage number) only for areas whose `m<folder>` area info (`rStageAreaInfo`, type `0x065375d5`) holds a fishing spot. Fishing spots are points of kind 10 or 11 (points from +0x1c, 28 bytes, kind at +16): 24 of the fish table's 25 map-area pairs hold one and no other area does (map 12 area 2 is the exception, so the rule stays off for game stages). None of the three areas holds one.
- Its monsters' captures and breaks are in `mhgu_de/*.bin` (`MH4P`: u16 chunk count at 6, u32 monster at 0x1c, chunks {char[4] tag, u32 offset, u32 size} from 0x20). Its hook on `0x3a3874` (subsdk1 +0x72bc) finds the package by `mEmType`, tries the chunk `BUI` + the mHagiLv digit (a space past 9), then `BUI `, and builds the game's 468-byte record from it: u32 sections (at most 18), u32 records (at most 106), u8 codes[n], u8 counts[n], padding to 4 bytes, the records; with neither chunk the game's own lookup runs. Both builders read the packages first (`de_package`, `breaks_table`); the plugin lists `mhgu_de` (absent without DE: an empty listing, in the fingerprint). Capture appears for every capturable DE monster, none for Gogmazios or the Dalamadurs.
- An alias map's pop set is named after the stage (`m30` holds `stage\m24d\m24d`, `m28` `m26d`, `m29` `m18d`, the last with no gathering); both builders take the set name from the pop list's own name. The game asks for the stage's file IDs (`0xd6cf + 24`), resolved by path hash to those names; DE's file hook (subsdk1 +0x5e44, subsdk1 at main + 0x2715000) returns 0 below ID 0x10700 and serves only its own `FILE` chunk IDs.
- DE's IPS leaves the start code `0x3ad988`, the pop file choice `0x31a404` and the pop set readers alone, and its map_com files are only `m28`..`m30`, so the secret area rule holds beside it. Alias stages skip the rule: their quests' random starts reach every area.
- The file test (a clear target no quest's boss record spawns) finds 37 of the 39 but misses 10776 and 10782 and picks the wrong stand-in in 10778 (`0x439`) and 10780 (`0x4`), so it is not used.
- `quest_build::CACHE_VERSION` names these rules; a table saved under other rules is built again.

On the dump the builder gives `quests.bin`'s bytes (480,102, 1,854 files); over 1.4.0 plus Definitive Edition 2.0.0 both builders give 492,571 bytes for the merged tree (1,893 files, 0 skipped), its 39 quests with their own monsters' carves, breaks and captures. `Builder::finish` writes the sections in the last building update from the monster, map and bui data the quests already loaded. Definitive Edition ships no `result.arc`. A mod's edit that keeps every file size is not seen until the saved file is deleted.

Intruders: the packed mib holds, after the five 13-byte monsters, Zako 3, two EmSet records 10, BossRush 1 and five Appear records 25, then mStrayRand, mStrayStartTime, mStrayStartRand, mStrayLimit_3..5 and mStrayRand_3..5. `0x3ab588` weights slots 3..5 by mStrayRand_3..5, and `0x3aca9c` lets one come when `rand % 100 < mStrayRand`. A slot counts as an intruder when mStrayRand and its own chance are nonzero and not both 100; other slots, and slots 1 and 2, count as large monsters. 189 quests have intruder carves. The branch at `0x3aca50` through `0x3ab2b4(2, 1)` and the limits are unread.

### Captures and part breaks

`hagi_sN` holds carves and drops only (section Material origins). Captures and part breaks are `loc/arc/result.arc` `quest\bui\bui_s0..4` (`rBui`, type `0x0ab54515`, file IDs `0xf05f..0xf063`, whose file-table hashes are those five paths).
- **File and record.** `0x3a3874(quest, emType)` takes the file by the s8 at `[quest+0xa4]+0x2c`, `cQuestData::mHagiLv`, through the file-ID table `0x162a66c`, then the first record whose `mEmType` matches (`rBui::get` `0x399b5c`: `[+0x6c] + i * 468`, count `+0x64`).
- **Record** (reader `0x3559c0`): u16 `mEmType` (monster in the low byte, variant in the high byte, as the quest's monster IDs), 18 interleaved {u8 `mHeadType`, u8 `mHeadItemNum`}, 106 {u8 rate, u8 num, u16 item}; 462 bytes in the file, 94 records a file. The section lookup `0x354484` starts a code's items after every earlier pair's count + 1; the roll in `0x3828e8` reads until rate 255.
- **Codes** (writer `0x3a6f54`, events at quest state `0x188ad90` +0x566, 60 of 6 bytes): capture is 10, a break of part 1..5 is 20..60 (table `0x162a736`); on a Hyper monster (variant 4) in a quest of `mHagiLv` 2 or 4 the code gains 0..2. Which body part a part number is differs per monster and is not used.
- Every record that has sections but no code 10 is a monster that cannot be captured (Kirin, Lao-Shan, Yama Tsukami, the elder dragons, Akantor, Ukanlos, Alatreon, Amatsu, Shagaru, Nakarkos, Valstrax, Ahtal-Ka).
- Intruders: neither capture appender reads whether the monster is a target or an intruder (`0x3a6bc4`; `0x3a828c` in `0x3a7f40`, which appends only for a monster found in its 64 records of 16 bytes at `+0x6d4`), and the roll reads only the event, so an intruder's captures count. The break appender `0x49990` is unread, and no run has shown an intruder's break or capture reward.
- Both builders take every code's items with a rate above 0 into the monster's list (`bui_record`). On 1.4.0 that adds items no other source of the quest gives to 793 quests by capture and 918 by breaks, 388 items in all (Rath Wingtalon on 122 quests).

| Data | Location | Layout |
| --- | --- | --- |
| Quest | `loc/arc/quest/qNNNNNNN.arc`, type 1bbfd18e | Packed mib; the file's monster stride is 13, DTI's 14 is runtime |
| Reward names | Same ARC, type 00e0bb1c | 15 slots of {u32 hash, char[16]} after 8 bytes: b1..b5 boss sets (`quest\boss\setEmMain\`, not rewards), z1..z3, rem1, rem2, add1, add2, sub, supp, plus |
| Rewards | Type 5b3c302d | 8 {flag, count}, 40 {u16 item, u8 amount, u8 weight}; each frame ends with weight 255 past its count |
| Large monsters | `arc/enemy/emNNN_VV.arc`, type 33a84e14 | 26-byte head, 80 {rate, count, u16 item}; quest ID = VV << 8 or NNN |
| Small monsters | Quest ARC type 32ca92f8 (`esl\0`) | 14 u32 offsets at 8; each `ESD\0`, u16 count at +8, 36-byte records from +10, u16 ID first, high byte 0x10, low byte NNN of `arc/enemy/emsNNN_00.arc` |
| Gathering | `loc/arc/stage/map_com/mNN.arc`, type 25fd693f | `IPL\0`; {count1,size1} at 0x10, {count2,size2} at 0x1c; (offset,count) tables at 0x24 and 0x24+size1, offsets relative to their table; {rate, count, u16 item} |
| Gathering areas | Same map ARC, `stage\mNNd\mNNd` (`_easy`, `_tuto`), type 52776ab1 | `IPS\0` (section Secret areas and gathering areas) |
| Fishing | `loc/arc/quest.arc`, `quest/fishData`, type 3e0e02fc | 625 of 24 bytes: map, area, kind, level, 20 u8 rates |
| Captures and breaks | `loc/arc/result.arc`, `quest\bui\bui_sN`, type 0ab54515 | f32 2.0, u32 count, count records of 462 bytes (section Captures and part breaks) |

Rank: `bui_sN` by mHagiLv is the game's own lookup (`0x3a3874`); `hagi_sN` by mHagiLv (1 low, 2 high, 4 G, 3 arena) is inference from census fit and names, its reader unread. Gather file by mPickLv is the game's: 0 easy, 1 low, 2 high, 3 tuto, 4..6 clct1..3, 9 g (section Secret areas and gathering areas). Fish level matches mFishingLv by the same inference. Fish rate index i is item 362+i, also inference: table `0x164bb14` starts 362,362,363,363, and no code reference to it was found.

### Material origins

Origin bits per (monster, rank): 1 body carve, 2 tail carve, 4 another severed part's carve, 8 dropped, 16 shed in the fight, 32 capture, 64 << (n - 1) a break of part n (1..5). Break parts stay numbers: no game data names them.
- **Carve slots.** `rHagi` data at +0x68 is `cHagi_PopListData` {vft, u8 `mIndexTable[22]` at +4, 80 {rate, num, u16 item} at +0x1a}; a slot's list starts at `mIndexTable[slot]` (255 none) and runs to rate 255. Readers: `0xaba9c` takes slot 1, 4 or 7 for carve point type 0, 1, 2 (the record at `[monster+0x75f0]+0x6c + n * 12`, type at byte 0) plus the Hyper shift (`0xa25970`): body, tail (Rathalos slot 4 starts "Rathalos Tail"), another severed part (Bloodbath Diablos, Barroth, Crystalbeard Uragaan only). `0xac0ec` takes 10 + v: dropped (the shift twice for 0x44f Nightcloak Malfestio, none for 0x43c Redhelm Arzuros). `0xabe08` takes 16 + v: shed (the shift only for 0x439 Thunderlord Zinogre). Slot 0 has no reader. Walking the slots gives every file's items exactly as the 80 entries do (650 of 650 files).
- **Breaks.** Part n comes from the monster's `dtbparts` file (`rEnemyDtBaseParts`, object `monster+0x75f0`): 4-byte records {trigger, a, b, part | 0x80} at +0x64, count +0x8c; the trigger is a body part number with no name in the game's data.

### Secret areas and gathering areas

- **Start.** `0x3ad988(sQuest, cQuestData)` picks the start area by map index `(mMapNo % 100) % 28` and `mStartType` (+17, mib byte 21): 1 a weighted pick from the map's list in table `0x1753b60`, 2 another list, anything else area 0, the camp. It sets `sQuest+0x5b mFlgStartSecret` when the map is in mask `0x14079fa` and the area is that map's column-1 entry, the secret area (`quest_build::SECRET_AREA`; Dunes 11). Rank is not read; every real low rank quest is type 0 (the others are "dummy data" 90109..90112 and "DUMMY" 1010160). No walking entrance to a secret area was found.
- **Rule.** An item whose every gathering point is placed only in the secret area leaves gathering; it is secret area gathering when the quest is type 1, else dropped. On 1.4.0: 900 quests lose such items, 434 keep them as secret area gathering. Alias stages (Definitive Edition) are not secret.
- **Files.** `0x31a404` takes the map number and `0x3a8ccc` (`mPickLv` for 0..9, else 1): the pop list is file ID `0xd5b7 + map * 10 + level`, the pop set `0xd707 + map` (`mNNd_easy`) for level 0, `0xd6eb + map` (`mNNd_tuto`) for 3, `0xd6cf + map` (`mNNd`) otherwise; hashes match on map 1 for levels 0..6 and 9.
- **rItemPopSet** (loader `0x319900`): head 0x34 bytes (area count at 8, sections at 0x34, 0x34 + word 7, 0x34 + word 10). Section 1 (`0x319a5c`, read at `0x31a5a0`): per area {offset, count} of 36-byte records, byte 0 a point of the first list. Section 2 (`0x319adc`): per area groups of 28-byte candidate positions. Section 3 (`0x319b28`, read at `0x31ad2c`): per area groups of 6-byte entries {weight, point of the second list, ...}; the reader rolls by weight, so a weight-0 entry never comes out. Area counts are at most 13, so masks are u16.

### Reward rules

`getMainRewards` `0x381d30` and `generateRewards` `0x38211c`: a flag-1 or flag-4 frame forces the first entry into the first slot whatever its weight, and count `0x381fec` clamps to at least 1.

- **Guaranteed:** first nonzero-weight entry of a flag-1 frame in rem1 or rem2, slay outcome only by the user's decision. Also a flag-3 Extra frame whose nonzero-weight entries are one item, item 0 excluded.
- **Possible:** everything else, including flag 4 and conditional Extra frames. Sub `0x382c18` never forces and needs the subquest.

Extra `0x38236c` sets slots and condition by frame flag. Meanings marked inference rest on quest names; the writers are unread, and they only decide labels.

| Flag | Slots | Condition | Meaning |
| --- | --- | --- | --- |
| 3 | 1 | None | Always rolled |
| 5 | 3 | `sQuest+0x52` is 0 or 3 | Not repelled |
| 48 | 2 | Same | Not repelled |
| 6..15 | 1 | `+0x98` >= 1..10 | Inference: targets hunted |
| 16..24 | 1 | `+0x99` >= 10..50 by 5 | Inference: small monsters culled |
| 25..35 | 1 | `+0x9a` >= 10..90 | Delivered items, `0x3b3db0` sums share-box counts |
| 36 / 37 | 1 | `+0x1742` == 0 / == 1 | Inference: arena result |
| 38..47 | 1 | Average of two questPlus percentages >= 10..100, and not repelled | Inference: damage dealt |

`0x3aeda4` sets `+0x52` to 2 when monster HP falls to mGekitaiHp, so 1 and 2 mean repelled.

## Do not

- **Swap or add a pickup sound.** The gather jingle comes from the motion's own sound event: a needed gather reached neither `0x4eef00` (the item-get pose's jingle) nor the quest hunter's add-item `0x3015e0` (r37, r39 runs); the pouch add `0x19b7fc` does see it (r40: `needed=true` for item 392), but `0x54f260(0, 43)`, taken for `lb_sys_chat_reception`, played nothing. Notes in `work/wishfinder/NOTICES.md`.

- **Read the row's map or cache with a fixed size.** Other plugins add children. Key Quest Markers r19 and earlier did, and crash beside this mod when this mod inserts first.
- **Hook `0x65f808`.** It starts with PC-relative loads.
- **Find Definitive Edition's stand-ins from the quest files alone.** Its own table gives 4 quests no file rule gets right (10776, 10778, 10780, 10782).
- **Use `i32::saturating_add`/`saturating_sub`, or rely on `-dsp` to stop them.** They emit QADD/QSUB, which stop the game on Ryubing 1.3.3, and in ARM mode LLVM gates them on v5TE, not on DSP.
- **Use the yellow flag at (424,95)-(472,152) for the pin.** Coloured art cannot tint by source.
- **Take `forge_onUpdate`'s argument as seconds.** It is `sMain::mDeltaTime` (main+0x68), a frame count: 2.0 per frame at 30 fps.
- **Use item icon cell 9 (ore) for a pin.** The German, Italian and Spanish atlases draw it differently from English.
- **Assume a reward's displayed weight is its chance.** The forced first entry ignores it.
- **Count repel rewards as guaranteed.** The user keeps the top mark for a slay.
- **Install the smithy hook at `forge_onInit` when the smithy belongs to My Weapon Tree or KatSmithy.** Each refuses a site whose first bytes are not the game's own, so an early WishFinder install leaves KatSmithy's window probe uninstalled and its lists stop steering the game.
- **Hook `0x55e4f8`, the window factory, to get the smithy window object.** KatSmithy guards it with
  `E92D4830 E24DD010`. The node comes from the window the existing `0x6f1ae8` hook already receives.
- **Sum the smithy rows' three piece slots into a step's cost.** They hold 337 distinct item IDs over all 14 classes
  and the four item slots hold 1,733, with none in common, and the game's own runtime row has no piece slots.
- **Take a box record's level bits, or a row's +9 byte, for the shown level.** Both count from 0; RomFS `mLevel`, `deriveLv` and what the player sees count from 1. Reading them as equal made every owned level one low and every step key miss the finish key.
- **Let a create row replace the process row above level 1.** Those 127 create rows are shortcuts; a chain reaches that level by its upgrade.
- **Read a selected level from the smithy window or its rows.** The window holds the equipment type and the weapon
  number only, and another plugin replaces the display rows, leaving their level byte pointing at another weapon.
- **Decode `weaponNNLevelData.wNNd` for the smithy tree.** Its records are per-level stats (`cWeaponLevelData`: `mNo`, `mLevel`, `mAttack`, `mDefense`, `mAffinity`), not a tree. The parent links come from the last ten bytes of each `weaponNNBaseData.wNNd` record.
- **Read a gear pack at `sPlayer::Instance + 0x7c`.** Nothing verified what that member holds: r11's line printed `kind=255` for it, and the run's `owned` answers came from the box and the in-hand copy instead.
- **Use `uPlayerBase + 0x13c4` as the gear block.** It is a pointer to a 1376-byte `cPlayerParam`
  (`base + 0x5bdc + player*1376` at `main+0x275d44`); reading it directly logs kinds of 150 and 255.
- **Key a weapon step off its level.** Version 3 keyed every step kind 0; version 4 keys kind 0
  where a create row prices that level and kind 1 for a process step. That row sits at the level the
  number is craftable at (table 0 number 8 at level 6) and is missing for numbers
  such as table 11 numbers 6 and 25, whose levels 1..8 all upgrade from a different number.
- **Clear a craft finish's kind 1 twin.** The Upgrade Equipment capture of the level *above* sits at
  the same row byte, so clearing it would delete an entry for a step the player has not made. Only
  the upgrade finish clears the other kind, and only at its own row level.
- **Read KatSmithy's state in WishFinder.** Its bss moves with each build. The KatSmithy bridge alone reads two pinned words of it, with a check that rejects any other build.
- **Key behaviour off KatSmithy's file name, ini keys, log lines or hook list.** The shipped name moved
  from `smithyrise.nro` to `katsmithy.nro`, the hook set moved with it, and the ini is user-editable.
- **Take the smithy node from inside a hook when a Kat-style mod is installed.** It borrows a weapon id
  for one frame for the preview, so the triple is sampled twice in `forge_onUpdate`.
- **Clear that by deferring the smithy hook by one `forge_onUpdate`.** KatSmithy registers its probes in its own first update and Forge runs WishFinder's update first in load order, so r8 took the site at that update and KatSmithy still logged `GUARD MISMATCH: found E51FF004 03432C78, expected E92D41F0 E24DD018: NOT hooked`. Install on `hooks::smithy_covered`, which reads their branch at the site.

## Open items

- Arrival popups are accepted with groups of six, run as opt-in; on by default has not run. Whether 90 updates in town is always late enough is unmeasured (the game refuses earlier requests, and WishFinder retries).
- Runs on Ryujinx and Switch hardware, and game languages other than English.
- The welcome window's input block ran on Eden (r62, r63); the imitation pages, the text files and the release on close have run only in the adapter and as host ImGui renders of every page and language (`work/wishfinder/welcome-harness/`). Unverified in play: whether a stick at rest reads 0 in the pad records (from the DTI type), anything reading input outside them, and touch, which is not cleared.
- A run beside MHGU Definitive Edition 2.0.0 (`TESTING.md`).
- On Eden beside Definitive Edition 2.0.0 the weapon table built from the loaded tables holds 17061 rows: 1.4.0's 16,698 (10,911 weapon steps, 5,787 armor pieces) plus its 223 appended process steps and 140 armor pieces (`EVIDENCE.json`), and a Definitive Edition weapon was listed with its own materials. Open: chains through a bridge on its gear, the loaded-tables build on MHGU Recomp, and both builds on Ryubing.
- The weapon table from the game's files has run only on the host and in the adapter; its time in the game is unmeasured.
- The quest table build runs in the game on Eden (1,893 files with Definitive Edition, 237 updates) and on MHGU Recomp (1,854 files without it, 232 updates; `app:/` listing works there), and a save table whose fingerprint differs from the game's files is rebuilt (`EVIDENCE.json`). Unmeasured: its time per update, and any run on Ryubing.
- Beside KatSmithy, KatSmithy's guarded probes install and its smithy window probe runs through WishFinder's hook (`EVIDENCE.json`). Open there: the item-by-item check of R3 and pins on the weapon upgrade screen, which no log line marks. The fallback path, the hook after 90 updates with the probe switched off in `katsmithy.ini`, is host-tested only, and the smithy split has never run beside My Weapon Tree.
- Save-slot identity is not used: one list per save file, by the user's decision.
- `0x709a08` and `0x709d54` consume one item at a time under `0x709824`. They are unread and assumed not to be WishFinder paths.
- A listed step leaving the list when it is made has not been seen: the run's craft and two upgrades reported the keys a step
  would hold (`00140012`, `01140012`, and `42140012` for the game's own screen, which also clears the kind 0 key), but that
  weapon was not on the list. Item costs against the game's upgrade screen, and whether a row's three piece slots add to them,
  are also still to compare.
- `mods/wishfinder-mwt-bridge` r6 checks `wishfinder_api_version() == 1`, so it refuses this WishFinder (version 7) and logs
  `WishFinder bridge: unsupported WishFinder API version`. It needs its own version that accepts 7.
- Not built: the refresh button, a smithy menu row, and on the Hunter's Notes page the equipment detail panel (the
  decoration skills panel has no start menu object). Costed in `work/wishfinder/PLAN.md` (Native pages, cost study).
- The screen has exactly 8 row instances (`menu_itemPouch.gui` `Anm_mesM00`..`Anm_mesM07`, ids 17..24, table `0x1770bb0`); more rows per page would need new GUI instances built into the native tree.
