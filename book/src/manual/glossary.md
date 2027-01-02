# Glossary

The words this book uses, in alphabetical order.

| Word | Meaning |
| --- | --- |
| armor set | The pieces that share one armor number across the five armor types. Set 1 is the Leather set. |
| armor type | 1 head, 2 chest, 3 arms, 4 waist, 5 legs. An equipment type. |
| chain | The steps on the way to a chain target, by the shortest route. |
| chain target | A weapon step listed with `target`. While it is listed, the player can't remove the steps of its chain, and removing it takes them along. |
| derive | A weapon level 1 made by upgrading another weapon, as Bone Bludgeon 1 can come from Bone Hammer 2. `weapon_parent` names that weapon. |
| entry | One item on the list: a key, up to four materials and a name. `WishFinderEntry` in C++, `Entry` in Rust. |
| equipment type | The game's number for a kind of equipment, as the equipment box stores it: 1 to 5 armor, 6 talismans and decorations, 7 to 21 weapons, 25 to 31 weapons other mods add. Also called the category. |
| forge | Making an item from materials alone, on the Forge Weapons or Forge Armor screen. Key kind 0. |
| frame | A counter in the Smithy node that goes up every time WishFinder fills it. |
| key | The number that names an item and the Smithy screen that makes it. It packs kind, level, equipment type and number. |
| kind | The top two bits of a key: 0 forge, 1 upgrade, 2 decoration, 3 kinsect level-up. |
| level | A weapon's level as the player sees it, counted from 1. |
| line | Every step between what the player owns and the weapon level they want. |
| owner tag | Four ASCII bytes naming a mod's synced entries, such as `EXA`. 0 is the player's own list. |
| player's list | The entries the player listed, or your mod listed for them with `add` or `target`. Saved, and each leaves the list when made. |
| queued call | `add`, `remove`, `target` or `sync`. It returns at once, and the list changes at WishFinder's next update. |
| row level | A level inside a key, counted from 0. Level 1 is row level 0. |
| settled row | A Smithy row that two reads of `smithy_node` in a row agree on. |
| Smithy node | What `smithy_node` reports: the Smithy window's state and the row the player is on. |
| step | One Smithy action that makes one weapon level: a forge or an upgrade. `weapon_step` fills one. |
| sync | Sending your mod's own list with `sync`. It replaces what you sent before. |
| table | `WishFinderApi`, the functions WishFinder hands your plugin through `wishfinder_on_register`. |
| upgrade | Making the next level of a weapon from the one before, or a new weapon from another, on Upgrade Equipment. Key kind 1. |
| weapon number | A weapon's number within its equipment type, as the game's Smithy tables and the equipment box have it. |
