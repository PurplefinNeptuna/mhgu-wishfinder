# Getting started

Signatures and examples here are in C. They also compile as C++. The
[Rust plugin](../examples-code/rust.md) has the same records for forge-rs.

## How your plugin talks to WishFinder

Your plugin does not link against WishFinder. Instead:

1. Your plugin defines and exports one function, [`wishfinder_on_register`](../functions/on-register.md).
2. On its first `forge_onUpdate`, WishFinder finds that function by name and calls it once, passing
   a table of its own functions ([`WishFinderApi`](../records/api.md)).
3. You keep the table and call its functions whenever you need them, from then on.

If WishFinder is not installed, nothing calls `wishfinder_on_register`, and your plugin loads and
runs as usual. So check for the table before each use, and let your mod do its own job without it.

## Setup

1. Copy [`wishfinder.h`](../examples-code/header.md) into your plugin. It works from C and C++.
2. Add `wishfinder_on_register` to the symbols your linker script exports, the list that already
   holds `forge_onInit`. WishFinder reads the name from your plugin's symbol table, so a function
   that is not exported is never called. In Rust, `#[unsafe(no_mangle)] pub extern "C"` exports it.
3. Write the function and keep the table it receives.

## The smallest client

This plugin puts level 1 of one long sword on the player's list, the first time it can. WishFinder
fills the entry from its own tables, so the key is the one the Smithy reports and the item leaves
the list when the player makes it:

```c
#include <stddef.h>
#include "wishfinder.h"

static const WishFinderApi *g_api = NULL;
static bool g_done = false;

void wishfinder_on_register(const WishFinderApi *api) {
    if (api != NULL && api->version >= WISHFINDER_API_VERSION) g_api = api;
}

void forge_onUpdate(float delta) {
    if (g_api == NULL || g_done) return;
    WishFinderEntry entry;
    /* Equipment type 14 is the long sword table; weapon number 1, level 1. */
    if (!g_api->weapon_step(14, 1, 1, &entry)) {
        g_done = true;   /* the tables have no such step */
        return;
    }
    /* false means the request queue is full this frame; the next frame tries again. */
    g_done = g_api->add(&entry);
}
```

## Names in this book

Each table entry is also a function WishFinder exports, named `wishfinder_` followed by the entry's
name: `api->add` is `wishfinder_add`. The one exception is `protected_`, exported as
`wishfinder_protected`, because `protected` is a C++ keyword. Call them through the table, which
works without linking against WishFinder. This book uses the entry names.

## Versions

| WishFinder | API version | What it has |
| --- | --- | --- |
| r142 and later | 8 | `weapon_step` answers the forge at every level the Forge list makes |
| r70 to r141 | 8 | Everything in this book, handed over as a table; `weapon_step` answers the forge only at level 1 |
| r18 to r69 | 7 | The same functions, exported by name only; nothing calls `wishfinder_on_register` |
| r7 to r17 | 1 to 6 | Fewer functions, exported by name only |

A later version only adds entries at the end of the table, so a plugin built for version 8 keeps
working with later WishFinder releases. The layout of [`WishFinderEntry`](../records/entry.md) has
not changed since version 1.

If your second `forge_onUpdate` arrives and `wishfinder_on_register` has not been called,
WishFinder is not installed, is switched off or is older than r70.
