# WishFinder: button guide, popups and jingle

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Button guide

The guide at the bottom right is UI object 5 of the manager in cell `0x1899458`, reached as every guide wrapper reaches it: `0x65cb3c(0x55d2b4(*cell, 0), 5)` (the wrappers load the cell through GOT word `0x1838bd8`).
A preset (`0x65e794(preset, flags)` -> `0x643814` -> `0x6439ec`, presets up to 217, current preset `+0x4c`, flags `+0x50`) fills ten per-button labels at `+0x248` (8 bytes each, -1 for the default text) and clears the four extra entries at `+0x228`: {s32 icon, char* label}, icon -1 for free.
`0x65e8cc(icon, label)` puts one in the first free extra (`0x644c34`, nothing when all four are taken or the pair is already there) and lays the guide out again (`0x6439ec(guide, +0x4c, +0x50, 1)`); the layout draws extra 0 lowest and each next one above it, then the per-button labels above those (inference from `0x643ce8`: extras go to positions 3 down, buttons 0..3 from `3 - extras`).
The icon is a message id in table 18, `buttonName` (`resident_<lang>.arc`), whose text is the glyph, joined to the label through CommonMsg 13: 4 `PAD_L`, 5 `PAD_R`, 14 `PAD_START`, 15 `PAD_SELECT` (the smithy's Help), 128 `PAD_ZL`, 129 `PAD_ZR`, 130 `ANALOG_LB`, 131 `ANALOG_RB`, 132 `ANALOG_RS`; WishFinder takes 131 for the right stick's click, or 130 for the left stick's while `native::LEFT_STICK` is set (`[Smithy] stick = left`; the 130 glyph is unverified in game).
The start menu's own R label (`0x678214`) picks 5 or 129 by `0x65f858`, the L/R swap byte `+0x446e`, and so does WishFinder.
No game call drops one extra (`0x6437d8` drops all four), so `native::guide_sync` frees a WishFinder entry by hand (icon -1, label 0) and lays the guide out again with its current preset; it touches only entries whose label is one of WishFinder's own strings (`wishfinder_label`), so the game's Help stays.
The smithy hook calls `smithy_guide` after the original each frame: the label shows on the list screens `r3_list` accepts, the same test R3 uses, so under KatSmithy only the upgrade and decoration lists.
The page shows the other list's button with `Words::guide`, short labels the guide's width fits.

Per-button labels cannot carry WishFinder's text.
The preset record (table `0x1639d5c`, 20 bytes per preset: ten u16) holds a `buttonName` label id in the low byte and the icon in the flags: `0x400` X (id 1), `0x800` Y (id 0), `0x1000` L or ZL, `0x2000` R or ZR (by byte `+0x446c`), `0x4000` id 7, `0x8000` START (14), `0x100` lets slots 0 and 1 show; the word at `+0x248 + 8 * slot` is the UI instance the label draws into, not text (`0x643ebc`).
The smithy's weapon forge preset 53 is {`0x11` Back, `0x51a` Toggle Display, `0x927` Skills, `0x815b` Resort}.
Slots are laid out 3, 2, 0, 1 from the bottom up, above the extras (`0x6442b0`), consistent with extras below the buttons. Verify actual order for each layout.

## Arrival popups

Arrival: the main hunter (`main_player`, as `sPlayer::getMainPlayer` finds it) is in the village or hub when its vtable slot 0x360, the add-item, is `0x28806c` (`uPlayerLobby`, vtable `0x1748534`); every `uPlayerQuestNN` has `0x3015e0` there (both checked by `verify.py`).
After 90 updates in a row there (`ARRIVAL_UPDATES`), and only when armed (`NOTICE_ARMED`: set at start-up and whenever the main hunter is a quest hunter, used up by the arrival), `notices_update` (from `forge_onUpdate`) builds one line for each own entry that `craftable` passes and that is not `Row::protected` (a step a chain target needs; the target itself counts), and hands each to the center popup, `cUIOInfoWindow` (UI object 1 of the manager in cell `0x1899458`), through the game's type-2 request `0x65ddc4(0, 99, text, 0)`.
DialogMsg 99 is `<COL FF0000FF>%s</COL>` in all seven languages, and `text` is formatted into it when the popup builds the line, so each line keeps its address (`NOTICE_TEXT`) and closes the color after the name: `Defender lv1</COL> is ready to craft.<COL FF0000FF>` (`notice_text`, wording in `Words::notice`, one wording for crafts and upgrades because an upgrade is named by the level it reaches, the name and level as `label` gives them without the tag).
A request the game refuses returns -1 and is tried again on the next update; lines not taken when the hunter leaves are dropped.
Lines share one popup only inside a group: `0x65dce4` begins one (`0x5b4ba0` sets byte `+0x6c` and empties the head window), each request then adds a line to that window and the seventh is refused (`0x5b4d40`: `count > 5` gives no window), and `0x65dd24` ends it (`0x5b4c44` moves the window to the shown list, nothing for an empty one).
The game's own list popup `0x3f0f24` does the same, a header and five lines.
Outside a group each request takes a window of its own, one popup per line.
WishFinder sends up to six lines (`POPUP_LINES`) per group, one group per update.
The popup runs only when `Settings::popup` is on (`native::POPUP`, default on).

In a quest (main hunter's add-item `0x3015e0`) the same lines come from pickups.
The pouch-add stub (`pickup_add`, before `0x19b7fc`) queues each add the list still needed (`quest_page::need`, which reads `NeedRow::owned`, refreshed once a second) to `PICKED` with the item's pouch-plus-box count before the add (`owned`, so an add the full pouch refuses changes nothing).
Each quest update `quest_notices` keeps each item's first count and gives a line to every own, not `Row::protected` entry that `craftable` passes and that fails `craftable_with` those counts, so an entry is announced once per pickup that completes it.
A chain's step can complete its target, and the target gets the line.
Lines follow any still queued and go out through the same group drain (`show_notices`); the first quest update after an arrival drops that arrival's leftovers.
Pickups outside a quest are discarded.

When `wishfinder.ini` cannot be saved, two lines say so (`popup.save_failed`, `queue_save_failure`), in a quest or in town, whatever `[Popup] notify` says.
The save is tried again each second. The lines come again only after a save worked and a later one failed.
PICKED and SWAPPED each hold eight pending records.
When full they silently drop a notice candidate or a swap log.
The tester reported the popup after a swap in EVIDENCE.json (runtime_r145).

## Rare pickup jingle

`src/native/pickup.rs`.
The hunter's get-item `0x2e04d4(player, item, amount, ...)` adds through player slot 0x364 (reaching the pouch add `0x19b7fc` from `0x19c320`), then ends with `b 0x4ef090(sound, n)`: n 2 (`item_gets`) for a plain pickup, 8 for a fish whose item data +0xd is above 3, 4 for Rustshard and Ancient Shard, 5 for a carried item (2105..2115), 1 when the add returns 3 or 5.
Gathering, mining, bugs and carving all reach it through the gather wrapper `0x2e07c4`, fishing directly.
The swap acts on 1 and 2 only.
The other jingles keep their sound (sounds reference, Jingles).
`0x4ef090` stores n at `sSoundControl` +0xd5.
The sound update's loader (`0x4e9370`, state at +0xd4) then loads `rt_jNN` (resource index 0x10414 + 532 + n, `0x1529a8`) into +0xd0, keeps n at +0xd6 and queues request kind 3, id 1 on bank +0xd0 inside the update, which the realtime slots show as `bank 0xd0` and `word 0x1` two updates after each of five adds from `main+0x19c324` in the saved r139 log.
The pouch-add stub stores the item when the list still needed it before the add (`quest_page::need`, owned below needed, amount above 0), else 0; the `0x4ef090` stub takes that note and, for n 2 or 1 with the setting on, writes 3 (`rt_j03` `item_gets02`) into the saved r1 before the original runs.
After an add, n 1 is result 3 (stack at its maximum) or 5; in a quest the pouch add `0x19c2a0` gives 5 for a full pouch with an item the hunter does not carry, after `0x670500(item, amount)`, the swap prompt (tester: "if my pouch is full, i got prompt to swap any item from inside pouch").
A listed result 3 needs a list asking for more than a stack holds, and takes the rare jingle too.
After the swap the material goes in through `0x19b7fc` again: the in-quest ready popup, which only that hook feeds, showed for it (tester, r145).
Each update clears a note no jingle followed.
`0x4ef090` is two instructions; Forge's eight bytes cover it whole and its moved `bx lr` returns as the original does (verify's prologue rule exempts BX/BLX on a non-PC register).
Heard on a gather (Yukumo Hardwood) and on a carve (r145); mining, bugs and fishing are static reading, not run.
