# C++ plugin

A plugin that uses every function in the table. It keeps two items of its own on the list with
`sync`, adds or removes the armor piece under the Smithy's cursor, adds a whole armor set, and
queues what the player still needs for the weapon under the cursor, including the weapons it is
derived from, with the last step as a chain target. Pressed again, it takes the line off. Last, it adds one
weapon level forged or upgraded, as the player picked it on the mod's own screen.

It builds like the C++ plugin template (`g++ -std=c++17`, no exceptions, no RTTI, no standard
library). WishFinder's `verify` compiles it for the Switch with the template's flags and checks that
it defines `wishfinder_on_register` and imports nothing.

```cpp
{{#include ../../../examples/cpp/example.cpp}}
```
