# weapon_step

```c
bool (*weapon_step)(uint32_t category, uint16_t number, uint8_t level, WishFinderEntry *out);
/* api->weapon_step, wishfinder_weapon_step */
```

Fills `out` with the shortest way the Smithy makes one level of one weapon: the step's key, its
materials and the weapon's name at that level. Pass the result to [`add`](add.md) or
[`target`](target.md).

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `category` | `uint32_t` | The weapon's equipment type, 7 to 21 but not 12. See [Equipment types](../reference/equipment-types.md). |
| `number` | `uint16_t` | The weapon number, as the game's tables and equipment box have it. Not 0. |
| `level` | `uint8_t` | The level to reach, counted from 1 as the tables and the player count. Not 0. |
| `out` | `WishFinderEntry *` | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. `false`, with `out` untouched, when:

- `out` is not aligned to 4 bytes or cannot be written;
- `category`, `number` or `level` is out of range;
- the game's tables have no row for that level, or WishFinder's table is not loaded yet.

A level with no row is a refusal, never a free step. Walking up from level 1 until the answer is
`false` gives a weapon's top level.

## When to call

At any time, from any thread. It answers on the spot from WishFinder's copy of the game's tables.

## The key

The key holds the step's own kind and the game's row level, which is `level - 1`:

- kind 0 when the weapon's create table prices that level. The Forge Weapons screen makes it
  directly, and its finish reports exactly that key.
- kind 1 otherwise, for a process step: the upgrade from the level below, or the derive from
  another weapon. The Upgrade Equipment screen makes it and reports kind 1 with the same row level.

Some levels can be made both ways, and for those `weapon_step` answers the forge (kind 0). That
covers level 1 of 253 weapons that can also be derived, such as Bone Bludgeon 1 (forged, or
upgraded from Bone Hammer 2), and 127 levels above 1, such as Super Nova 5 (forged from scratch, or
upgraded from Great Nova 4). Before r142 the forge came back only at level 1. No call returns
the upgrade's materials for such a level. To list the upgrade, fill the entry yourself with key
kind 1 and the materials from your own tables. [Kind 0 or kind 1](../reference/keys.md#kind-0-or-kind-1)
has the Bone Bludgeon 1 entry written out both ways.

An upgrade also clears the kind 0 twin at the same level, so a list saved by an older WishFinder,
which keyed every step kind 0, still empties. A forge clears only its own kind 0 key: forging a level
listed as an upgrade leaves the upgrade on the list. [Keys](../reference/keys.md) has the bit layout.

## The materials

The four slots hold exactly what the game's tables list for that step, sorted by item ID: the create
row for a kind 0 step, the process row for a kind 1 step. Unused slots
are zero and counts never go above 255. A step the game charges nothing for comes back with four
empty slots.

The game's rows also have three piece slots, which WishFinder leaves out on purpose: they hold Ore
Scrap (2158), Bone Scrap (2164) and Velociprey Scrap+ (2187), which the Smithy screen does not list
either.

## Example

<!-- check: uses g_api -->
```c
/* The highest level the tables have for a weapon, 0 when they have none. */
uint8_t top_level(uint32_t category, uint16_t number) {
    WishFinderEntry step;
    uint8_t level = 0;
    while (level < 15 && g_api->weapon_step(category, number, level + 1, &step)) ++level;
    return level;
}
```
