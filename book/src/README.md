# Introduction

WishFinder is a Forge plugin for Monster Hunter Generations Ultimate (Switch, game version 1.4.0).
The player marks equipment in the Smithy. WishFinder keeps a list of what it costs, marks the quests
that reward those materials and shows the list in Hunter's Notes.

This book is for authors of other Forge plugins. Your plugin can:

- put items on the player's list, or take them off, as the right stick does in the Smithy;
- keep a list of your mod's own beside the player's, shown with your mod's tag;
- ask whether something is listed;
- read the Smithy row the player is on, even when another mod draws that screen;
- look up what a weapon level or armor piece costs, which weapon a weapon comes from, and how far
  the player has upgraded it.

Quest icons and material totals then count your items like any other.

## How this book works

- The Manual teaches one task per chapter. Start with [Getting started](manual/getting-started.md),
  then read the chapter for what you are building. The [FAQ](manual/faq.md) answers the common
  questions.
- The API Reference has a page for every function and record: its parameters, its results and when
  it fails.
- Complete examples has the example plugins in full. The manual's longer code comes from them.

Every example comes in C++ and in Rust, with the same function names in both. The tabs above each
one switch languages, and the book remembers your choice.

This book describes API version 9, which WishFinder r190 and later provide. [Versions](reference/versions.md)
lists what older ones have.
