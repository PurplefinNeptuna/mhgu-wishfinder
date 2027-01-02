# weapon_parent_full

<!-- check: copy -->
```cpp
bool (*weapon_parent_full)(uint32_t category, uint16_t number, uint8_t level, WishFinderWeapon *out);   // api->weapon_parent_full
```

<!-- check: copy -->
```rust
pub fn weapon_parent_full(api: &Api, category: u32, number: u16, level: u8) -> Option<Weapon>   // wishfinder.rs
```

Names the weapon a level 1 is upgraded from, whatever its number. It needs API version 9.

Used in: [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint32_t` | `u32` | The weapon's equipment type, 7 to 21 but not 12, or 25 to 31 for a type another mod adds. |
| `number` | `uint16_t` | `u16` | The weapon number. Not 0. |
| `level` | `uint8_t` | `u8` | The level, counted from 1. Derives are at level 1. |
| `out` | `WishFinderWeapon *` | (returned) | The record to fill. See [WishFinderWeapon](../records/weapon.md). |

## Returns

`true` after filling `out`. In Rust, `Some(parent)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- `category`, `number` or `level` is out of range;
- the Forge list makes that level, even when it can also be derived, since forging needs no parent;
- the tables name no parent, or WishFinder's table isn't loaded yet.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

The parent's type, number and level go straight into [`weapon_step`](weapon-step.md). When the game
lists more than one derive for a weapon, WishFinder names the shortest.

WishFinder r181 and older don't have this function. If your plugin also accepts version 8, check
`version` before the call and use [`weapon_parent`](weapon-parent.md) there.

## Example

<!-- check: uses g_api -->
```cpp
// Follows derives back from level 1 of a weapon to the weapon its line starts with. Returns it
// packed as category << 16 | number.
uint32_t line_start(uint32_t category, uint16_t number) {
    WishFinderWeapon parent{};
    // 32 weapons at most, so rows that lead back to themselves can't hang the game.
    for (int depth = 0; depth < 32; ++depth) {
        if (!g_api || !g_api->weapon_parent_full(category, number, 1, &parent)) break;
        category = parent.category;
        number = parent.number;
    }
    return category << 16 | number;
}
```

```rust
// Follows derives back from level 1 of a weapon to the weapon its line starts with. Returns it
// packed as category << 16 | number.
fn line_start(mut category: u32, mut number: u16) -> u32 {
    // 32 weapons at most, so rows that lead back to themselves can't hang the game.
    for _ in 0..32 {
        let Some(parent) = api().and_then(|api| weapon_parent_full(api, category, number, 1)) else { break };
        (category, number) = (parent.category as u32, parent.number);
    }
    category << 16 | number as u32
}
```
