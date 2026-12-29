# WishFinder API for other mods

WishFinder exports fifteen C functions (r7 the first five, r18 all of them). Another Forge plugin can use them to
put items on the player's wishlist, keep its own items there, ask what is listed, or
read the Smithy screen the player is standing on. Quest icons and material totals then
include those items like any other.

Your mod doesn't link against WishFinder. It exports one function, `wishfinder_on_register`, and
WishFinder r70 and later call it with a table of the other functions. Without WishFinder nothing
calls it, and your mod loads and works as it would anyway.

## Header

```c
#include <stdbool.h>
#include <stdint.h>

typedef struct {
    uint32_t key;       // see "Keys"
    uint16_t items[4];  // game item IDs, 0 for an empty slot
    uint8_t counts[4];  // how many of each
    char name[48];      // shown in the panel; NUL-terminated or cut at 47 bytes
} WishFinderEntry;        // 64 bytes, 4-byte aligned

uint32_t wishfinder_api_version(void); // 8
bool wishfinder_add(const WishFinderEntry *entry);
bool wishfinder_remove(uint32_t key);
bool wishfinder_sync(uint32_t owner, const WishFinderEntry *entries, uint32_t count);
bool wishfinder_search(uint32_t owner, uint32_t key);

// version 3: reading the Smithy. Version 2 (WishFinder r11) added these four calls and the
// node below; version 3 (r12) rebuilt the weapon steps and added wishfinder_weapon_parent;
// version 4 (r14) keys each step as the Smithy makes it.
typedef struct {
    uint32_t state;      // uUIBlackSmith +4, the whole state word
    uint16_t category;   // +0x5c, the equipment type: weapon table + 7
    uint16_t number; // the cursor row's number (row +2), 0 for an empty row
    uint8_t reserved[2]; // always zero: the game carries no selected level here
    uint16_t frame;      // counts every fill since WishFinder loaded
    uint8_t reserved_tail[4]; // always zero
} WishFinderSmithyNode;    // 16 bytes, 4-byte aligned

bool wishfinder_smithy_node(WishFinderSmithyNode *out);
uint8_t wishfinder_weapon_owned(uint32_t category, uint16_t number);
bool wishfinder_weapon_step(uint32_t category, uint16_t number, uint8_t level,
                          WishFinderEntry *out);
bool wishfinder_weapon_parent(uint32_t category, uint16_t number, uint8_t level,
                            uint32_t *out);  // version 3: (category << 16) | (number << 8) | level
bool wishfinder_smithy_sound(uint8_t kind);  // 0 accept, 1 cancel, 2 deny

// version 5 (r16): chain targets.
bool wishfinder_target(const WishFinderEntry *entry);
bool wishfinder_protected(uint32_t key);

// version 6 (r17): the armor piece under the forge-list cursor.
bool wishfinder_smithy_entry(WishFinderEntry *out);

// version 7 (r18): any armor piece's craft, from WishFinder's table.
bool wishfinder_armor_piece(uint32_t category, uint16_t number, WishFinderEntry *out);

// version 8 (r70): the functions above as a table, handed to your plugin.
typedef struct {
    uint32_t version;    // what wishfinder_api_version returns: 8 or more
    bool (*add)(const WishFinderEntry *entry);
    bool (*remove)(uint32_t key);
    bool (*sync)(uint32_t owner, const WishFinderEntry *entries, uint32_t count);
    bool (*search)(uint32_t owner, uint32_t key);
    bool (*smithy_node)(WishFinderSmithyNode *out);
    uint8_t (*weapon_owned)(uint32_t category, uint16_t number);
    bool (*weapon_step)(uint32_t category, uint16_t number, uint8_t level, WishFinderEntry *out);
    bool (*weapon_parent)(uint32_t category, uint16_t number, uint8_t level, uint32_t *out);
    bool (*smithy_sound)(uint8_t kind);
    bool (*target)(const WishFinderEntry *entry);
    bool (*protected_)(uint32_t key);
    bool (*smithy_entry)(WishFinderEntry *out);
    bool (*armor_piece)(uint32_t category, uint16_t number, WishFinderEntry *out);
} WishFinderApi;    // 56 bytes on the Switch's 32-bit ARM

// r142, still version 8: wishfinder_weapon_step answers the forge at every level the Forge list
// makes, not only at level 1.

// Your plugin defines and exports this. WishFinder calls it.
void wishfinder_on_register(const WishFinderApi *api);
```

Each table entry is the WishFinder function named `wishfinder_` plus the entry's name, and the rest
of this page uses those full names. The one exception is `protected_`, which is
`wishfinder_protected`: `protected` is a C++ keyword.

## When you get the table

Define `wishfinder_on_register` in your plugin and export it the way you export `forge_onInit`.
WishFinder looks the name up in your plugin's symbol table, so it never calls a function you didn't
export. In Rust, `#[unsafe(no_mangle)] pub extern "C"` exports it.

WishFinder calls it once, on its first `forge_onUpdate`. Forge runs every plugin's `forge_onInit`
before any `forge_onUpdate`, so whatever your `forge_onInit` set up is ready, and load order doesn't
matter. Keep the table, or the entries you use. It stays valid for as long as the game runs.

Check `api->version >= 8` before you use it. Version 8 is the first that hands the table over and it
has every call on this page. The version rises only when an entry is appended at the end, and a
caller calls only the entries this page names: a version above the one you were written for
promises nothing about a slot you can't name. KatSmithy 1.5.0 calls offset 0x38 when
the version is above 8, so a version 9 without that entry crashes it. If your second
`forge_onUpdate` comes and `wishfinder_on_register` hasn't been called, WishFinder isn't installed,
is switched off or is older than r70.

The entry layout hasn't changed since version 1. Older WishFinders still export these functions by
name, with two differences: version 2 put a level in the node where version 3 keeps two reserved
bytes, version 3 keys every weapon step as a craft where version 4 keys each one as the Smithy
makes it, and before r142 `wishfinder_weapon_step` answers the upgrade at a level above 1 that
the Forge list also makes.

## Two ways to list items

**For the player: `wishfinder_add` and `wishfinder_remove`.** Use these when the player
asks your mod to add or remove an item, as with a button in a crafting screen. They do
what the right stick does in the smithy: the item joins the player's own list, is saved
in `wishfinder.ini`, has a Remove button in the panel, and leaves the list when the player
crafts it, as long as its key is the smithy's (see "Keys"). Adding a key already listed
changes nothing, and so does removing one that isn't. A weapon level is listed once, by one route:
adding a weapon step whose level is listed with the other kind (0 forged, 1 upgraded) changes
nothing either, so a line queued after another builds on the route already listed. Removing a step a chain target needs is
refused, and removing a chain target takes its chain (see "Chain targets"). The player's list
has no size limit, and one update can carry any number of requests. WishFinder r163 and older hold 64 items: there,
`wishfinder_add` answers false when the list is full, so check each call's answer.

**For your mod: `wishfinder_sync`.** Use this when your mod keeps a list of its own and
WishFinder should mirror it. Each call replaces everything your mod listed before with
`entries`; pass `count = 0` to clear it. `owner` is your tag, four ASCII bytes read as a
little-endian `uint32_t` (`'A' | 'B' << 8 | 'C' << 16` is `ABC`), never 0. The panel
shows your items as `[TAG] Craft: name` without a Remove button. They are not saved, so
send your list again after each start. Keys only need to be unique within your own
entries, and a repeated key is sent once. A synced list has no size limit.
In WishFinder r163 and older, all mods that sync share 64 items; a call with more than 64 answers false, and items past
the shared 64 are dropped. Call it when your list changes, or once a second
with the full list.

**Material types.** Some upgrades and armor crafts also cost points of a material type, such as Ore. The entry has no
field for it. WishFinder looks the type up by the entry's key and lists it, so send the smithy's key. A step whose
four materials are all empty may still cost points.

**Asking: `wishfinder_search`.** `wishfinder_search(0, key)` is true when the player's own
list has `key`; with your tag it asks about your synced entries.

## Chain targets (version 5)

**`wishfinder_target(entry)`** adds `entry` to the player's list like `wishfinder_add` when it is not
listed yet, and marks it as a chain target. Use it for the last step of a weapon line the player
asked for, after adding the steps below it. A target whose level is listed with the other kind
replaces that entry, since the player picked this route; when the replaced entry was a target, the
steps only its chain needed leave with it. Its chain is every step on the way to it by the shortest
route, worked out from WishFinder's weapon table. A target keyed kind 0 at a level the Forge list
makes is forged directly and has no chain. Any other weapon target is an upgrade: its chain is the
same weapon from the level below it down to the nearest level the Forge list makes, where the chain
starts; with none on the way, down to level 1 and on into the weapon its level 1 derives from, from
the derive's level down by the same rule, as far back as the derives go. So
Bone Bludgeon 1 keyed kind 1 chains Bone Hammer 1 and 2, keyed kind 0 nothing, and Bone Bludgeon 3
chains Bone Bludgeon 1 and 2. Only weapon step keys (kind 0 or 1, a weapon category) have a chain,
and only the target's kind is read: a step's kind is not compared, so a step saved with an older
key still counts.

While the target is listed, the player cannot remove a listed step of its chain: the panel shows no
Remove button for it, the right stick on the Smithy plays the deny tone, and `wishfinder_remove`
leaves it. Removing the target itself, by any of those, also removes every step of its chain that
is not a chain target itself and that no other target still needs. A target inside another
target's chain is protected like any other step. Making an item at the Smithy still clears it, step
or target. The marks are saved in `wishfinder.ini` as `target = KEY` lines, which an older WishFinder
skips.

**`wishfinder_protected(key)`** is true when `key` is on the player's list and a chain target still
needs it. It reads the list as WishFinder's last update published it, so a target queued this frame
protects its steps from the next one.

## Reading the Smithy (version 2)

**Where the player is: `wishfinder_smithy_node`.** Which weapon row the player stands on,
even when another mod draws that list. WishFinder fills it from the same hook that takes
the right stick, before it decides whose screen it is, and answers false once the Smithy
is closed or its weapon list stopped changing more than two WishFinder updates ago. Read
it twice in a row: equal `frame` and equal fields mean the row has settled, which is what
a preview or a menu wants before it acts on it. `state` is filled even for an empty row
(`number` 0), so an empty row is told apart from no answer. Only the weapon and armor
list of the game's own smithy object fills the node: `state` low bytes `03 00` (Decorations
is `05 00`, the upgrade list `07 19`) and a `category` that is a weapon table (7..21,
never 12) or, from version 6, an armor type (1..5, head to legs).

**The armor piece there: `wishfinder_smithy_entry` (version 6).** On an armor row of that list, fills
one `WishFinderEntry` from the game's own row under the cursor: the craft key the forge's finish
reports for it (kind 0, the armor type, the number and the row's level byte), its four materials and
its name. A mod that steers the game's armor list onto a piece, as KatSmithy's armor page does, can
list that piece with `wishfinder_add`. False on a weapon row (another mod may have drawn it, so its
bytes are not the weapon), when the row's number is not the window's own (`uUIBlackSmith+0x5e`),
or under the same conditions as `wishfinder_smithy_node`.

**Any armor piece: `wishfinder_armor_piece(category, number, out)` (version 7).** Fills one
`WishFinderEntry` with the craft of armor type `category` (1..5, head to legs) number `number`, from the
game's `armorCreateA00..04` tables shipped in `weaponPath.bin`: key kind 0 at row level 0 (the key the
forge's finish reported for Leather Headgear, `00010001`), the four item slots and the name. A set's
pieces share one number across the five types, so asking each type with the set's number lists the
set. False when the table has no such piece or is not loaded, or the pointer is unaligned or not
writable.

**What is already owned: `wishfinder_weapon_owned(category, number)`.** The highest level of that weapon the player owns, as the player sees it (1 for a new weapon), 0 for none. It reads the equipment box and the weapon in
hand, never the wishfinder. 0 is also the answer when the equipment box cannot be read, so
treat it as "nothing owned".

**One step: `wishfinder_weapon_step`.** Fills one `WishFinderEntry` with the shortest way the
Smithy makes one level of one weapon number. `level` counts from 1, as the tables and the player do. `key` holds the step's own kind and the game's 0-based row level, `level - 1`:
kind 0 where the create file prices that level (the Forge Weapons screen makes it directly, and its
finish reports exactly that key), otherwise kind 1, the process step: the upgrade above the previous
level or the derive of another weapon (the Upgrade Equipment screen makes those, and its finish
reports kind 1 with the same row level). A level the game prices both ways answers the forge: level 1
of 253 weapons that can also be derived (Bone Bludgeon 1, or from Bone Hammer 2), and 127 levels
above 1 (Great Nova's forge makes Super Nova 5, which also upgrades from Great Nova 4). An upgrade
also clears the kind 0 twin at the same level, so a list saved by an older WishFinder, which keyed
every step kind 0, still empties; a forge clears only its own kind 0 key. The four slots hold exactly what the game's tables list for that row,
sorted by item ID, with the unused slots zeroed and counts never above 255. A step the game charges nothing for comes back with four empty slots. False means the tables
carry no row for that level, `category`/`number`/`level` is not a weapon step, or the entry
pointer is unaligned or not writable.

**Walking a line down.** A chain takes the shortest route below the level the player picked: on each
weapon, start at the highest level still needed that `wishfinder_weapon_step` answers with kind 0,
and go below it only when there is none. Before r142 that can only be level 1; from r142 it
can be any level. To list the upgrade of a level the Forge list also makes (the player chose it on
your screen), build that entry yourself: key kind 1, the upgrade materials from your own screen's recipe
(no call returns them for such a level), and the steps below it. Bone Bludgeon 1 (type 9, number 38) is
`0x00090026` forged and `0x40090026` upgraded from Bone Hammer 2; the book's Keys page writes out both
entries.

The game's rows also have three piece slots, and they are left out on purpose: they hold
Ore Scrap (2158), Bone Scrap (2164) and Velociprey Scrap+ (2187), which the Smithy screen
does not list either. A level with no row is a refusal, never a free craft.

**The weapon a step comes out of: `wishfinder_weapon_parent` (version 3).** A level-1 step the
create file does not price is a derive: it comes out of another weapon at some level. `out`
becomes `(parent category << 16) | (parent number << 8) | parent level`, which hands straight
back to `wishfinder_weapon_step` and `wishfinder_weapon_owned`. The parent is the shortest derive the
game lists for that number. False when the Forge list makes that level 1 (even where it can also be
derived, as the shortest route needs no parent), when the
tables name no level, or when the parent pointer is unaligned or not writable.

**The Smithy's own tone: `wishfinder_smithy_sound`.** `0` accept, `1` cancel, `2` deny: the
same three sounds a right-stick press makes there. False for any other kind.

## Return values and threads

`wishfinder_add`, `wishfinder_target`, `wishfinder_remove` and `wishfinder_sync` hand the request to WishFinder's next
update and return at once. True means the request was queued, not that the list
changed; use `wishfinder_search` on a later frame to see the result. False means it was
not taken: owner 0, or an entry pointer that is unaligned or not readable. WishFinder r163 and older
also answer false when 64 requests or two syncs are waiting. Try again on a later frame.

`wishfinder_smithy_node`, `wishfinder_smithy_entry`, `wishfinder_armor_piece`, `wishfinder_weapon_owned`, `wishfinder_weapon_step`, `wishfinder_protected` and
`wishfinder_smithy_sound` answer on the spot: nothing is queued, and a later frame is not
needed to see the result.

Nothing locks, reads files or waits, so you may call from any thread, including from
inside a hook. Materials with an item ID above the game's last item (2990) or a count of
0 are dropped.

## Keys

```c
uint32_t wishfinder_key(uint8_t kind, uint8_t category, uint16_t number, uint8_t level) {
    return (uint32_t)(kind & 3) << 30 | (uint32_t)(level & 0x3f) << 24
         | (uint32_t)category << 16 | number;
}
```

`wishfinder_smithy_node` answers `state`, `category`, `number` and `frame`, and keeps two reserved
bytes where version 2 published a level. The game carries no selected level on the smithy's weapon
list: it holds the equipment type and the weapon number, and the list rows are display slots another
plugin can rewrite, so their level byte belongs to a row the game built for something else. A mod
that needs a level takes it from the tables with `wishfinder_weapon_step`, or asks the player.

With `wishfinder_sync`, any key that is unique within your own entries works.

With `wishfinder_add`, use the key the smithy row would give, so crafting the item removes
it. WishFinder builds that key from the smithy's own fields when a craft finishes: the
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
| Kinsect level up (r99) | 3 | 20 | the kinsect's ID (`insectData` index, 20 Bullshroud) | the kinsect's level after it, counted from 0 |

Where these come from in the game (MHGU 1.4.0, main-relative):

- The Forge list sets the category at `0x6f2c90`: for weapons, from the byte table at
  `0x1650022` by submenu entry (7, 14, 8, 18, 9, 19, 10, 16, 15, 21, 20, 13, 11, 17); for
  the other entries, submenu index + 1. `0x6fcabc` then looks the row up by type and number.
- Upgrade Equipment copies the selected box item's type at `0x6f7e2c`.
- Armor types: the five armor classes' type getters return 1..5, and their name methods
  read text `10 * number + 0..4`, head first (`armorSeriesData`).
- Seen in play: long sword crafts 14, an insect glaive upgrade 20, a decoration 6.

A weapon step from `wishfinder_weapon_step` uses these rows: the Forge Weapons kind for a step the
create file prices, and the Upgrade Equipment kind for a process step, always with that step's own
`level - 1`. The panel shows the same kind, and the level for a weapon key.

Weapon and armor numbers are the game's own, as in `arc/facility/blacksmith.arc`
(`weaponProcessW*`, `armorCreateA*`) and the equipment box. The row's level for an
armor craft is not checked yet. A key that doesn't match still lists and counts toward
quests; it just won't leave the list by itself when crafted.

## Examples

The API kit, `wishfinder-api-rN.zip`, has two examples beside this file. Both use every call in the
table to do the same five things:

- keep two items of the mod's own on the player's WishFinder, tagged `[EXA]` (`sync`);
- add or remove the armor piece under the Smithy's cursor, with the Smithy's tones
  (`smithy_entry`, `search`, `protected_`, `add`, `remove`, `smithy_sound`);
- add every piece of an armor set that isn't listed yet (`armor_piece`);
- queue what the player still needs to finish the weapon under the cursor, including the weapons
  it's derived from, and make the last step a chain target (`smithy_node`, `weapon_owned`,
  `weapon_step`, `weapon_parent`, `target`). Pressed again, it takes the line off;
- add one weapon level the way the player picked it on the mod's own screen, forged or upgraded
  (`weapon_step`, `add`).

[`examples/cpp/example.cpp`](examples/cpp/example.cpp) is for C++, with the header
[`examples/cpp/wishfinder.h`](examples/cpp/wishfinder.h), which C can use too. It's written like the
workspace's C++ plugin template (`g++ -std=c++17`, no exceptions, no RTTI, no standard library).
WishFinder's `verify` compiles it for the Switch with the template's flags and checks that it
defines `wishfinder_on_register` and imports nothing.

For forge-rs, [`examples/rust/wishfinder.rs`](examples/rust/wishfinder.rs) is the Rust side of the
header: the records, the table, `wishfinder_on_register` and a safe function for every call. Copy it
into your plugin's `src/`. [`examples/rust/example.rs`](examples/rust/example.rs) does the five jobs
with it; the comment at its top shows a `forge_onUpdate` that uses it. Both build without `std`.
WishFinder's host tests hand them a table built the way WishFinder builds its own, over a small
fake WishFinder, and check each of the five jobs.

KatSmithy calls the API itself from its own tree.
