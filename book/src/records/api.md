# WishFinderApi

```cpp
typedef struct {
    uint32_t version;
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
    uintptr_t reserved;
    bool (*weapon_parent_full)(uint32_t category, uint16_t number, uint8_t level, WishFinderWeapon *out);
} WishFinderApi;
```

<!-- check: copy -->
```rust
#[repr(C)]
pub struct Api {
    pub version: u32,
    pub add: unsafe extern "C" fn(*const Entry) -> bool,
    pub remove: unsafe extern "C" fn(u32) -> bool,
    pub sync: unsafe extern "C" fn(u32, *const Entry, u32) -> bool,
    pub search: unsafe extern "C" fn(u32, u32) -> bool,
    pub smithy_node: unsafe extern "C" fn(*mut SmithyNode) -> bool,
    pub weapon_owned: unsafe extern "C" fn(u32, u16) -> u8,
    pub weapon_step: unsafe extern "C" fn(u32, u16, u8, *mut Entry) -> bool,
    pub weapon_parent: unsafe extern "C" fn(u32, u16, u8, *mut u32) -> bool,
    pub smithy_sound: unsafe extern "C" fn(u8) -> bool,
    pub target: unsafe extern "C" fn(*const Entry) -> bool,
    pub protected: unsafe extern "C" fn(u32) -> bool,
    pub smithy_entry: unsafe extern "C" fn(*mut Entry) -> bool,
    pub armor_piece: unsafe extern "C" fn(u32, u16, *mut Entry) -> bool,
    pub reserved: usize,
    pub weapon_parent_full: unsafe extern "C" fn(u32, u16, u8, *mut Weapon) -> bool,
}
```

The table of functions WishFinder hands your plugin through
[`wishfinder_on_register`](../functions/on-register.md). It stays valid for as long as the game
runs, so keep the pointer. It is 64 bytes on the Switch.

In Rust, call the safe functions in `wishfinder.rs` instead of the fields: `add(api, &entry)` calls
`api.add`. Functions that fill a record return it as an `Option` there.

## Functions

| Function | C++ returns | Rust returns | What it does |
| --- | --- | --- | --- |
| [`add`](../functions/add.md) | `bool` | `bool` | Queues an item for the player's list. |
| [`remove`](../functions/remove.md) | `bool` | `bool` | Queues an item's removal from the player's list. |
| [`target`](../functions/target.md) | `bool` | `bool` | Queues a weapon step as a chain target. |
| [`sync`](../functions/sync.md) | `bool` | `bool` | Queues your mod's whole list, replacing the last one. |
| [`search`](../functions/search.md) | `bool` | `bool` | Whether a key is listed. |
| [`protected_`](../functions/protected.md) | `bool` | `bool` | Whether a chain target keeps a key on the list. |
| [`smithy_node`](../functions/smithy-node.md) | `bool` | `Option<SmithyNode>` | The Smithy row the player is on. |
| [`smithy_entry`](../functions/smithy-entry.md) | `bool` | `Option<Entry>` | The armor piece on that row. |
| [`smithy_sound`](../functions/smithy-sound.md) | `bool` | `bool` | Plays the Smithy's accept, cancel or deny tone. |
| [`weapon_step`](../functions/weapon-step.md) | `bool` | `Option<Entry>` | One weapon level: its key, materials and name. |
| [`weapon_parent_full`](../functions/weapon-parent-full.md) | `bool` | `Option<Weapon>` | The weapon a level 1 is upgraded from. |
| [`weapon_parent`](../functions/weapon-parent.md) | `bool` | `Option<u32>` | The same, for weapon numbers up to 255. |
| [`weapon_owned`](../functions/weapon-owned.md) | `uint8_t` | `u8` | The highest level of a weapon the player owns. |
| [`armor_piece`](../functions/armor-piece.md) | `bool` | `Option<Entry>` | Any armor piece: its key, materials and name. |

`version` is the installed WishFinder's API version: 8 from r72 on, 9 from r187 on. `reserved` is always 0.

## Names

Each entry is also a function WishFinder exports, named `wishfinder_` and the entry's name:
`api->add` is `wishfinder_add`. `protected_` is `wishfinder_protected`, because `protected` is a C++
keyword. `version` is what `wishfinder_api_version` returns. Call them through the table, which
works without linking against WishFinder.

A later API version only adds entries at the end of the table, so these keep their places.
