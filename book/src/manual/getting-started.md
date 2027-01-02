# Getting started

Your plugin talks to WishFinder through a table of functions that WishFinder hands it once. This
chapter sets that up and puts a first item on the player's list.

1. [How your plugin gets the table](#how-your-plugin-gets-the-table)
2. [Setup](#setup)
3. [The smallest plugin](#the-smallest-plugin)
4. [When WishFinder isn't there](#when-wishfinder-isnt-there)

## How your plugin gets the table

Your plugin doesn't link against WishFinder. Instead:

1. Your plugin defines and exports one function, `wishfinder_on_register`.
2. On its first `forge_onUpdate`, WishFinder finds that function by name and calls it once. It
   passes a table of its own functions, `WishFinderApi`.
3. You keep the table and call its functions from then on.

Forge runs every plugin's `forge_onInit` before any `forge_onUpdate`. So whatever your
`forge_onInit` set up is ready when WishFinder calls you, and load order doesn't matter.

## Setup

For C++:

1. Copy [`wishfinder.h`](../examples-code/header.md) into your plugin.
2. Add `wishfinder_on_register` to the symbols your plugin exports, next to `forge_onInit`.
   WishFinder finds the function by name, so it never calls one that isn't exported.
3. Write the function and keep the table it receives.

For Rust:

1. Copy [`wishfinder.rs`](../examples-code/rust-bindings.md) into your plugin's `src/`.
2. Declare it in `lib.rs` with `mod wishfinder;`.

`wishfinder.rs` already exports `wishfinder_on_register` and keeps the table. Its `api()` returns
the table once WishFinder has handed it over. It has a safe function for every call in the table.

## The smallest plugin

This plugin puts level 1 of one long sword on the player's list, the first time it can.
`weapon_step` fills the entry from WishFinder's own tables. The key is then the one the Smithy
reports, so the item leaves the list when the player makes it.

```cpp
#include "wishfinder.h"

const WishFinderApi *g_api = nullptr;
bool g_done = false;

extern "C" void wishfinder_on_register(const WishFinderApi *api) {
    if (api && api->version >= WISHFINDER_API_VERSION) g_api = api;
}

extern "C" void forge_onUpdate(float) {
    if (!g_api || g_done) return;
    WishFinderEntry entry{};
    // Equipment type 14 is the long sword; weapon number 1, level 1.
    if (!g_api->weapon_step(14, 1, 1, &entry)) {
        // The tables have no such step.
        g_done = true;
        return;
    }
    // false means the request queue is full this update. The next update tries again.
    g_done = g_api->add(&entry);
}
```

```rust
// wishfinder.rs goes in your src/, declared in lib.rs with `mod wishfinder;`. It exports
// wishfinder_on_register and keeps the table.
use crate::wishfinder::*;
use core::sync::atomic::{AtomicBool, Ordering};

static DONE: AtomicBool = AtomicBool::new(false);

#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "C" fn forge_onUpdate(_delta: f32) {
    let Some(api) = api() else { return };
    if DONE.load(Ordering::Relaxed) {
        return;
    }
    // Equipment type 14 is the long sword; weapon number 1, level 1.
    let done = match weapon_step(api, 14, 1, 1) {
        // false means the request queue is full this update. The next update tries again.
        Some(entry) => add(api, &entry),
        // The tables have no such step.
        None => true,
    };
    DONE.store(done, Ordering::Relaxed);
}
```

[Adding what the player picked](adding.md) explains each number and what the player sees.

## When WishFinder isn't there

If WishFinder isn't installed, nothing calls `wishfinder_on_register`. Your plugin loads and runs as
usual. So check for the table before each use, and let your mod do its own job without it.

> [!TIP]
> If your second `forge_onUpdate` comes and you still have no table, WishFinder is missing,
> switched off or older than r72.

Check `version` too. Version 8 is the first that hands the table over, and version 9 has every
function in this book. A later version only adds functions at the end of the table. Call only the ones this
book names: a higher version promises nothing about a slot you can't name.

Reference: [`wishfinder_on_register`](../functions/on-register.md), [`WishFinderApi`](../records/api.md),
[Versions](../reference/versions.md)
