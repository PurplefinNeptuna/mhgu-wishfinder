# WishFinder

WishFinder is a Forge plugin for Monster Hunter Generations Ultimate (Switch, game version 1.4.0). The
player marks equipment in the Smithy, and WishFinder keeps a list of what it costs, marks the quests
that reward those materials and shows the list in Hunter's Notes.

This book is for authors of other Forge plugins. WishFinder hands your plugin a table of functions
that can:

- put items on the player's list, or take them off, as if the player had pressed the button in the
  Smithy;
- keep a list of your mod's own beside the player's, shown with your mod's tag;
- ask whether something is listed;
- read the Smithy row the player is on, even when another mod draws that screen;
- look up what a weapon level or an armor piece costs, which weapon a weapon is derived from, and
  how far the player has upgraded a weapon.

Quest icons and material totals then count your items like any other.

Start with [Getting started](guide/getting-started.md). The functions have a page each, and the
[C++ plugin](examples-code/cpp.md) and [Rust plugin](examples-code/rust.md) examples use every one
of them.

This book describes API version 9, which WishFinder r142 and later provide. Version 8 (r70) has the same table.
