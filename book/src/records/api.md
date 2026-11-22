# WishFinderApi

```c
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
} WishFinderApi;
```

The table of WishFinder's functions that [`wishfinder_on_register`](../functions/on-register.md)
receives. It stays valid for as long as the game runs, so you can keep the pointer and call its
functions later. Its size is 56 bytes on the Switch.

| Field | Description |
| --- | --- |
| `version` | The installed WishFinder's API version: 8 from r70, 9 from r142. |
| `add` | [add](../functions/add.md): put an item on the player's list. |
| `remove` | [remove](../functions/remove.md): take an item off the player's list. |
| `sync` | [sync](../functions/sync.md): replace your mod's own entries. |
| `search` | [search](../functions/search.md): is a key listed? |
| `smithy_node` | [smithy_node](../functions/smithy-node.md): the Smithy row the player is on. |
| `weapon_owned` | [weapon_owned](../functions/weapon-owned.md): the highest level of a weapon the player owns. |
| `weapon_step` | [weapon_step](../functions/weapon-step.md): what one weapon level costs. |
| `weapon_parent` | [weapon_parent](../functions/weapon-parent.md): the weapon a step is derived from. |
| `smithy_sound` | [smithy_sound](../functions/smithy-sound.md): the Smithy's accept, cancel and deny tones. |
| `target` | [target](../functions/target.md): list a weapon step as a chain target. |
| `protected_` | [protected_](../functions/protected.md): does a chain target keep this key? |
| `smithy_entry` | [smithy_entry](../functions/smithy-entry.md): the armor piece on the Smithy row. |
| `armor_piece` | [armor_piece](../functions/armor-piece.md): what any armor piece costs. |

Each entry is also a function exported by WishFinder, named `wishfinder_` followed by the entry's
name: `api->add` is `wishfinder_add`. `protected_` is `wishfinder_protected`, and `version` is what
`wishfinder_api_version` returns. Call them through the table, which works without linking against
WishFinder.

A later API version only adds entries at the end of the table, so the entries above keep their
places.
