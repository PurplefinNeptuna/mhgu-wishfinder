# Wishlist API for other mods

Wishlist exports fifteen C functions (r7 the first five, r18 all of them). Another Forge plugin can use them to
put items on the player's wishlist, keep its own items there, ask what is listed, or
read the Smithy screen the player is standing on. Quest icons and material totals then
include those items like any other.

Your mod does not link against Wishlist. Look each function up by name at run time,
so your mod still loads when Wishlist is missing, and the order the plugins load in
doesn't matter: Forge loads every plugin before it starts any of them.

## Header

```c
#include <stdbool.h>
#include <stdint.h>

typedef struct {
    uint32_t key;       // see "Keys"
    uint16_t items[4];  // game item IDs, 0 for an empty slot
    uint8_t counts[4];  // how many of each
    char name[48];      // shown in the panel; NUL-terminated or cut at 47 bytes
} WishlistEntry;        // 64 bytes, 4-byte aligned

uint32_t wishlist_api_version(void); // 7
bool wishlist_add(const WishlistEntry *entry);
bool wishlist_remove(uint32_t key);
bool wishlist_sync(uint32_t owner, const WishlistEntry *entries, uint32_t count);
bool wishlist_search(uint32_t owner, uint32_t key);

// version 3: reading the Smithy. Version 2 (Wishlist r11) added these four calls and the
// node below; version 3 (r12) rebuilt the weapon steps and added wishlist_weapon_parent;
// version 4 (r14) keys each step as the Smithy makes it.
typedef struct {
    uint32_t state;      // uUIBlackSmith +4, the whole state word
    uint16_t category;   // +0x5c, the equipment type: weapon table + 7
    uint16_t number; // the cursor row's number (row +2), 0 for an empty row
    uint8_t reserved[2]; // always zero: the game carries no selected level here
    uint16_t frame;      // counts every fill since Wishlist loaded
    uint8_t reserved_tail[4]; // always zero
} WishlistSmithyNode;    // 16 bytes, 4-byte aligned

bool wishlist_smithy_node(WishlistSmithyNode *out);
uint8_t wishlist_weapon_owned(uint32_t category, uint16_t number);
bool wishlist_weapon_step(uint32_t category, uint16_t number, uint8_t level,
                          WishlistEntry *out);
bool wishlist_weapon_parent(uint32_t category, uint16_t number, uint8_t level,
                            uint32_t *out);  // version 3: (category << 16) | (number << 8) | level
bool wishlist_smithy_sound(uint8_t kind);  // 0 accept, 1 cancel, 2 deny

// version 5 (r16): chain targets.
bool wishlist_target(const WishlistEntry *entry);
bool wishlist_protected(uint32_t key);

// version 6 (r17): the armor piece under the forge-list cursor.
bool wishlist_smithy_entry(WishlistEntry *out);

// version 7 (r18): any armor piece's craft, from Wishlist's table.
bool wishlist_armor_piece(uint32_t category, uint16_t number, WishlistEntry *out);
```

Check `wishlist_api_version() >= 1` before the version 1 calls, `>= 4` before the Smithy
reads, `>= 5` before the chain calls, `>= 6` before `wishlist_smithy_entry` or an armor node, and
`>= 7` before `wishlist_armor_piece`: the entry layout is unchanged across all four. An older Wishlist exports no
version 3 names, and version 2 published a level in the node where version 3 keeps two
reserved bytes, so look each name up and check the version rather than assuming. Version 3 keys
every weapon step as a craft; version 4 keys each one as the Smithy makes it.

## Two ways to list items

**For the player: `wishlist_add` and `wishlist_remove`.** Use these when the player
asks your mod to add or remove an item, as with a button in a crafting screen. They do
what the right stick does in the smithy: the item joins the player's own list, is saved
in `wishlist.ini`, has a Remove button in the panel, and leaves the list when the player
crafts it, as long as its key is the smithy's (see "Keys"). Adding a key already listed
changes nothing, and so does removing one that isn't. Removing a step a chain target needs is
refused, and removing a chain target takes its chain (see "Chain targets"). The player's own list holds 64
items. `wishlist_add` answers false when the list has no room, counting what is already queued this update; one update carries a whole list of requests, and each call's answer is the only report, so check it.

**For your mod: `wishlist_sync`.** Use this when your mod keeps a list of its own and
Wishlist should mirror it. Each call replaces everything your mod listed before with
`entries`; pass `count = 0` to clear it. `owner` is your tag, four ASCII bytes read as a
little-endian `uint32_t` (`'M' | 'W' << 8 | 'T' << 16` is `MWT`), never 0. The panel
shows your items as `[TAG] Craft: name` without a Remove button. They are not saved, so
send your list again after each start. Keys only need to be unique within your own
entries, and a repeated key is sent once. All mods that sync share one limit of 64
items, apart from the player's 64. Call it when your list changes, or once a second
with the full list.

**Asking: `wishlist_search`.** `wishlist_search(0, key)` is true when the player's own
list has `key`; with your tag it asks about your synced entries.

## Chain targets (version 5)

**`wishlist_target(entry)`** adds `entry` to the player's list like `wishlist_add` when it is not
listed yet, and marks it as a chain target. Use it for the last step of a weapon line the player
asked for, after adding the steps below it. Its chain is every step on the way to it, worked out
from Wishlist's weapon table: the same weapon number at lower levels, and, where its level 1 is a
derive, the parent weapon up to the level the derive starts from, as far back as the derives go
(six parents at most). Only weapon step keys (kind 0 or 1, a weapon category) have a chain, and the
kinds are not compared, so a step saved with an older key still counts.

While the target is listed, the player cannot remove a listed step of its chain: the panel shows no
Remove button for it, the right stick on the Smithy plays the deny tone, and `wishlist_remove`
leaves it. Removing the target itself, by any of those, also removes every step of its chain that
is not a chain target itself and that no other target still needs. A target inside another
target's chain is protected like any other step. Making an item at the Smithy still clears it, step
or target. The marks are saved in `wishlist.ini` as `target = KEY` lines, which an older Wishlist
skips.

**`wishlist_protected(key)`** is true when `key` is on the player's list and a chain target still
needs it. It reads the list as Wishlist's last update published it, so a target queued this frame
protects its steps from the next one.

## Reading the Smithy (version 2)

**Where the player is: `wishlist_smithy_node`.** Which weapon row the player stands on,
even when another mod draws that list. Wishlist fills it from the same hook that takes
the right stick, before it decides whose screen it is, and answers false once the Smithy
is closed or its weapon list stopped changing more than two Wishlist updates ago. Read
it twice in a row: equal `frame` and equal fields mean the row has settled, which is what
a preview or a menu wants before it acts on it. `state` is filled even for an empty row
(`number` 0), so an empty row is told apart from no answer. Only the weapon and armor
list of the game's own smithy object fills the node: `state` low bytes `03 00` (Decorations
is `05 00`, the upgrade list `07 19`) and a `category` that is a weapon table (7..21,
never 12) or, from version 6, an armor type (1..5, head to legs).

**The armor piece there: `wishlist_smithy_entry` (version 6).** On an armor row of that list, fills
one `WishlistEntry` from the game's own row under the cursor: the craft key the forge's finish
reports for it (kind 0, the armor type, the number and the row's level byte), its four materials and
its name. A mod that steers the game's armor list onto a piece, as KatSmithy's armor page does, can
list that piece with `wishlist_add`. False on a weapon row (another mod may have drawn it, so its
bytes are not the weapon), when the row's number is not the window's own (`uUIBlackSmith+0x5e`),
or under the same conditions as `wishlist_smithy_node`.

**Any armor piece: `wishlist_armor_piece(category, number, out)` (version 7).** Fills one
`WishlistEntry` with the craft of armor type `category` (1..5, head to legs) number `number`, from the
game's `armorCreateA00..04` tables shipped in `weaponPath.bin`: key kind 0 at row level 0 (the key the
forge's finish reported for Leather Headgear, `00010001`), the four item slots and the name. A set's
pieces share one number across the five types, so asking each type with the set's number lists the
set. False when the table has no such piece or is not loaded, or the pointer is unaligned or not
writable.

**What is already owned: `wishlist_weapon_owned(category, number)`.** The highest level of that weapon the player owns, as the player sees it (1 for a new weapon), 0 for none. It reads the equipment box and the weapon in
hand, never the wishlist. 0 is also the answer when the equipment box cannot be read, so
treat it as "nothing owned".

**One step: `wishlist_weapon_step`.** Fills one `WishlistEntry` with what the Smithy's weapon
list charges to reach one level of one weapon number. `level` counts from 1, as the tables and the player do. `key` holds the step's own kind and the game's 0-based row level, `level - 1`:
kind 0 where the create file prices that level (the Forge Weapons screen makes it, and its finish
reports exactly that key), kind 1 for a process step, whether the upgrade above the previous level
or the derive of another weapon (the Upgrade Equipment screen makes those, and its finish reports
kind 1 with the same row level). A step made on either screen also clears the other kind's twin at
the same level, so a list saved by an older Wishlist still empties. The
four slots hold exactly what the game's tables list for that level: the create row at a level 1 the create file prices, the process row at every other level that has one, sorted by item ID, with the
unused slots zeroed and counts never above 255. A step the game charges nothing for comes back with four empty slots. False means the tables
carry no row for that level, `category`/`number`/`level` is not a weapon step, or the entry
pointer is unaligned or not writable.

The game's rows also have three piece slots, and they are left out on purpose: they hold
Ore Scrap (2158), Bone Scrap (2164) and Velociprey Scrap+ (2187), which the Smithy screen
does not list either. A level with no row is a refusal, never a free craft.

**The weapon a step comes out of: `wishlist_weapon_parent` (version 3).** A level-1 step the
create file does not price is a derive: it comes out of another weapon at some level. `out`
becomes `(parent category << 16) | (parent number << 8) | parent level`, which hands straight
back to `wishlist_weapon_step` and `wishlist_weapon_owned`. The parent is the shortest derive the
game lists for that number. False when that step is a craft the list prices on its own, when the
tables name no level, or when the parent pointer is unaligned or not writable.

**The Smithy's own tone: `wishlist_smithy_sound`.** `0` accept, `1` cancel, `2` deny: the
same three sounds a right-stick press makes there. False for any other kind.

## Return values and threads

`wishlist_add`, `wishlist_target`, `wishlist_remove` and `wishlist_sync` hand the request to Wishlist's next
update and return at once. True means the request was queued, not that the list
changed; use `wishlist_search` on a later frame to see the result. False means it was
not taken: the hand-off was full (up to 64 add, target or remove requests and two syncs wait
at a time), or the arguments were refused (owner 0, more than 64 entries, or an entry
pointer that is unaligned or not readable). Try again on a later frame.

`wishlist_smithy_node`, `wishlist_smithy_entry`, `wishlist_armor_piece`, `wishlist_weapon_owned`, `wishlist_weapon_step`, `wishlist_protected` and
`wishlist_smithy_sound` answer on the spot: nothing is queued, and a later frame is not
needed to see the result.

Nothing locks, reads files or waits, so you may call from any thread, including from
inside a hook. Materials with an item ID above the game's last item (2990) or a count of
0 are dropped.

## Keys

```c
uint32_t wishlist_key(uint8_t kind, uint8_t category, uint16_t number, uint8_t level) {
    return (uint32_t)(kind & 3) << 30 | (uint32_t)(level & 0x3f) << 24
         | (uint32_t)category << 16 | number;
}
```

`wishlist_smithy_node` answers `state`, `category`, `number` and `frame`, and keeps two reserved
bytes where version 2 published a level. The game carries no selected level on the smithy's weapon
list: it holds the equipment type and the weapon number, and the list rows are display slots another
plugin can rewrite, so their level byte belongs to a row the game built for something else. A mod
that needs a level takes it from the tables with `wishlist_weapon_step`, or asks the player.

With `wishlist_sync`, any key that is unique within your own entries works.

With `wishlist_add`, use the key the smithy row would give, so crafting the item removes
it. Wishlist builds that key from the smithy's own fields when a craft finishes: the
screen's category at `uUIBlackSmith+0x5c` and the row's number and level.

The category is the game's equipment type, the same number the equipment box stores:

| Type | Equipment |
| --- | --- |
| 1, 2, 3, 4, 5 | Armor: head, chest, arms, waist, legs |
| 6 | Talisman; the Decorations list uses it too |
| 7..21 | Weapons: table W00..W14 + 7 (12 is unused) |

| Screen | kind | category | number | level |
| --- | --- | --- | --- | --- |
| Forge Weapons | 0 | weapon type | weapon number | the row's level, counted from 0 |
| Forge Armor | 0 | armor type | armor (series) number | the row's level, counted from 0 |
| Decorations | 2 | 6 | decoration's item ID | 0, or 1 for the second recipe of a decoration that has two |
| Upgrade Equipment | 1 | the piece's type | weapon or armor number | level after the upgrade, counted from 0 |

Where these come from in the game (MHGU 1.4.0, main-relative):

- The Forge list sets the category at `0x6f2c90`: for weapons, from the byte table at
  `0x1650022` by submenu entry (7, 14, 8, 18, 9, 19, 10, 16, 15, 21, 20, 13, 11, 17); for
  the other entries, submenu index + 1. `0x6fcabc` then looks the row up by type and number.
- Upgrade Equipment copies the selected box item's type at `0x6f7e2c`.
- Armor types: the five armor classes' type getters return 1..5, and their name methods
  read text `10 * number + 0..4`, head first (`armorSeriesData`).
- Seen in play: long sword crafts 14, an insect glaive upgrade 20, a decoration 6.

A weapon step from `wishlist_weapon_step` uses these rows: the Forge Weapons kind for a step the
create file prices, and the Upgrade Equipment kind for a process step, always with that step's own
`level - 1`. The panel shows the same kind, and the level for a weapon key.

Weapon and armor numbers are the game's own, as in `arc/facility/blacksmith.arc`
(`weaponProcessW*`, `armorCreateA*`) and the equipment box. The row's level for an
armor craft is not checked yet. A key that doesn't match still lists and counts toward
quests; it just won't leave the list by itself when crafted.

## Example: C++

```cpp
// Resolve the names below from Wishlist's NRO symbol table, walking the loaded plugins:
// Forge exports no plugin symbol lookup, and the SDK's nn::ro::LookupSymbol resolves only
// the game's own modules, so it finds no wishlist_sync in a loaded plugin. The reader is
// mods/wishlist-mwt-bridge/core/src/lib.rs::nro_symbol, driven by src/platform.rs.
template <class F> F wishlist_fn(const char* name); // address from Wishlist's exports

// In forge_onUpdate, after the plugins are loaded:
auto version = wishlist_fn<uint32_t (*)()>("wishlist_api_version");
auto add = wishlist_fn<bool (*)(const WishlistEntry*)>("wishlist_add");
if (version && add && version() >= 1) {
    WishlistEntry e{};
    e.key = wishlist_key(0, 14, 59, 1);
    e.items[0] = 1300; e.counts[0] = 5;
    std::strncpy(e.name, "Giant's Tower", sizeof e.name - 1);
    add(&e); // false: try again next frame
}
```

## Example: Rust (forge-rs)

```rust
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WishlistEntry { pub key: u32, pub items: [u16; 4], pub counts: [u8; 4], pub name: [u8; 48] }

// `find` reads the export out of the NRO mapping's symbol table, at base + st_value.
fn find(name: &[u8]) -> Option<u32>;

type Sync = unsafe extern "C" fn(u32, *const WishlistEntry, u32) -> bool;
// `entries: &[WishlistEntry]` is your current list.
let owner = u32::from_le_bytes(*b"MWT\0");
if let (Some(v), Some(s)) = (find(b"wishlist_api_version"), find(b"wishlist_sync")) {
    let version: unsafe extern "C" fn() -> u32 = unsafe { core::mem::transmute(v as usize) };
    let sync: Sync = unsafe { core::mem::transmute(s as usize) };
    if unsafe { version() } >= 1 {
        unsafe { sync(owner, entries.as_ptr(), entries.len() as u32) };
    }
}
```

`mods/wishlist-mwt-bridge` is a complete forge-rs plugin that does all of this: its
`core/src/lib.rs::nro_symbol` reads the NRO header, MOD0, the dynamic table and the symbol
table, `src/platform.rs` walks the loaded NRO mappings with `svcQueryMemory`, and
`core/tests/nro_symbols.rs` runs the reader over a real `wishlist.nro`. Forge loads every
plugin before the first `forge_onInit`, so a caller that looks on a later update finds
Wishlist whatever the load order was.
