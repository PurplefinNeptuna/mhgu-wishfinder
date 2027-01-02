# WishFinder: other mods and its start-up checks

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Start-up checks

At startup hooks::prepare requires the correct program and a nonzero, word-aligned base at most 0xfe000000.
At start WishFinder compares only what its writes depend on (`hooks::check`): the build ID (the GNU note at `0x172e52c`, the last window in `src/signatures.rs`), and the 8 bytes at each of its 24 hook sites (`SITES` in `src/hooks.rs`).
A site whose detour calls the original accepts another plugin's Forge hook (`site_matches`).
The Hunter's Notes page runners `0x790414` and `0x677ee0` skip the original for WishFinder's row, so their bytes stay exact.
A later install, such as the smithy hook after KatSmithy's, re-checks only its own sites.

`scripts/verify.py` checks all 149 windows, 32 bytes each, against the pinned NSO, and that every hook site lies inside one.
The plugin never compares the rest, so another plugin's hook on a function WishFinder only calls cannot turn it off.
The MHGU SDK hooks `0x56e810`, 8 bytes into the `0x56e808` window, so a check of that window fails when the SDK loads first.

MHGU Definitive Edition 3.0.0's, 3.1.0's, 3.1.1's, 4.0.0's and 4.0.1's IPS (`FB08F1D20FD1204FE7070672777F869B.ips`, 286, 321, 324, 461 and 607 records, file offset - 0x100 = main offset) write no record on a hook site or the build note.
The three changes described below affect functions called by WishFinder. Those changes alone do not block its site checks.
Do not check a Definitive Edition word at start: each release moves them, and the start check holds only what WishFinder's writes depend on.
The IPS's jumps (`add pc, pc, #imm`) land on subsdk1 text when subsdk1 loads at main+0x2715000 (main image 0x2147000, then subsdk0 0x5ce000), on a `b` to a stub that saves r0-r5, r12, lr and d0-d7 and calls a handler with them.
The atlas lookup `0xb80fd0` gets `e28ff771` in both (to +0xabfd8, stub +0x3614 and handler +0xd47c in 3.0.0, +0x3a64 and +0xdbbc in 3.1.0, the same code): the handler claims only ids whose top 24 bits are 0x4d4800 and whose low byte is below its count, and returns its own 64-byte record for those; for every other id the stub runs the displaced `ldr r3, [r0, #0x64]` and returns to main+0xb80fd4.
WishFinder asks for ids 9 and 21, so it gets the game's record, and `gui.rs` still checks the record's id, size and texture word.
The item obtained bit `0x19443c` gets `e28ff798` in 3.0.0 (to +0x7f444, stub +0x4344, handler +0x8ad0) and `e28ff799` in 3.1.0 (to +0xbf444, stub +0x47dc, handler +0x9148; the code is the same, only its literal pool differs): the handler replaces the function, returning bit `id & 31` of word `[this + 0x9c + (id >> 5) * 4]` for ids below 3008, as the game's code does, and a bit of its own for its items above that (to 0xbf6).
The smithy picker `0x6fcea8` gets a new last item id at +0x14 for the game's `movw r5, #0xbad` (2989): `#0xbed` (3053) in 2.0.0, `#0xbf5` (3061) in 3.x and `#0xc1b` (3099) in 4.0.0 and 4.0.1.
WishFinder calls the picker and never reads that number.
No other record falls inside a WishFinder window (`0xa4fb10` is just past the 32 bytes of `0xa4faf0`).
Read from DE 3.0.0's and 3.1.0's files (every window checked on main with each IPS applied), not from a run. 3.1.0 also raises a star board from 99 quests to 255: the board getter's stride word `0x3bc9c8` (`movge r0, #396`, 1020 with 3.1.0) sets the count bound the counter pages read (`board_capacity`).
A new hook site, or a code word WishFinder reads, needs the same check: parse the IPS and look for a record there.

## Definitive Edition's equipment box

MHGU Definitive Edition 4.0.2 and later grows `sEquipBox` in place to 4000 hunter records on PC and emulators.
At start it rewrites the boot's size words, `movw`/`movt` at main+0x3d9270 and main+0x3d9278, from 0x3fbf4 (`e30f0bf4 e3400003`) to 0x73828 (`e3030828 e3400007`). 6.1.0 writes 0x78e7c (`e3080e7c e3400007`): its 200 My Sets move only fields past +0x3e04c.
Its `equip_box_patches` (module/build.py) writes those words; run over 1.4.0's main it checks all 313 words it changes against the game's.
The records stay 44 bytes each from +0x1c, so the fields after them move (+0x157dc to +0x2af9c and others); WishFinder reads none of those.
`equip_box::records` reads the two words: either Definitive Edition size gives 4000 records. Otherwise it reads the loop count described under umhguex, never under 2000.
On every character load its hook `equip_box_load` (module/equipbox.c) clears records 2000 to 3999 and fills them only from its own save pair, which it reads only where it allows 4000 entries this session.
So reading 4000 counts no gear that is not there.
The game's box functions WishFinder calls (`0x143894`, `0x144590`, `0x142a38`) carry the mod's own bound changes.
Item counts need nothing: the box counter `0x199048` works its slot count out inline, and Definitive Edition rewrites that formula to 4600 slots.

## umhguex

Read from beta 0.0.4's NRO and checked in the native adapter. Beta 0.0.5 keeps every change in this table. The menu and the lists are also accepted on MHGU Recomp.

| What umhguex changes | What WishFinder does |
| --- | --- |
| The top menu gets a fifth row, and `0x6f23a0` (`bne` to `bhi`) opens Upgrade Equipment for A on any row past the fourth | Takes the sixth row and keeps its A from the update (`native::hold_a`) |
| The list entries move from window +0xcc to +0x3400 | Reads the offset from the `add` at `0x6f9454` |
| `sEquipBox` holds 12800 hunter records; the constructor's count at `0x1413c0` is `mov r4, #0x3200` | Reads that count |
| The game's save file becomes `savedata:/mhgu-loader`, with the event quests where `system` has them | Reads that file when `mhgu_loader.nro` is in the plugins folder |

Its own fifth row stores 4 in +0x4c, and its upgrade hooks act only on 4. WishFinder's row stores 5.

### Its quests, drops and weapon types

Read from beta 0.0.5's code and its emulated start. No run has shown them yet.

- **Finding it.** `umhguex::read` takes the tables from the names the plugin exports: `g_quest_defs`, `g_quest_count`, `g_rewards_event_rows` and `g_roster_monster_count`. Symbols are found through the ELF hash table, because the plugin has 5,438.
- **Quests.** They are in no file. umhguex replaces the resource manager's create (vtable slot 0x30, word `0x1754ad0`). For `loc\arc\quest\qNNNNNNN` it builds the archive and calls the create from a stream, `0xbca65c(manager, stream, class, path, 2)`, with the caller's path pointer.
  - WishFinder calls the create with a path of its own. Its hook on `0xbca65c` knows that pointer, copies the stream and returns 0, so the game never loads the archive.
  - That hook is installed apart from the others. If it fails, only these quests are missing.
  - A quest umhguex redefines replaces the game's file, as in the game.
- **Captures and breaks.** Each monster has five rows of 0x1d4 bytes, one per quest level: the loaded form of the game's `rBui` record. A row with monster 0 is empty.
- **Break names.** umhguex has none. Its variants break their base monster's parts. The new monsters' names are in `quest_words::parts`, from `dtbparts`, the `bodydata` hitboxes on each model, and quest and item text:

  | Monster | Breaks 1 to 5 |
  | --- | --- |
  | Qurupeco `0x28` | Head, Wings |
  | Gigginox `0x29` | Body, Tail, Head |
  | Great Jaggi `0x35`, Baggi `0x36`, Wroggi `0x3b`, Apypos `0xac` | Head |
  | Rukodiora `0xa8` | Head, Wings, Wings (the second stage) |
  | Kuarusepusu `0xaa` | Head, Tail, Back, Front Legs, Hind Legs |
  | Bogabadorumu `0xab` | Head, no break 2, Back, Front Legs |

  A monster umhguex adds later shows only "break" until it gets a row. Gureadomosu `0xa9` has breaks but no reward for them.
- **Carves.** Its monster files in `plugins/extend/enemies` are the game's own format and come before `arc/enemy`.
- **Weapon types.** Equipment types 25 (Accel Axe) and 26 (Tonfas) are weapon tables 18 and 19. Their rows come from the game's lookups `0x6f9658`, `0x70153c` and `0x13c208`, which umhguex hooks for types 25 to 31. WishFinder reads all seven, so a later type needs no change here, and calls them only when all three are hooked. 31 is the highest type a box record's 5 bits hold.
- **Icons.** The type icon table is found through the row builder's literal at `0x6f89f0`, which umhguex points at a longer table.
- **Saved quest table.** The fingerprint holds the plugin's build ID, its quest IDs and its monster files. A table with a missed quest is not saved.
- **Public API.** From version 9 the weapon calls and the smithy node take the added types, 25 to 31. `wishfinder_weapon_parent_full` also answers a parent number above 255.

## The MHGU SDK

The MHGU SDK (`mhgu-sdk.nro`, read at build ID 559686b6, the framework of the Frontier Style weapons: Magnet Spike, Tonfa and the Extreme movesets) adds a top menu row for upgrading its weapons. It does that in two of its hooks, read from its code:

- Its hook on the shop top panel's update `0x592fe0` acts when the panel's labels (+0x54) sit `0xdb0` past its cursor (+0x4c), which is the smithy window's top menu (`+0x2d14 - +0x1f64`), in state 1.
  It copies the label header and the game's four rows to its stack, puts its own row at 3 and the game's fourth at 4, points +0x54 at the copy for the call, then puts it back.
  When the cursor's rows on the page (+0xe) read 4 it sets five rows and moves the cursor down one if it was past row 2.
- Its smithy update hook does the same row change before the update, opens its own screen on A at row 3, and rewrites row 4 to 3 so the game opens its fourth entry; rows past 4 pass through. After the update, a move to row 3 or later puts up help message 80 on its row and 112 on every later row.

Nothing past the game's four rows reaches that copy, so WishFinder's row could never show there.
WishFinder hooks the panel's body `0x592ffc` (`native::top_panel_before`), which `0x592fe0` tail-calls, so it runs inside the SDK's swap whichever plugin loads first (MHGU Recomp loads WishFinder first, Eden the SDK).
When +0x54 is not the window's own table, the body reads WishFinder's copy: the five rows of the SDK's copy and WishFinder's row as the sixth.
It sets six rows and writes the row into the real table too, so `smithy_menu` keeps it as it keeps the row beside Free Transmog.
Six rows on the page also keep the SDK from adding its own count again.
So when the game sets four rows again (B from a submenu), WishFinder goes straight to six and moves a cursor past row 2 down one, as the SDK does when it adds its row.
A on the sixth row stores 5 in +0x4c, which the SDK and the game leave alone.
When the SDK's copy stops coming, the row goes back to the fifth.
Because the SDK runs after WishFinder's smithy hook on MHGU Recomp and puts message 112 up on the move, WishFinder's help line goes up on the next update as well whenever the last top panel was drawn from a copy (`FOREIGN_MENU`).
The SDK hooks about 160 other game functions; none is a WishFinder hook site, and the forwarding sites accept a Forge branch (`site_matches`).
EVIDENCE.json records unitemized SDK acceptance on MHGURecomp.

## The smithy's other owners

KatSmithy hooks the smithy update `0x6f1ae8` only if that entry still has its original
bytes. It reads `katsmithy.ini` and registers its probes in its first `forge_onUpdate`,
its log calling that frame `f=1`. Forge runs the callbacks of every plugin in mod-load
order, and `wishfinder` is listed before it, so any rule as weak as "install at the first update" gets there
first and owns the guarded site. WishFinder therefore installs the smithy hook when
`hooks::smithy_covered` reads `0xe51ff004` at `0x6f1ae8`, a possible Forge hook:
the trampoline preserves that branch. `wl_smithy` runs `native::smithy` before forwarding.
It draws pins, updates the guide and handles the menu after forwarding. If
no hook ever appears, because that mod's probe is switched off in its own ini, the hook
arrives on check 91, after `SMITHY_WAIT_UPDATES` (90 waits), about three seconds of the
game's 30 fps. `native::KATSMITHY` says it is installed, and `native::our_screen` gates capture and
pins by it: KatSmithy leaves state 5 and all of state 7. State 7, substate 0x19, +6 zero,
+0x5c 0x14 and +0x4a 1 select kinsect upgrades, with or without KatSmithy.

My Weapon Tree is not supported. It refuses a smithy update that is already hooked, so its
smithy screens stop working when WishFinder loads first (inference, not run).

KatSmithy has no released source: it ships as `katsmithy.nro` beside KatLib's
`katlib.nro`, and what it hooks is read from that NRO, from the settings it writes to
`katsmithy.ini` in the save folder, and from the lines it logs. It replaces the smithy's
weapon tree and armor forge lists with its own, which is where it draws and steers; the
weapon upgrade screen stays the game's, its `UPG hook main+0x6f7220` only driving that
screen's own menus from its node list, so the upgrade screen is WishFinder's with
KatSmithy installed. Its smithy-window probe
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
nothing may key off it. The shared upgrade hook at `0x70301c` can chain. Only `0x6f1ae8`
needs the wait. Its right-stick use is the stick's axis, which rotates the smithy preview
model, not the click (`rotstick = 1`), so R3 is not a KatSmithy control, and it registers
no KatLib pad filter (it does not import `katlib_register_pad_filter`), so the menu-pressed
word at `+0x6bfc` reaches the smithy unmasked. Detection is a file check,
`app:/nativeNX/plugins/katsmithy.nro`, whose name has already changed once.

Its tree is drawn through the ImGui foreground draw list with the game's icons registered
as textures, so its nodes are draw calls and not native GUI rows: WishFinder's smithy pins
have nothing to attach to there. The inspected older build predates WishFinder API registration and its mutable state is bss (`0x2ba000`), so its selection cannot be read from the file; the retired bridge read one pinned build. Current clients use the WishFinder API. What it publishes is its log: `FULL sel(id*100+lv)=%d
'%s' ...` with `id` = the game's weapon number at window `+0x5e` and `lv` = the row level,
`ARM-WIN W+4=%08X 4C=%u 4D=%u 5C=%08X 5E=%u mode=%d cursor=%u page=%u` (the `5C` low half
is the category), `DIRECT rows(+2) ... cur=%u page=%u 5E=%u` (the eight row `+2` numbers of
the game's page) and `RISE mat id=%d '%s' need=%d box=%d pouch=%d ok=%d`. Its ini keeps
`nav_direct = 1` (it writes the game's page and cursor and checks them with the game's row
numbers; `0` steps the game cursor with injected presses), `upgrade_direct = 1` (A on a
level-above-one node runs the game's own upgrade), `hide_locked = 2` (gray `???` nodes) and
`owned_icons = 1` (the crate icon). It borrows an id for a frame for the preview
(`DIRECT scratch: ... id 11 := weapon 14`, then `... restored to 11`), so a reader takes the
node from `forge_onUpdate` and requires the same triple twice.

Free Transmog 1.7.3 (`free_transmog.nro`, Rust on forge-rs 1.5.0, Recomp build) owns no smithy lists. Its
`forge_onInit` (NRO `0xf5c0`) checks the first words of every site it uses, `0x6f1ae8` among them (`E92D41F0`,
guard `0x4c34`), and on any mismatch installs nothing at all and logs `[free_transmog] unsupported or modified
equipment model functions`. So WishFinder waits for it as for the other two (`FREE_TRANSMOG_FILE`) and chains on at
the first update. Its smithy detour (`0x15130`) opens its own screen on A at top-menu index 4 before the original,
and after it (`0x4c98`) sets the cursor to 5 rows, one page, writes its label to row 4 and stores halfword 9 at
`+0x2d14`, every update in state 1. WishFinder's row is then the sixth (`native::MENU_AT`). It shares no other
site with WishFinder's hooks. Its guard on `0x6f1ae8` also meets KatSmithy's, whichever
installs first keeping the site (inference from the guard bytes, not run).
