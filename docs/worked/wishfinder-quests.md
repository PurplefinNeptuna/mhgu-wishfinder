# WishFinder: quest rows and pages

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Quest row

Same builder and tree as [Key Quest Markers](../../../key-quest-markers/docs/worked/quest-badges.md).
The ordinary counter uses vtable 0x177e2d4, update +0x24 at 0x781e34 and list draw 0x782af8.
The call at 0x782bb0 reaches 0x54d030 for quest rows.
0x177d808 is the arena counter's slot address, 0x177d7e4 + 0x24. Its update is 0x6e243c.
The arena path calls the same list function at 0x6e3f64.
A row needing no pin hides its existing pair or stays unmodified.
A row that needs one gets a shadow (ID `0x574c5331`, black, offset 2) and pin (ID `0x574c5032`), 24x24, created together or not at all, both on one rect.

- **Art.** Atlas ID 21 in `counter.gui`, `HD_cmn_icon_GSM_NOMIP`, 512x1024 in the base game (a replaced copy can be 1024x2048), which the row already loads; HD Project does not replace it.
  It holds the item icons as gray art the game tints by item color: an item's `mIconType` (itemData record +16, record 44 bytes after an 8-byte header) is its 32-texel cell, ten per row.
  Ticket 36, head 13, pickaxe 21 and fish 2 match in every language's atlas.
  The swizzled texture is RGBA8 (4 bytes per texel, block height 16); Revil's converter reads it as 8-bit and shows noise.
- **Shape.** `quests::best_by_shape` gives each shape its first enabled source; `cycle` picks the shape for the second `forge_onUpdate` has counted from `nnosGetSystemTick`. The rect setter `0xa4fb58` stores and marks dirty only on a change, so unchanged rectangles avoid another dirty write.
- **Smithy rows** take the paw shield (425,272)-(445,298) on `HD_lobby00`, atlas ID 9 there, through `gui::SMITHY_ROW`, at 16x21 with a shadow offset of 1.5, colored by the guaranteed source.

- **Sizes.** Map: live tree count `0xa38ffc`, plus two. Cache: the resource's drawables, plus nodes beyond its own, plus two, times sixteen, plus eight. Added nodes count as drawable, so a foreign non-drawable node only over-allocates.
- **Draw order.** Walker `0xa494a0` paints in link order: shadow is linked before pin. Priority 3 and 4 keep that through a `0xa4915c` re-sort, and the row's own objects use 0..2.
- **Color.** The game multiplies vertex color (`0xa4e0b8`, `0xAABBGGRR`) with the texture, so the art must be white or gray.
- **Position.** (4, 0) on quest rows and (-8, -4) on smithy rows, local to the row's parent node, accepted by the user on Eden.

## Rank, star and Deviant rows

The counter's page byte `counter+0x3c` is 1 on the rank page, 2..4 on the star page and 10 on the Deviant page; `info` is `counter+0x3c`.
The rank and star pages switch the quest list (`0x65cb3c(counter, 2)`, holder `+0x24`) to GUI identity 4, whose rows are `counter.gui` animation 1 (`Anm_list_v00..07`, instances 8..14 and 24; 18 objects, 9 sequences, 14 drawables), with the quest row's Null ID 14 at the same place and texture ID 7 (index 5) under it: `gui::LIST_ROW` keeps the quest pin's size, place and shadow.
Research and addresses: `work/wishfinder/COUNTER_PAGES.md`.

- **Rows, codes and lists.** See `mhgu-understanding/references/counter-pages.md` for ranks, stars, urgent quests and permits.
  For downloaded events see `mhgu-understanding/references/quest-progression.md`.
  Ignore locked and Training rows. Check ordinary availability, exclude cleared urgent quests and use the event listing rule for downloads.
- **Rank rows on screen.** `gui::list_labels` reads the label each row shows, after the page's draw. `counter_rows::rank_rows` compares it with the game's own labels, so a moved or added row changes nothing for the others.
  Labels are read when the page opens or its slots change, and every eighth update while one can't be read.
  With the row count equal to the filled slots, an unknown label keeps its slot's kind: a mod only renamed that row.
- **A mod's row.** An unknown label is a mod's row. While the player is inside it, `Page::remember` keeps every quest its pages list, until the game closes. Opening it again replaces them.
  The row has no mark before that. The row is the one under the category cursor (`counter+0x1359`) when the rank page last drew.
- **Apex Deviants.** With one unknown row, never opened, or a row that listed only Apex quests, `Page::apex` marks it from the Special Permit groups: 2,000,000 plus each quest's ID, up to the first locked one.
  The groups are the game's then, because the mod points `+0x1b4` back at them at the category menu's draw `0x616164`, inside the counter draw.
- **Deviants.** `Page::deviant` stops at a Deviant's first locked quest, as the game's list does. The Deviant page marks each name from the live groups, so it also serves the page inside the Apex row.
- **A Deviant's quests.** The game draws them with `0x618324`, not the hooked row builder, so `Page::quest_rows` marks them after the list draw. Pages 8 and 9 use the same row elements and only drop the pins.
- **Event row (15).** The game lists event quests only while the row is open, so `config::read_event_quests` reads the slot headers of the save file `system` (`mhgu-loader` beside umhguex) read-only from `forge_onUpdate` when the gap between eligible draws exceeds two updates (`EVENT_WANTED`); `quests::event_slot` counts a slot only with the ARC magic and an event ID, and `quests::event_on` is `0x3bc234`'s listing rule.
  Definitive Edition 6.1.0-pre.4 adds 15 event quests of its own. They are not in the save: `de_events` reads their IDs from chunk `EVTQ` of `mhgu_de/events.bin`.
- **Marks.** Take the first matching enabled source per shape within each quest.
  OR those masks across quests, then cycle the resulting source bits. Two quests can contribute different colors for one shape.
  Recompute on changes to page, rows, enabled sources, short items, counter or event generation, or a draw gap over two updates.

## Quest pages

The detail panel (`cUIOQuestCounterDetail`, vtable `0x1774a24`) keeps its page as the row of a 36-byte cursor (`0x54edec(cursor, rows, row mode, keep)`: `+0xd` row, `+0x14` rows, `+0x18` row mode): the counter's at quest list `+0x28` (row byte `+0x35`), the board's at `uUIQuestBoard +0x1370` (row `+0x137d`).
The game sizes both to 3 on events (`0x54b8d0`, `0x54d008`, `0x54d99c`; board `0x77f76c`) and its draws fill rows 0..2 only: the counter's `0x54d674` pages 1..3 with `0x613170`, `0x613954`, `0x613c48`; the board's `0x780bc4` row 0 the joined players' panel (`+0x13c4`) and rows 1, 2 the panel's pages 1, 2.
L and R move the cursor through `0x54ee98`, which reads the row count back through the cursor's own getter.

After each draw `native::quest_page` sizes the cursor to 3 plus the pages of `quest_pages` with the game's row mode and keep 1 ([page text](#page-text)).
On a zero-based row of 3 or higher it runs the page 2 fill `0x613954(detail, 1, cQuestData, bool)`, hides page 2's other rows (0x17, 0x39, 0x3c, 0x1b, 0x1e, 0x1f, 0x3a, 0x22, 0x23, each set again by the fill) and the rule lines under Main Monsters, Requirements and Failure 0x1a, 0x1d and 0x21 (`Anm_line_l01`..`l03`: their own instances over the plain `Anm_bg`, which no game page sets, so a game page of the same panel shows them again), and writes through `0x56fc28` (a static buffer) the title into the quest level label 0x16, above the level row's rule line `Anm_line_l00` (instance 6), and all lines of the page, eleven at most, joined by `\r\n` as quest GMD text is, into the Main Monsters label 0x19, which does not clip, wrapped in `<COL 4E320BFF>`…`</COL>` (the value text's brown; the label's own color is 27, 42, 52); the value 0x1b is hidden with the other rows.
The counter then runs the dispatcher's closing `0x613d8c(detail, mode == 1 && info+1 == 1)` again, because the fill's `0x612fe8` sets instances 2, 0x40 and 0x3e by detail `+0x58` alone.
The board's quest is the board draw's: selector `*0x188ae38`, slot `+0x1359`, `0x3bf718` then `0x3b9fd4`, drawn only when `0x3be79c` holds the slot and bit `s8 +0x13cc` of selector `+0x1e6` is clear; on its own row the page shows the panel (vtable `+0x20`) and hides the players' panel (`+0x24`).
Research and decompiles: `work/wishfinder/QUEST_PAGE_PLAN.md`.

**Quest Info.** The start menu's Quest Info page (`cUIOQuestInfo`, layout `menu_questconfirm`) is the owner of that window: its runner `0x6728a8` opens with `0x672930`, which sizes the page cursor at menu `+0x18c` (the window's child `+0x54`, `+0x7c`) with `0x54ee34(cursor, G, 3)`, G 3 in town (window `+0x4c` 1, quest `0x3bd96c(*0x188ae38)`) or 4 in a quest (`+0x4c` 0, the status page first; quest `sQuest` `mpQuestData` +0xa4, the `cQuestData` itself, as `sQuest::initQuest` `0x3abc44` reads its `mQuestTime`), and runs the draw `0x614b14` each frame, which draws only pages below G.
`native::quest_info` follows that draw: it sizes the cursor to G plus the pages of `quest_pages` (only when the count differs, since `0x54ee34` also sets the page to 0), reads the page through the cursor's virtual `+0x24` as the draw does, and on its own page shows the client and summary group 0xb and writes into its instance 10 (`Anm_page03`, parts are object indices): "Wishlist" into the Client label (part 3) and the lines into the client name (part 6), with the label bands (`TexSet_bg`, part 1, one object for both), the Summary label (4) and the summary (7) hidden.
The title's band is the monsters page's: its group 8 shown with instance 9 (`Anm_page02`) part 2 `TexSet_bg2` alone, one band from (0, 0) to (426, 34) where page 3's Client band is (the band boxes are in the layout's float section at header word 280), the other parts of instance 9 hidden.
A game page of the same window gets every hidden part back.
Twelve lines a page (`quest_page::INFO`).

### Page text

`native::quest_pages(quest, screen)` serves both. It builds a quest's pages once and keeps them until the quest, the screen, the table, the language or a short need changes.

1. The needs are every short row of `NEEDS`, items and material types.
2. `Table::ways` (`core/src/ways.rs`) gives every way the quest gives one: source, how, percent, monster and areas.
   - A type takes any material in `Types::fitting`, and their percents add up within one list.
   - Gathering and fishing give one way per percent, each with its areas. Several lists in one area count as the best one.
   - Fishing is without bait. A fish no spot gives that way gets a way per bait that catches it, the bait in `Way::how`.
   - The secret area counts only in a quest with a random start.
3. `quest_page::pages` writes a material's line, then one line per way. Equal lines show once, so both sides of a part are one.
4. A material stays on one page when it fits on one. A longer one starts each of its pages with its name.
5. `pack::order` puts the materials in the order that takes the fewest pages, then leaves the last page shortest, then keeps the surest source first. Materials whose first monster is the same stay next to each other. It is exact until a step has over 256 orders to keep; past that only the ones with the fewest blank lines go on.

Neither text wraps or clips, so `push_lines` wraps by itself. It measures with the game font's own advances (`core/src/letters.rs`, at 22 of the font's 24 pixels), which come out 3% wider than the lines seen in play. Under the Korean patch, whose font has wider digits, a digit counts 14 instead of 12.
A line holds 510 pixels on the detail panel and 410 in Quest Info.

- **Monster names.** `0x55bda4(texts, monster)` gives an index and `0x55bc4c(texts, 3, index)` the text, with `texts` in cell `0x1899220`. The file is resident, so both work in a quest. Definitive Edition hooks the first for its own monsters.
- **Break names.** `quest_words::how` turns a monster and break number into a part. `part_names::parts` reads the installed expansion's own list, then the game's, because two mods can give one number to different monsters. The start stores which mod it found in `native::EXPANSION`. The game list's facts are in `mhgu-understanding`, [monster parts](../../../../.agents/skills/mhgu-understanding/references/monster-parts.md#part-names-and-breaks). An unknown part shows only "break".
- **Areas.** Bit 0 is the camp and bit n area n. Only small monsters, gathering and fishing have any. An item in a spot no area places has none.

With every item in the game needed and long names, no quest of 1.4.0 or Definitive Edition 6.1.0-pre.4 takes more than 65 pages (11302 and 11404).
