# Reading the Smithy

The Smithy's weapon and armor lists are often drawn by other mods (KatSmithy, for one), so the rows
on screen are not always the game's. WishFinder reads the game's own Smithy object instead, from
the same hook that takes the right stick, and answers through three functions:

- [`smithy_node`](../functions/smithy-node.md): which row the player is on, as an equipment type
  and number;
- [`smithy_entry`](../functions/smithy-entry.md): the armor piece on that row, ready for `add`;
- [`smithy_sound`](../functions/smithy-sound.md): the Smithy's own accept, cancel and deny tones,
  so your button sounds like the right stick.

## Waiting for the row to settle

A mod that redraws the list can change the row for a frame. Read `smithy_node` once per update and
act only when two reads in a row agree, `frame` included:

```c
static WishFinderSmithyNode g_last;
static bool g_settled;

/* All zero: what g_last holds when there is no answer. */
static WishFinderSmithyNode NONE;

void read_node(const WishFinderApi *api) {
    WishFinderSmithyNode now;
    bool ok = api->smithy_node(&now);
    g_settled = ok && now.state == g_last.state && now.category == g_last.category
        && now.number == g_last.number && now.frame == g_last.frame;
    g_last = ok ? now : NONE;
}
```

## No level on the weapon list

The game carries no selected level on the Smithy's weapon list. It holds the equipment type and the
weapon number, and the rows are display slots another mod can rewrite, so their level byte may
belong to a row built for something else. That is why `smithy_node` has no level. Take levels from
the tables with [`weapon_step`](../functions/weapon-step.md), or ask the player.
