# weapon_step

<!-- check: copy -->
```cpp
bool (*weapon_step)(uint32_t category, uint16_t number, uint8_t level, WishFinderEntry *out);   // api->weapon_step
```

<!-- check: copy -->
```rust
pub fn weapon_step(api: &Api, category: u32, number: u16, level: u8) -> Option<Entry>   // wishfinder.rs
```

Fills `out` with the shortest way the Smithy makes one level of one weapon. That is the step's key,
its materials and the weapon's name at that level.

Used in: [Adding what the player picked](../manual/adding.md), [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint32_t` | `u32` | The weapon's equipment type, 7 to 21 but not 12, or 25 to 31 for a type another mod adds. See [Equipment types](../reference/equipment-types.md). |
| `number` | `uint16_t` | `u16` | The weapon number, as the game's tables and equipment box have it. Not 0. |
| `level` | `uint8_t` | `u8` | The level to reach, counted from 1. Not 0. |
| `out` | `WishFinderEntry *` | (returned) | The record to fill. See [WishFinderEntry](../records/entry.md). |

## Returns

`true` after filling `out`. In Rust, `Some(entry)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- `category`, `number` or `level` is out of range;
- the game's tables have no row for that level, or WishFinder's table isn't loaded yet.

A level with no row is a refusal, never a free step. Counting up from level 1 until the answer is
`false` gives a weapon's top level.

## When to call

At any time, from any thread. It answers on the spot from WishFinder's copy of the game's tables.

## The key

The key holds the step's kind and its level counted from 0, which is `level - 1`:

- Kind 0 when the Forge list makes that level. The Forge Weapons screen makes it, and reports that
  key when it does.
- Kind 1 otherwise: the upgrade from the level below, or the derive from another weapon. Upgrade
  Equipment makes it, and reports kind 1 at the same level.

Some levels can be made both ways, and for those `weapon_step` gives the forge. In the 1.4.0 tables,
that is level 1 of 253 weapons that can also be derived, such as Bone Bludgeon 1. It is also 127
levels above 1, such as Super Nova 5, which Great Nova 4 upgrades into. WishFinder
r135 and older give the forge only at level 1.

No function gives the upgrade's materials for such a level. [Forge or
upgrade](../manual/adding.md#forge-or-upgrade) shows how to list the upgrade, and
[Keys](../reference/keys.md) what each finish clears.

## The materials

The four slots hold what the game's tables list for that step, sorted by item ID. A kind 0 step
gives the forge's materials, a kind 1 step the upgrade's. Unused slots are 0, and counts never go
above 255. A step the game charges nothing for comes back with four empty slots.

The game's rows also have three piece slots, which WishFinder leaves out. They hold Ore Scrap
(2158), Bone Scrap (2164) and Velociprey Scrap+ (2187), which the Smithy screen doesn't list either.

## Example

<!-- check: uses g_api -->
```cpp
// The highest level the tables have for a weapon, 0 when they have none.
uint8_t top_level(uint32_t category, uint16_t number) {
    if (!g_api) return 0;
    WishFinderEntry step{};
    uint8_t level = 0;
    while (level < 32 && g_api->weapon_step(category, number, level + 1, &step)) ++level;
    return level;
}
```

```rust
// The highest level the tables have for a weapon, 0 when they have none.
fn top_level(category: u32, number: u16) -> u8 {
    let Some(api) = api() else { return 0 };
    (1..=32).take_while(|&level| weapon_step(api, category, number, level).is_some()).count() as u8
}
```
