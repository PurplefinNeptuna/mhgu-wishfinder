# Rust plugin

The same five jobs as the C++ plugin, for forge-rs. It uses [`wishfinder.rs`](rust-bindings.md),
so put both files in your plugin's `src/`. The comment at its top shows a `forge_onUpdate` that
uses it. It builds without `std`.

WishFinder's host tests hand it a table built the way WishFinder builds its own, over a small fake
WishFinder. They check each of the five jobs.

```rust
{{#include ../../../examples/rust/example.rs}}
```
