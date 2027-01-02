# weapon_parent

<!-- check: copy -->
```cpp
bool (*weapon_parent)(uint32_t category, uint16_t number, uint8_t level, uint32_t *out);   // api->weapon_parent
```

<!-- check: copy -->
```rust
pub fn weapon_parent(api: &Api, category: u32, number: u16, level: u8) -> Option<u32>   // wishfinder.rs
```

Names the weapon a level 1 is upgraded from. A level 1 the Forge list doesn't make is a derive: the
player makes it from another weapon at some level.

Used in: [Weapon lines](../manual/weapon-lines.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint32_t` | `u32` | The weapon's equipment type, 7 to 21 but not 12, or 25 to 31 for a type another mod adds. |
| `number` | `uint16_t` | `u16` | The weapon number. Not 0. |
| `level` | `uint8_t` | `u8` | The level, counted from 1. Derives are at level 1. |
| `out` | `uint32_t *` | (returned) | Receives the parent as `category << 16 \| number << 8 \| level`. |

## Returns

`true` after writing `out`. In Rust, `Some(parent)`. `false` (`None`), with `out` untouched, when:

- `out` is not aligned to 4 bytes, or can't be written;
- `category`, `number` or `level` is out of range;
- the Forge list makes that level, even when it can also be derived, since forging needs no parent;
- the tables name no parent, or WishFinder's table isn't loaded yet;
- the parent's number is above 255, which doesn't fit in `out`.

## When to call

At any time, from any thread. It answers on the spot.

## Notes

Use [`weapon_parent_full`](weapon-parent-full.md) when WishFinder's version is 9 or more. It gives the
same answer for a weapon of any number.

The parent's three parts go straight back into [`weapon_step`](weapon-step.md) and
[`weapon_owned`](weapon-owned.md). Its level counts from 1, like theirs.

When the game lists more than one derive for a weapon, WishFinder names the shortest.

## Example

<!-- check: uses g_api -->
```cpp
// Follows derives back from level 1 of a weapon to the weapon its line starts with. Returns it
// packed as category << 16 | number.
uint32_t line_start(uint32_t category, uint16_t number) {
    uint32_t parent = 0;
    for (int depth = 0; depth < 6 && g_api && g_api->weapon_parent(category, number, 1, &parent); ++depth) {
        category = parent >> 16;
        number = (uint16_t)((parent >> 8) & 0xff);
    }
    return category << 16 | number;
}
```

```rust
// Follows derives back from level 1 of a weapon to the weapon its line starts with. Returns it
// packed as category << 16 | number.
fn line_start(mut category: u32, mut number: u16) -> u32 {
    for _ in 0..6 {
        let Some(parent) = api().and_then(|api| weapon_parent(api, category, number, 1)) else { break };
        (category, number) = (parent >> 16, ((parent >> 8) & 0xff) as u16);
    }
    category << 16 | number as u32
}
```
