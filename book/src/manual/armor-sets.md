# Armor sets

Your mod can list any armor piece, or every piece of a set, with the materials the Smithy asks for.
WishFinder reads them from its own copy of the game's armor tables.

1. [One piece](#one-piece)
2. [A whole set](#a-whole-set)
3. [What the player sees](#what-the-player-sees)
4. [The piece under the Smithy's cursor](#the-piece-under-the-smithys-cursor)

## One piece

`armor_piece(type, set, &entry)` fills the entry for one piece. The armor types are:

| Type | Piece |
| --- | --- |
| 1 | head |
| 2 | chest |
| 3 | arms |
| 4 | waist |
| 5 | legs |

All pieces of a set share one number across the five types. Set 1 is the Leather set: type 1 is
Leather Headgear and type 2 is Leather Vest.

```cpp
bool add_leather_vest() {
    if (!g_api) return false;
    WishFinderEntry piece{};
    // Chest (type 2), set 1.
    if (!g_api->armor_piece(2, 1, &piece)) return false;
    return g_api->add(&piece);
}
```

```rust
fn add_leather_vest() -> bool {
    let Some(api) = api() else { return false };
    // Chest (type 2), set 1.
    let Some(piece) = armor_piece(api, 2, 1) else { return false };
    add(api, &piece)
}
```

`armor_piece` answers false when the set has no piece of that type.

## A whole set

To list a set, ask for each of the five types with the set's number. The example plugins do this in
`add_armor_set`, and skip pieces the player has listed already:

<!-- check: uses g_api PLAYER -->
```cpp
{{#include ../../../examples/cpp/example.cpp:armor_set}}
```

```rust
{{#include ../../../examples/rust/example.rs:armor_set}}
```

The Leather set has all five pieces, so `add_armor_set(1)` queues five items on an empty list.

> [!NOTE]
> A blademaster set and its gunner twin can share one recipe, as Bnahabra X does (sets 798 and 799).
> `armor_piece` gives the same materials for both numbers.

## What the player sees

The panel shows each piece as `Craft:` and its name, such as `Craft: Leather Headgear`. Armor is
made on the Forge Armor screen, so its key is kind 0. The panel shows no level for armor.

When the player makes the piece, it leaves the list. In play, the Smithy reported key `0x00010001`
when Leather Headgear was made, the same key `armor_piece(1, 1, ...)` gives.

## The piece under the Smithy's cursor

When the player is on an armor row in the Smithy's list, `smithy_entry` fills the entry for that
row's piece. [A list button](list-button.md) uses it to add or remove the piece under the cursor.
[Following the Smithy cursor](smithy-cursor.md) explains when it answers.

Reference: [`armor_piece`](../functions/armor-piece.md), [`smithy_entry`](../functions/smithy-entry.md),
[Equipment types](../reference/equipment-types.md)
