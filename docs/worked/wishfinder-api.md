# WishFinder: API, save files and hooks

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Game knowledge for KatSmithy

WishFinder owns the game knowledge; KatSmithy 8f93b and later read it through the API themselves (the retired `wishfinder-katsmithy-bridge` did before).
`wishfinder_api_version()` is 8 (`wishfinder_weapon_step` answers the forge above level 1 too), the version 1 calls and the 64-byte entry are unchanged, and the contract is `API.md`.
It builds its weapon table, version 7, from the game's files and reads it (`core/src/weapon_path.rs`).
A level the game prices both ways has two rows, the forge and the upgrade: level 1 of 253 weapons that can be forged or derived (Bone Bludgeon 1, or from Bone Hammer 2) and 127 create rows above level 1 (Great Nova's level-5 create row makes Super Nova Lv5, seen in game; its level 1 only derives from Petrified Hammer 4).
KatSmithy showed that row on the Lv1 node (`work/wishfinder/FORGE_ROUTE_PLAN.md`).

- `wishfinder_smithy_node`: state, equipment type, weapon number and a fill counter, filled inside the `0x6f1ae8` hook before the screen gate, so it answers while a Kat-style mod drives that list; two reserved zero bytes before the u16 fill counter and four after it, because the game has no selected level there.
  It also fills on an armor row (types 1..5).
- `wishfinder_smithy_entry` hands out that armor row's craft (`NODE_KEY`/`NODE_ITEMS`, filled with the node from `selected(this, KIND_CRAFT, index)`, so it is the key the forge finish reports) only when the row's number equals window `+0x5e`.
  KatSmithy moves the game's cursor onto the real armor row and forges through the game's list handler there (its `ARMUI synced … idx … page … row` and `ARMUI A: forge … W+0x6C |= 0x2000` lines), while a weapon row is a slot it rewrites, so weapon rows never give an entry.
- `wishfinder_armor_piece` gives any armor piece's craft from `weaponPath.bin`'s armor classes (`ARMOR_CLASS + type`, one level-1 create row per piece from `armorCreateA00..04.acrd`), keyed kind 0 at row level 0, the finish key the game reports for Leather Headgear (`00010001`, `EVIDENCE.json`).
- `wishfinder_weapon_owned`: the highest level owned, from the `sEquipBox` records plus the weapon in hand, reached by loading the pointer the game keeps at `uPlayerBase + 0x13c4` (`main+0x275d78`); each record's level bits plus one, because the game stores the level counting from 0.
- `wishfinder_weapon_step`: one Smithy step per call, the shortest way to that level: kind 0 where a create row prices the level (the forge, also where an upgrade row exists), kind 1 otherwise, with the game's 0-based row level.
  That is the key the Forge screen's finish reports for a craft and the Upgrade Equipment screen's for an upgrade, and the key the upgrade hook builds from the box record; the ordinary weapon upgrade path also reports a listed kind 0 twin.
  The page pay hook reports only PAGE_CRAFTING.
- `wishfinder_weapon_parent`: the weapon a derived first level comes out of; false where the create file prices level 1, though the table keeps that derive for chains. `wishfinder_smithy_sound` plays the Smithy's tone on request.
- One route per weapon level (`Store::twin`): `wishfinder_add` of a weapon step whose level is listed with the other kind changes nothing, so a line queued after another builds on the route listed first; `wishfinder_target` replaces that entry (`Store::place_target`), the player having picked the route, and when it was a target its chain's steps leave with it.
  The Smithy's R3 (`Store::toggle`) does not apply the rule.
- Each add or remove queues one request. The 64 slots are shared. An accepted enqueue does not establish persistence.
  Add checks published count plus pending adds even for duplicates. Target checks that bound only for a new key.
  Replacing a twin can fail this check at capacity before the store sees it.

## Plugin API

Exports in `src/api.rs`, types in `core/src/api.rs`; the contract for other mods' authors, with keys and examples, is `API.md`.
Version 8 hands them to callers, as Purple-lib does: on its first `forge_onUpdate`, WishFinder walks the readable and executable mappings (`memory::code_mappings`), reads each NRO's symbol table (`core/src/nro.rs`, Purple-lib's reader) for `wishfinder_on_register`, and calls each word-aligned, executable one with the static `api::API` table (64 bytes, the exports in `API.md` order, with a null word at +0x38 that KatSmithy reads and skips), then logs how many it called.
Forge runs every plugin's `forge_onInit` before any update, so load order does not matter.
Forge exports no plugin symbol lookup and `nn::ro::LookupSymbol` resolves only the game's own modules, which is why the reader exists; its host test runs it over this build's own NRO against `nm`.
The exports stay for callers built before version 8.
`examples/` holds a C++ and a Rust client that use every call but the packed `weapon_parent` (their own list, the armor piece under the cursor, an armor set, a weapon line with its parents and a chain target).
`verify` compiles the C++ one with the C++ plugin template's flags, requiring no imports and a defined `wishfinder_on_register`, and the header as C.
`test` builds the Rust one without `std`, and `core/tests/examples.rs` runs it through a table typed as `api::Api` over a fake WishFinder and checks that every copy of the table lists the entries in the core's order.
`package` also writes `wishfinder-api-rN.zip` to the delivery folder for other mods' authors: the built book under `wishfinder-book/`, `examples/` and the book's third-party licenses, exactly the files `DISTRIBUTION.json` `archives` lists, so a release ships the same bytes beside the mod ZIP.
After a version bump, `python3 book/build.py --sync` renames that entry and lists the files again.
`book/` is an mdBook 0.5 for mod authors, as Purple-lib's: a guide, a page per API function, the records and reference pages, written by hand from `API.md` and `examples/cpp/wishfinder.h`, plus the three example files included as they are.
`API.md` stays the agents' contract and does not ship.
An API change goes into the book, and its rebuilt `book/html/` (committed, stable file names), in the same commit.
`python3 book/build.py` compiles every C block in the book as C11 and C++20 against the header (a block names what it relies on in a `<!-- check: uses ... -->` comment; `<!-- check: copy -->` requires the block to appear in the header as is), compares each copied struct with the header's, fails on any mdBook error, checks every local link and anchor, and checks the `archives` entry.
`core/tests/examples.rs` checks the table order of `book/src/records/api.md` too.
Version 2 adds four calls: `wishfinder_smithy_node` answers the row the player is on, false once the Smithy closed or its list stopped changing more than two updates ago; `wishfinder_weapon_owned` the highest level owned; `wishfinder_weapon_step` one `WishFinderEntry` per step of a chain, its key being that step's; `wishfinder_smithy_sound` plays the Smithy's own accept, cancel or deny tone.
None of them queues, locks or reads a file, so all four answer on the spot and may be called from a hook.
`wishfinder_sync` checks the range is readable and aligned, converts it, and hands it to `forge_onUpdate` through a queue (`core/src/queue.rs`); nothing locks. Syncs are applied even before the list has loaded, so a mod that syncs every update leaves no queue.
`wishfinder_add` and `wishfinder_remove` queue requests for the player's own list through another, so one caller can move any number of entries in one update, as R3 does: saved, removable, removed when crafted.
Each sync owner's entries replace on every sync, never save, show tagged in the panel without a Remove button, and are neither toggled by R3 nor removed by the finish hooks.

## Save files

`src/config.rs` keeps its files in `savedata:/WishFinder/`: `wishfinder.ini` (the list and settings, format in `core/src/text.rs`), `wishfinder_quests.bin` (section [Quest table](wishfinder-tables.md#quest-table)) and `welcome.bin` (section [Welcome window](wishfinder-welcome.md#welcome-window)).
The two rebuilt files (`config::Saved`) are written only with 1 MiB left free after them. So is a `wishfinder.ini` over 64 KB; a smaller one saves whatever is free.
Every write first calls `nn::fs::CreateDirectory` on the folder and ignores its answer (the folder usually exists; a missing one shows up as the file create failing, which is reported).
MHGU Recomp makes the folder at once with `mkdir` and queues file creates and deletes until the commit (`runtime/services/fs.c`). r72 and earlier kept both at the root: when the folder has no `wishfinder.ini`, the read takes the root one and saves it into the folder, and on any failure keeps using the root file.
When the folder's `wishfinder.ini` loads, the session's first read deletes a root `wishfinder.ini` and `wishfinder_quests.bin` and commits, with no copy kept; every settings save deletes them again in its own commit, because a host that copies a save back without deleting (both `run.sh` scripts) returns them.
The root `wishfinder_quests.bin` is deleted in the commit that saves the new table, so the table is built once more after the update.
Not moved with `RenameFile`: MHGU Recomp renames on disk at once, outside the commit.

`wishfinder.ini` holds one list per save slot, under `[Hunter 1]` to `[Hunter 3]`.
The headings count from 1; a `text::List` array and the game's slot field count from 0.
The settings are shared.
`State::store` holds the shown slot's list and `State::parked` the other two.
Once a second `settings::update` reads the game's slot (`src/save_slot.rs`).
When it differs from the shown one, `show_slot` parks the shown list and shows that slot's, keeping the plugins' entries.
A switch writes nothing, since every save writes all three lists.
Until `sFestaSaveData` exists the shown list is slot 1's.

The slot is `sFestaSaveData +0x40` (cell `0x188c76c`, vtable checked first).
The game's in-game save writes that slot and never sets it ([Save data](../../../../.agents/skills/mhgu-understanding/references/save-data.md#the-loaded-slot)).
A file with list lines before any `[Hunter N]` heading (r149 and earlier) gives every slot that list.
It lacks the headings, so `text::complete` marks it, and the next save tick writes the three sections.

Every write holds the game's save mutex (`src/save_lock.rs`, `sSavedata +0xe80`) from its mount to its unmount, so no WishFinder write handle is open while the game commits ([Save data](../../../../.agents/skills/mhgu-understanding/references/save-data.md)).
`SaveLock::take` checks the cell `0x2120320` holds an object with sSavedata's vtable and calls `TryLockMutex`; it never blocks.
For the settings a held lock reads as storage not ready, which `settings::save` retries each second.
A rebuilt file that meets it (`config::SAVE_BUSY`) waits in `State::pending` and is written on a later second (`settings::builds::write_pending`).

## Hooks

Of the 24 entries in src/hooks.rs::SITES, 22 forward once and accept another Forge hook.
Both start menu runners need exact bytes because they can skip the original on the added row.
Nothing branches to entry+4 (`research xref`), and the prologues have no PC use.
No SEL, MRS or MSR in the hooked bodies (`tests/arm.py`).

| Site | Function | Arguments | Detour |
| --- | --- | --- | --- |
| `0x616cb0` | Normal quest row builder | 7: UI, selected, page, new, other, cursor, eight quest pointers | After: pins |
| `0x6f1ae8` | `uUIBlackSmith` update, vtable `0x177d988` slot 0x24 | this | Before: capture or page input. After: pins, guide and menu |
| `0x6fbcfc` | Pays and consumes for a confirmed row; called by craft `0x6fb224` and upgrade `0x70301c` | this | Before: finished, from the screen (state 3 craft, 7 upgrade; state 3 inside `0x70301c` is skipped) |
| `0x70301c` | Upgrades one box record, then pays (`0x6fbcfc` at `0x7035d0`); called by Upgrade Equipment (`0x702de8`) and by KatSmithy's tree with the Forge list's state 3 up | this | Before and after: `upgraded`, from the box record |
| `0x58b908` | Every shop's list object update (`cUIOFacilityShopMenu`, vtable `0x176e8ac` slot 0x4c runs `0x58b8f0`, which ends in the only branch here) | list object | After: `shop_list`, the page's header and the card's Displaying texts |
| `0x592ffc` | The body of every shop's top panel update (`cUIOShopTopPanel`), tail-called by `0x592fe0` | panel | Around: on the smithy's top menu, when the panel reads another plugin's copy of the labels (the MHGU SDK's), the body reads WishFinder's copy with its row added; the pointer goes back after it |
| `0x54d674` | The counter's detail panel dispatcher (village and hub, every frame from the list draw) | list, info, mode | After: the quest pages |
| `0x780bc4` | `uUIQuestBoard`'s detail draw | board, show | After: the quest pages, when shown |
| `0x614b14` | `cUIOQuestInfo`'s draw, run each frame by the start menu's Quest Info page runner `0x6728a8` (village, hub and quest menus) | window | After: the quest pages in Quest Info |
| `0x19b7fc` | The shared pouch add | pouch, item, amount, flags | Before, from an assembly stub (`call_hooks.rs`): the rare pickup jingle's note |
| `0x4ef090` | The realtime jingle request: `strb r1, [r0, #0xd5]; bx lr`, 13 callers | sound control, jingle | Before, from a stub: the rare pickup jingle may change r1 from 1 or 2 to 3 |
| `0x6fdf14` | Decoration: consumes, pays, adds the item; called from `0x6f513c` | this | Before: finished |
| `0x7918d8` / `0x6793d0` | Start menu slot 0x9c, fills the submenu rows: village and hub `uUILobbyStartMenu` (vtable `0x177e424`) / in-quest `uUIQuestStartMenu` (`0x177aeb8`) | this | After: Hunter's Notes row 6 |
| `0x792490` / `0x6786d0` | Slot 0xb0, "has a submenu" for a top index; sizes the submenu cursor | this, top index | After: cursor 6 rows to 7 |
| `0x66fd7c` | Slot 0x8c, the submenu help line, both menus | this | After: row 6's line |
| `0x79119c` / `0x6783bc` | Slot 0x78, the open page's close, run at level 3 by the close-all `0x66ffb4` ((+)); Hunter's Notes' case is `0x678598`, the pouch page's `0x671a04` | this | Before: closes WishFinder's page (`0x188bec`, `release`) |
| `0x790414` / `0x677ee0` | Slot 0x68, runs the open page each frame; 0 stays, 2 goes back | this | Instead, for row 6 only: the WishFinder page |
| `0x5bb5ac` | Item Pouch row draw | pouch | After: restore icons and names, show owned and needed counts, release stale page state |
| `0xbaade4` | `sPad::move`, called each frame only from `sFestaPad::move` `0x3ddf1c` (vtable `0x1754954` slot 0x1c, `bl` at `0x3ddf24`) | pad | After: empties the pad records while the welcome window blocks input |
| `0x782af8` | `uUIQuestCounter` list draw, tail-called by its update `0x781e34` (vtable `0x177e2d4` slot 9); runs the rank, star or quest row builder for the page | counter | After: rank and star row pins |

`0x6fd690` checks scraps after Yes on the wishlist page. Decorations bypass that check. `native::upgrade_record` picks the box record as `0x70301c` does (index and setter in the equipment reference, Smithy window and its code), and `upgraded` reports only when its type, level or number changed.
