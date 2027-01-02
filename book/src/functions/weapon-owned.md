# weapon_owned

<!-- check: copy -->
```cpp
uint8_t (*weapon_owned)(uint32_t category, uint16_t number);   // api->weapon_owned
```

<!-- check: copy -->
```rust
pub fn weapon_owned(api: &Api, category: u32, number: u16) -> u8   // wishfinder.rs
```

Tells you how far the player has upgraded a weapon.

Used in: [Weapon lines](../manual/weapon-lines.md), [Following the Smithy cursor](../manual/smithy-cursor.md).

## Parameters

| Name | C++ | Rust | Description |
| --- | --- | --- | --- |
| `category` | `uint32_t` | `u32` | The weapon's equipment type, 7 to 21 but not 12, or 25 to 31 for a type another mod adds. |
| `number` | `uint16_t` | `u16` | The weapon number. |

## Returns

The highest level of that weapon the player owns, counted from 1 as the player sees it. 0 when they
own none. It is also 0 when `category` isn't a weapon type or the equipment box can't be read. So
treat 0 as "nothing owned".

## When to call

At any time, from any thread. It answers on the spot.

## Notes

It reads the equipment box and the weapon in hand. It never reads WishFinder's list.

The next level the player needs is `weapon_owned(...) + 1`, ready for
[`weapon_step`](weapon-step.md).

## Example

<!-- check: uses g_api -->
```cpp
// Whether the player already has a weapon at `level` or above.
bool has_level(uint32_t category, uint16_t number, uint8_t level) {
    return g_api && g_api->weapon_owned(category, number) >= level;
}
```

```rust
// Whether the player already has a weapon at `level` or above.
fn has_level(category: u32, number: u16, level: u8) -> bool {
    api().is_some_and(|api| weapon_owned(api, category, number) >= level)
}
```
