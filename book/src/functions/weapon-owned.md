# weapon_owned

```c
uint8_t (*weapon_owned)(uint32_t category, uint16_t number);   /* api->weapon_owned, wishfinder_weapon_owned */
```

Tells you how far the player has upgraded a weapon.

## Parameters

| Name | Type | Description |
| --- | --- | --- |
| `category` | `uint32_t` | The weapon's equipment type, 7 to 21 but not 12. |
| `number` | `uint16_t` | The weapon number. |

## Returns

The highest level of that weapon the player owns, as the player sees it (1 for a new weapon), or 0
when they own none. It is also 0 when `category` is not a weapon type or the equipment box cannot
be read, so treat 0 as "nothing owned".

## When to call

At any time, from any thread. It answers on the spot.

## Notes

It reads the equipment box and the weapon in hand. It never reads WishFinder's list.

The next step the player needs is `weapon_owned(...) + 1`, which you can pass to
[`weapon_step`](weapon-step.md).

## Example

<!-- check: uses g_api -->
```c
/* Whether the player already has a weapon at `level` or above. */
bool has_level(uint32_t category, uint16_t number, uint8_t level) {
    return g_api->weapon_owned(category, number) >= level;
}
```
