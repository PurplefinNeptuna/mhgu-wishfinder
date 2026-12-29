# WishFinder: development and research

**Current state.** r178 is a DEVELOPMENT candidate that has not run. Its quest pages show every way a quest gives a material, with percents, areas, part names and each intruder's chance to appear at the player's hunter rank, and list material types too. They keep each monster's materials together on the fewest pages, and wrap lines by the game font's own letter widths. The last accepted build is r177, on MHGURecomp beside Definitive Edition 6.1.0-pre.4. The last release is r163, PUBLISHED as the GitHub release `r163`. The player's list, the synced lists, the material totals, the request queues and the quest pages have no size limit; only the save data's free space does. The scan of Definitive Edition's quest list falls back to a built-in 3.1.1 list when it fails. No quest page has shown a crystal line in play. It needs Key Quest Markers r20 or later beside it.

## What it does

- **Quest counters** pin the list's materials (section [Quest row](docs/worked/wishfinder-quests.md#quest-row)). *[Quest pages](docs/worked/wishfinder-quests.md#quest-pages)* list them per quest after the game's pages in exactly four places (section [Quest pages](docs/worked/wishfinder-quests.md#quest-pages)): the counter's detail panel at the receptionist and at the multiplayer quest board, and the start menu's Quest Info in the village or hub and in a quest.
- **Smithy R3** (L3 with `[Smithy] stick = left`, `native::LEFT_STICK`) toggles entries; the stick's "Toggle WishFinder" shows in the game's button guide on every list R3 serves, under KatSmithy only the upgrade and decoration lists (section [Button guide](docs/worked/wishfinder-guide.md#button-guide)). An Insect Glaive's kinsect screens are state 7 with +0x5c 0x14 and +0x4a 1 (`native::kinsect_screen`): on the level-up list (sub-states 0x19, 0) R3 lists the row as kind 3 (`KIND_KINSECT`: type 20, the kinsect's ID, its target level from 0) named by `native::kinsect_name` (`0x13f518` on the equipment cell, `cInsectData` +0x34, message cell `0x1856b64`), pins show only there, and the pay step `finished` reports that key, so a made level-up leaves the list; on the smithy page a kinsect entry gives the window type 0 (the header fill skips its rows, the preview draws nothing, `0x6f9b30`), hides panel 20 and draws the kinsect window in panel 5 instead of the preview (`native::kinsect_panel`: the kinsect menu's lower panel `0x704218` is panel 6, the same class, filled by `0x57e698` then `0x57f468(panel, weapon, 0, set, 0, 0x8004, 0, 0)` from the window's equipment set +0x20f0 wearing a copy of the row's source glaive with the entry's kinsect and level, as the level-up preview `0x6f9b18` changes it; two pages, `0x54edec(+0x1f88, 2, 5, keep)`; panel 5 stays hidden for a row with no source), prices 0 (`0x7019fc`), takes the kinsect icon and counts as owned the glaives carrying that kinsect at its level (`native::kinsect_owned`: type-20 records, +0x10 ID, +0x11 level) (`work/wishfinder/KINSECT_PLAN.md`). Hunter's Notes gives a kinsect row no stand-in record and sets the kinsect's icon on sheet 1 after the pouch draw (`native::kinsect_icon`: `0x56e6a8(object, instance, part, 1, icon)`, icon 49 - `cInsectData` mType or 47 for mType 0, the value at window +0x3094 and the level-up row's own icon, 47 for Bullshroud in the r101 log; color `0x560d3c` of 0); its description shows that icon, rarity 0 and the kinsect's name. Do not use icon 82: it is the jelly screen's flask (`0x707094`). With My Weapon Tree none of this runs (`our_screen` gives it armor-only state 7), at the tester's request. The smithy screen is split by owner (state 5, state 7, `native::SMITHY_OWNER`): the smithy hook arrives when `hooks::smithy_covered` sees the other plugin's branch at `0x6f1ae8`, or after 90 updates if their probe is off.
- **Material types** (`core/src/material_types.rs`): an entry keeps the one type its recipe asks for (`Entry::mtype`, saved as `type = KEY TYPE:POINTS`). In the needs a type is the ID `0x8000 | number`, so types sort after items.
  - `Types::owned` counts each piece once: an item's own need first, then a type still short. Three or more types sharing materials can read a few points low.
  - `Costs` gives every smithy key its type, from the same tables as the steps. It fills entries that came without one: lists saved by r163 and older, and other mods' entries. All armor upgrades share one table, kept under category 0.
  - The game loads the type table and names only in a village, so `native::refresh_types` copies both there. Until the first village of a launch a type reads 0 points and has no name.
  - A quest that gives any material of a short type gets its icon. The quest pages give the type its own lines.
- *[Hunter's Notes](docs/worked/wishfinder-notes.md#hunters-notes)* gets a seventh row, "WishFinder", opening the game's own Item Pouch screen: entries on L, materials as owned/needed on R (`native::owned_needed`, written over the count text the pouch draw `0x56fde0` sets each frame), in the game's language, closing with the menu on (+) (section [Hunter's Notes](docs/worked/wishfinder-notes.md#hunters-notes)).
- **Arrival popup**, on unless turned off (`[Popup] notify = off`; an older file's `ready` line is ignored, because r42 to r44 saved their default of off there): after loading a save and after each quest, every own entry that can be made now and is not a chain's step, up to six to a popup, "**Giant's Tower lv5** is ready to craft." for crafts and upgrades alike; in a quest, also each such entry a wishlisted pickup just completed (section [Arrival popups](docs/worked/wishfinder-guide.md#arrival-popups)).
- *[Welcome window](docs/worked/wishfinder-welcome.md#welcome-window)*, once per launch at the first arrival after loading a save, unless `[Welcome] show = off` (its "Never show this window again", or the panel's "Welcome window after loading a save"): four pages on using the smithy, the Wishlist page and the quest icons, in the game's language (section [Welcome window](docs/worked/wishfinder-welcome.md#welcome-window)). Loading a file that lacks a setting's line (`text::complete`) marks the list dirty, so the next save tick writes every setting.
- *[Rare pickup jingle](docs/worked/wishfinder-guide.md#rare-pickup-jingle)*, on unless turned off (`[Pickup] jingle = off`, the panel's "Wishlist pickup sound" or Mod Options): picking up a material the list still needs plays `item_gets02` in place of `item_gets` (section [Rare pickup jingle](docs/worked/wishfinder-guide.md#rare-pickup-jingle)).
- **Decoration keys**: level 1 is the second of a decoration's two recipes (`native::second_recipe`: the row keeps its recipe index at +4, `decoCreate.dcd` is sorted by item and its 33 two-recipe decorations sit side by side), so each recipe pins, toggles and clears on its own row.
- **Entry names** in the panel give the kind and, for every weapon key, the level it reaches, level 1 included (`Craft: Defender lv1`, `Upgrade: Petrified Blade lv2`).
- **Chain targets** (`wishfinder_target`, `wishfinder_protected`, `Store::targets`, saved as `target = KEY` lines): a target's chain comes from the weapon table (`impl Chains for Table`), by the shortest route: a kind-0 target at a level the create file prices has none; any other weapon target takes the same number from the level below it down to the nearest forgeable level, and with none, then each derive parent from its derive level down by the same rule, until a forgeable level or a weapon with no parent; only the target's kind is read. The table build leaves out a derive that leads back to its own weapon, and one whose parent number does not fit a byte, and logs both (`weapon_build::Skipped`). A listed step another target needs refuses removal from the panel, the Smithy's R3 (`Row::protected`) and `wishfinder_remove`. Removing a target takes every step of its chain that is not a target, not the player's own and that no other target needs (`Store::withdraw`); a finished craft still clears anything (`Store::remove`). The player's own entries (`Store::own`, saved as `own = KEY` lines) are those the Smithy's R3 adds, and a plugin's adds (`Store::fresh`) that no target reaches once an update passes with no request (`Store::settle`), so a chain whose steps and target arrive over two updates keeps its steps. A file without `own` lines keeps the older rule: every step goes with its chain.

## How it works

Design, hooks and native detail are in `docs/worked/`: [WishFinder: the Hunter's Notes page](docs/worked/wishfinder-notes.md), [WishFinder: the smithy page](docs/worked/wishfinder-smithy.md), [WishFinder: quest rows and pages](docs/worked/wishfinder-quests.md), [WishFinder: button guide, popups and jingle](docs/worked/wishfinder-guide.md), [WishFinder: welcome window](docs/worked/wishfinder-welcome.md), [WishFinder: API, save files and hooks](docs/worked/wishfinder-api.md), [WishFinder: weapon and quest tables](docs/worked/wishfinder-tables.md), [WishFinder: other mods and its start-up checks](docs/worked/wishfinder-other-mods.md).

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
`weaponPath.bin`. `weaponPath.bin` version 6 comes from the Smithy's own RomFS tables, **one row per Smithy step**, with an
eight-byte head `{u16 number, u16 level | 0x8000, u8 items, 3 parent bytes}` and four bytes per item; levels
stay 1..15. A **forge** row (`0x8000` set) is a `weaponCreateW<table>.wcd` row (`rWeaponCreateData`, 38-byte
rows keyed `mLevel, mNo`, four items `{u16 item, u8 count, u8 key}` at +6) at its own `mLevel`, which is not
always 1. An **upgrade** row is a `weaponProcessW<table>.wpd` row (`rWeaponProcessData`, 32-byte rows keyed
`mNo, mLevel`, four three-byte items `{u16 item, u8 count}` at +4, then `mCategory` and `mRank`), the step from
the level below or, at level 1, the derive. A level with both keeps both, the forge first (380 levels: 253 at
level 1, 127 above). Level 1's process row of a number the create file prices and nothing derives into is
dropped: no screen offers it. A process row with no materials stays as a step with no items. A level neither
file lists is absent, and the mod reads that as a refusal. A derive whose parent number does not fit a byte
is dropped where the create file prices level 1, so appended tables (Definitive Edition's) never fail the
build for it; elsewhere it is an error, as before.
The three parent bytes name the
weapon a level-1 upgrade row derives from, and are zero on every other row;
they come from the last ten bytes of each record of `weaponNNBaseData.wNNd`, five `{u8 deriveLv,
u8 deriveID}` pairs read as the end of the record, inverted so each number knows the weapon it comes out
of at the lowest level any weapon lists for it. The row's three piece slots are left out: they hold no
item ID any item slot holds (measured over all 14 classes in the mhgu-understanding `references/weapon-crafting-data.md`).
Armor follows as five classes `0x101..0x105` (`ARMOR_CLASS` + armor type), one flagged level-1 row per
piece from `armorCreateA00..04.acrd` (42-byte records: up to four series numbers u16 at +0 that share the recipe, such as a blademaster set and its gunner twin (Bnahabra X 798, 799), each a piece of its own; four `{u16 item, u8 count, u8}`
at +10, piece slots after them, left out; the u16 at +8 varies and is not a level).
On 1.4.0 it is 356,452 bytes, 19 classes, 1,592 weapon
numbers, 11,291 weapon step rows and 5,787 armor pieces, levels to 15, at most four items in a row, and
its header says version 6 so a wrong table is refused.
`tests/de_scan.py DE_FOLDER [--source DIR]` checks the scan on an installed Definitive Edition: the same bytes as `definitive_edition.rs` over 3.1.1, or `allocations.toml` read with the mod's rules. `tests/table.py` checks the quest table and the reward rules, `tests/weapon_path.py` every create and process row against the game's files, both rows of a level priced both ways (380, 253 of them at level 1), the parents, the four-items-in-one-step limit and that no step row holds a Scrap. `tests/arm.py` runs each detour in all sixteen GE patterns. `tests/native_adapter.py` runs the compiled NRO over real game code for the draw walker, constructors, setters, cleanup and destructors, with Forge, the kernel, file system, allocators and GPU as doubles. It proves no pixels. Each case runs the parts in `tests/adapter/` in order (`PARTS`) in one namespace: setup, the fake game functions (`fakes.py`, whose `trace` hands each call to `fakes_system.py`, `fakes_gui.py`, `fakes_game.py` and `fakes_screens.py` in turn), start, then one file per area; a part that ends its case raises `Finished` with the result. New checks go in their area's part, and a new area gets its own. The core crate's tests are in `core/tests/`, one file per module (the crate root's window check in `windows.rs`), with shared builders in `core/tests/support/`.

## Files

| File | Holds |
| --- | --- |
| `core/src/store.rs` | The list, keys, summed needs |
| `core/src/quests.rs` | Quest table reader and source order; a quest's material list |
| `core/src/ways.rs` | How a quest gives each material: the table's lists and their reader |
| `core/src/quest_page.rs` | The quest pages' text: lines, wrapping, page split |
| `core/src/quest_words.rs` | The quest pages' words, and the part each break number is |
| `core/src/de_scan.rs` | MHGU Definitive Edition's stand-in quests, areas, added intruders and upgrades, read from the mod's loaded code |
| `core/src/de_frenzy.rs` | Its frenzy rows and crystal groups: which monsters roll Frenzy Crystals or Zenith Wyvern Gems |
| `core/src/definitive_edition.rs` | Its 3.1.1 quests: the plugin's fallback when the scan fails, and `generate_quests.py`'s only source |
| `core/src/quest_build.rs` | The quest table from the game's files, as `generate_quests.py` builds it; fingerprint and saved-file format |
| `core/src/quest_record.rs` | One quest's record: its reward rules over the reward files, its facts and its bytes |
| `core/examples/build_quests.rs` | Host run of that builder over a dump, compared with `quests.bin` |
| `core/src/weapon_build.rs` | The weapon step table from Smithy records, as `generate_weapon_path.py` builds it; `FromFiles` reads them from the game's archives |
| `core/src/material_types.rs` | Material types: their data, the points owned, each recipe's type |
| `src/native/types.rs` | The village's copy of the types and names; the one-pass box and pouch count (`Held`) |
| `src/smithy_tables.rs` | The game's loaded Smithy and BaseData tables, taken and released through its own lookup |
| `core/examples/build_weapon_path.rs` | Host run of `FromFiles` over a dump's two archives, compared with `weaponPath.bin` |
| `core/src/weapon_path.rs` | `weaponPath.bin` reader: refuses a wrong magic or version, any offset past the file and rows out of order, then answers a level's step (the forge first), its upgrade row, its parent, and the shortest-route chain (`steps`); tests in `core/tests/weapon_path.rs` |
| `tests/weapon_path.py` | `weaponPath.bin` craft rows, two upgrade steps, no double count, one step per row and no Scrap |
| `core/src/text.rs` | `wishfinder.ini` format (settings, one list per save slot), load and save order; tests in `core/tests/text.rs` |
| `src/save_slot.rs` | The save slot the game has loaded, from `sFestaSaveData` |
| `core/src/queue.rs` | Lock-free hook to update hand-off, one allocation per value |
| `core/src/published.rs` | A lock-free list one writer publishes; it moves to a bigger block and never frees the old one |
| `src/native/lists.rs` | The published lists: the player's entries, their chain totals, synced entries, material totals |
| `src/native/mod.rs` | What the hooks do: shared atomics and queues, memory and call helpers, sound, help line, button guide |
| `src/native/equipment.rs` | Names, owned counts, box records, prices, descriptions, the smithy node for the API |
| `src/native/smithy.rs` | Smithy R3 toggles, pins, the top menu row, the craft and upgrade reports |
| `src/native/smithy_top.rs` | The top menu beside a plugin that draws it from its own copy of the labels (the MHGU SDK) |
| `src/native/smithy_page.rs` | The smithy's Wishlist page: rows, game-built craft rows, craft dialogs |
| `src/native/smithy_picker.rs` | The value-material picker on that page |
| `src/native/smithy_remove.rs` | Y on that page: remove an entry or its chain |
| `src/native/smithy_upgrade.rs` | Upgrades on that page: the source copy, the game's target row, the upgrade |
| `src/native/quest_pins.rs` | Pins on the quest counter's quest rows |
| `src/native/counter_pages.rs` | Marks on the counter's rank, star and Deviant pages, and what a mod's row listed |
| `core/src/counter_rows.rs` | What each rank row is, by its label |
| `src/native/quest_page.rs` | The quest pages on the counter's and the board's detail panel; the shared list and page text |
| `src/native/quest_info.rs` | The quest pages in the start menu's Quest Info |
| `src/native/notes.rs`, `src/native/notes_materials.rs` | The Hunter's Notes page; its materials and description windows |
| `src/native/notices.rs` | The arrival popup, the welcome trigger, pad clearing |
| `src/native/words.rs` | The native screens' words per game language |
| `src/gui.rs` | Pin creation on a row |
| `src/settings/mod.rs` | List ownership, publishing to the hooks, load and save, under a mutex |
| `src/settings/builds.rs`, `src/settings/assets.rs`, `src/settings/panel.rs` | The quest and weapon table builds; the language file, welcome pictures and event quests; the Plugin UI panel |
| `src/hooks.rs` | Install, rollback and detours |
| `src/call_hooks.rs` | Assembly entry stubs for the rare pickup jingle: the pouch add and the realtime jingle request |
| `src/native/pickup.rs` | The rare pickup jingle |
| `src/welcome/` | The welcome window (render thread): `mod.rs` its words from the text file, input and `render`; `resources.rs` the fonts and icon texture; `canvas.rs` colors, frame and drawing; `pages.rs` the imitation panels and pages |
| `src/purple_lib.rs`, `core/src/purple_lib.rs` | The optional Mod Options page and the Help topic that opens the welcome window; Purple-lib's records |
| `core/src/lang.rs` | The text files' format and parser |
| `core/src/texture.rs` | Cutting pieces from a streamed `rTexture` (RGBA8, BC1, BC3, block-linear, any multiple of the base size) |
| `core/src/imitation.rs` | The pictures' pieces and example names, the GMD reader, the atlas packing |
| `core/src/letters.rs` | The game font's letter widths, for the quest pages' wrapping |
| `core/src/wrap.rs` | Line wrapping: Latin and Korean at spaces, Chinese between characters |
| `scripts/cjk_fonts.py` | Cuts `assets/cjk-hant.ttf`, `assets/cjk-hans.ttf` and `assets/cjk-kore.ttf` from Noto Sans CJK Medium to the characters the Chinese and Korean text files and example names show (Korean's names from the MHGU-Korean 1.0.5 archives in the inputs' `korean-1.0.5/`); `assets/FONTS.json` records the sources and hashes |
| `lang/lang_<code>.txt` | Every word WishFinder shows in the game, English beside each translation |
| `scripts/generate_quests.py` | `quests.bin` from a dumped RomFS: the reference the plugin's builder is held to |
| `scripts/generate_weapon_path.py` | `weaponPath.bin` from a dumped RomFS |

Hooks take no locks and do no file I/O. They read the published lists (`lists.rs`) and push to queues; both allocate, which Forge's heap allows in any thread and hook; `forge_onUpdate` applies those, publishes, and saves.

## Do not

- **Ask `Chains::reaches` once per pair of entries.** Each call walks the weapon table. `Store::places` walks once per entry: 0.6 ms for 300 upgrades on the host, against 9 ms.
- **Accept any stage and folder in a Definitive Edition map record.** The base game's own `m01d`..`m27d` exist too, so 104 false records hid 6.0.0's ten maps.
- **Walk the monster array without the registry ID shape.** Without it, a string-pointer table just before 6.0.0's array passed as an entry, and the scan failed.
- **Pass `sQuest +0xa4` (`mpQuestData`) to `rQuestData::getData`.** It is the running quest's `cQuestData` already (`mpQuestDataRes` +0xa0 is the resource); through `getData` every quest read as ID 0 and Quest Info in a quest listed nothing.
- **Split a quest page's lines over `Mes_name01` and `Mes_name02`.** The label draws in its own slate colour and the value starts lower, so the first line stood apart; one tagged text in the label spaces them evenly.
- **Hide the list's pane 16 for "Displaying".** Pane 16 is the card under the rows for armor below the head and for decorations; hiding it took their card away. The page writes kind 1 instead.
- **Wait for the last welcome texture to be destroyed before opening again.** A build that did opened nothing seen from the Help topic on Eden and MHGU Recomp; `welcome::atlas_texture` keeps or replaces that texture, which works on both.
- **Remove the CJK font on close (`ImFontAtlas_RemoveFont`).** MHGU Recomp 0.17.2 and 0.17.5 pull the font's fields back after the call has freed it (`m_after(a1)` in `ig_ImFontAtlas_RemoveFont`, `runtime/forge_imgui_thunks.inc`) and crash in host libc; in both crash logs r12 held WishFinder's GOT slot for that function.
- **Swap the gather sound in the motion events or at `0x3015e0`.** A gather adds through `0x19b7fc`, not `0x3015e0` (r39, r40), and the hunter's motion sound events do not depend on the item (r136). The popup's own show sound is `0x54f260(0, 5)` from `0x5b3d6c` (r137); `0x54f260(0, 43)` played nothing in a quest (r40). Notes in `work/wishfinder/NOTICES.md`.
- **Count a hook's silence as a negative.** r37's `0x4eef00` hook logged no call all session and was read as "a gather never calls it", which sent r39 to r137 elsewhere. Log one known call of the same hook before trusting its absence.

- **Read the row's map or cache with a fixed size.** Other plugins add children. Key Quest Markers r19 and earlier did, and crash beside this mod when this mod inserts first.
- **Hook `0x65f808`.** It starts with PC-relative loads.
- **Find Definitive Edition's stand-ins from the quest files alone.** Its own table gives 4 quests no file rule gets right (10776, 10778, 10780, 10782).
- **Copy a module past its bss start for a table scan.** On Eden with Definitive Edition 3.1.1 the copy held a longer run of tour-like records than the real tours table.
- **Scan for Definitive Edition's upgrade array.** 4.0.0's compiler folds its three entries into code; a match found elsewhere is another table. Its frenzy rows give the upgrades.
- **Look for `port_quest_maps` when entries lack `stage_mask`.** In 3.1.1 a table of u16 pairs passes for one record (1025, stage 2).
- **Use `i32::saturating_add`/`saturating_sub`, or rely on `-dsp` to stop them.** They emit QADD/QSUB, which stop the game on Ryubing 1.3.3, and in ARM mode LLVM gates them on v5TE, not on DSP.
- **Use the yellow flag at (424,95)-(472,152) for the pin.** Coloured art cannot tint by source.
- **Take `forge_onUpdate`'s argument as seconds.** It is `sMain::mDeltaTime` (main+0x68), a frame count: 2.0 per frame at 30 fps.
- **Use item icon cell 9 (ore) for a pin.** The German, Italian and Spanish atlases draw it differently from English.
- **Assume a reward's displayed weight is its chance.** The forced first entry ignores it.
- **Count repel rewards as guaranteed.** The user keeps the top mark for a slay.
- **Install the smithy hook at `forge_onInit` beside KatSmithy or Free Transmog.** Each refuses a site whose first bytes are not the game's own, so an early WishFinder install leaves KatSmithy's window probe uninstalled and its lists stop steering the game.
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
- **Raise the API version without appending a table entry.** KatSmithy 1.5.0 calls the slot at +0x38 for any version above 8 (`katsmithy.nro` `0x6b3ac`, a language read); r142's version 9 crashed it.
- **Read KatSmithy's state in WishFinder.** Its bss moves with each build. KatSmithy hands WishFinder what it needs through the API.
- **Key behaviour off KatSmithy's file name, ini keys, log lines or hook list.** The shipped name moved
  from `smithyrise.nro` to `katsmithy.nro`, the hook set moved with it, and the ini is user-editable.
- **Take the smithy node from inside a hook when a Kat-style mod is installed.** It borrows a weapon id
  for one frame for the preview, so the triple is sampled twice in `forge_onUpdate`.
- **Clear that by deferring the smithy hook by one `forge_onUpdate`.** KatSmithy registers its probes in its own first update and Forge runs WishFinder's update first in load order, so r8 took the site at that update and KatSmithy still logged `GUARD MISMATCH: found E51FF004 03432C78, expected E92D41F0 E24DD018: NOT hooked`. Install on `hooks::smithy_covered`, which reads their branch at the site.
- **Read the material type names from cell `0x18583b0`.** Leaving a village frees the table and keeps the pointer.
- **Count many items with `0x199048`.** It walks the whole box for each item; `native::Held` reads it once.

## Open items

- The new quest page lines are accepted at the counter and in a quest. Open: whether area numbers match the in-game map, whether a named break gives its material, and whether the longest lines, now measured by the font's widths, stay inside both screens.

- Arrival popups are accepted with groups of six, run as opt-in; on by default has not run. Whether 90 updates in town is always late enough is unmeasured (the game refuses earlier requests, and WishFinder retries).
- Runs on Ryujinx and Switch hardware, and game languages other than English.
- The welcome window's input block ran on Eden (r62, r63); the imitation pages, the text files and the release on close have run only in the adapter and as host ImGui renders of every page and language (`work/wishfinder/welcome-harness/`). Unverified in play: whether a stick at rest reads 0 in the pad records (from the DTI type), anything reading input outside them, and touch, which is not cleared.
- On Eden beside Definitive Edition 3.0.0 the weapon table built from the loaded tables holds 17083 rows, against 1.4.0's 16,698 (10,911 weapon steps, 5,787 armor pieces) (`EVIDENCE.json`). Which `TESTING.md` steps that run covered is not itemized. Open: chains through a bridge on its gear, the loaded-tables build on MHGU Recomp, and both builds on Ryubing.
- The weapon table from the game's files has run only on the host and in the adapter; its time in the game is unmeasured.
- The quest table build runs in the game on Eden (1,902 files with Definitive Edition 3.0.0, 238 updates) and on MHGU Recomp (1,854 files without it, 232 updates; `app:/` listing works there), and a save table whose fingerprint differs from the game's files is rebuilt (`EVIDENCE.json`). Unmeasured: its time per update, and any run on Ryubing.
- Beside KatSmithy, KatSmithy's guarded probes install and its smithy window probe runs through WishFinder's hook (`EVIDENCE.json`). Open there: the item-by-item check of R3 and pins on the weapon upgrade screen, which no log line marks. The fallback path, the hook after 90 updates with the probe switched off in `katsmithy.ini`, is host-tested only.
- The slot read followed every slot loaded on Eden and Recomp. That `sFestaSaveData +0x40` never changes in a menu during play is read from the bytes alone, and Ryubing has not run it.
- `0x709a08` and `0x709d54` consume one item at a time under `0x709824`. They are unread and assumed not to be WishFinder paths.
- A listed step leaving the list when it is made has not been seen: the run's craft and two upgrades reported the keys a step
  would hold (`00140012`, `01140012`, and `42140012` for the game's own screen, which also clears the kind 0 key), but that
  weapon was not on the list. Item costs against the game's upgrade screen, and whether a row's three piece slots add to them,
  are also still to compare.
- Not built: the refresh button, a smithy menu row, and on the Hunter's Notes page the equipment detail panel (the
  decoration skills panel has no start menu object). Costed in `work/wishfinder/PLAN.md` (Native pages, cost study).
- The screen has exactly 8 row instances (`menu_itemPouch.gui` `Anm_mesM00`..`Anm_mesM07`, ids 17..24, table `0x1770bb0`); more rows per page would need new GUI instances built into the native tree.
