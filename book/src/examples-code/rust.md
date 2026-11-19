# Rust plugin

The same four jobs for a forge-rs plugin. Copy the file into your plugin's `src/`; the comment at
its top shows a `forge_onUpdate` that uses it. It builds without `std`. WishFinder's host tests hand
it a table built the way WishFinder builds its own, over a small fake WishFinder, and check each of
the four jobs.

```rust
{{#include ../../../examples/rust/wishfinder_client.rs}}
```
