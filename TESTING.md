# Testing Wishlist r8

Run on Eden or Ryubing with `key-quest-markers` r20 and
`wishlist` r8 installed. Send the emulator's log afterwards
(`~/.local/share/eden/log/eden_log.txt` on Eden), and your own words on what you saw.
The KatSmithy steps run on MHGURecomp, the install that uses KatSmithy; its log is
`recomplog.txt` beside the executable.

## Steps

1. **Smithy, weapons.** Forge Weapons, highlight an item, click the right stick.
   Expect a confirm sound. Open **Plugin UI > Wishlist**: the entry reads
   `Craft: <name>`, its materials match the screen with the real owned count, and
   the item's icon gets a pin.
2. **Upgrade and decorations.** Upgrade Equipment, pick a piece, click the right
   stick on the Level Up row: the entry reads `Upgrade: <name>`. A decoration reads
   `Decoration: <name>`. Craft and upgrade of the same weapon are two entries.
3. **Remove.** Click the right stick on a listed row. Expect a cancel sound and the
   entry gone.
4. **Quest icons.** Put Firestone on the list, through any item that needs it, and
   own fewer than it needs. Open the counter that lists it. "Fight or Uragaan!" should take
   turns once a second between an orange ticket, a red head and a teal pickaxe.
   "You're under a Rath" should take turns between a purple head (an intruder) and a
   teal pickaxe. Each icon should stay for about a second, not flicker. Each has a
   black shadow and sits where the r4 pin did.
5. **Shape and colour.** Check that a fish icon shows on a fishing-only quest and a
   gold ticket on a quest that always rewards the item. Say whether the icons read
   well at their size, and whether one overlaps the row's own quest icon.
6. **Paging.** Scroll the counter. Icons follow their quests and never stick to a
   reused row. In the smithy, the paw-shield pin stays on its item as before.
7. **Sources.** Turn "Monster: large intruder" off, then Save & apply. The purple
   head goes from "You're under a Rath", leaving the pickaxe alone without switching.
8. **Owned counts.** Get enough of one material. Reopen the counter, and its icons
   should go.
9. **Finished items.** Craft a listed weapon, armor piece, decoration and upgrade.
   Each should leave the list by itself.
10. **Restart.** The list and settings should come back, with the new setting at its
    default if your `wishlist.ini` came from r4.
11. **Together.** A row with both a Key Quest Markers badge and an icon should show
    both, and leaving and reopening the counter should be stable.

## With the smithy's own mod

My Weapon Tree and KatSmithy conflict with each other, so test one at a time.

12. **My Weapon Tree, its screens.** Install My Weapon Tree 0.50 beside it. Its weapon tree and armor
    forge should work as without Wishlist, including steering the game's list. R3 there
    does only what My Weapon Tree does.
13. **My Weapon Tree, ours.** On Upgrade Equipment for an armor piece, and on Decorations, R3 still adds
    and removes, with a pin on the row.
14. **KatSmithy, its screens.** Install KatSmithy with KatLib, and Wishlist, and open the
    Smithy. KatSmithy's weapon tree, armor list, owned icons, preview zoom and weapon
    upgrade should work as without Wishlist, including steering the game's list. Its log
    should show `hook[0] smithy_win main+0x6f1ae8 guard OK (E92D41F0 E24DD018)` and then
    `installed`; a `GUARD MISMATCH` line there means Wishlist took the site first. R3
    there does only what KatSmithy does.
15. **KatSmithy, ours.** On Upgrade Equipment for an armor piece, and on Decorations, R3
    still adds and removes, with a pin on the row. Crafting what you added should still
    take it off the list.

## What each log line means

| Line | Meaning |
| --- | --- |
| `Wishlist r8 loaded` | All four hooks installed at start-up. With My Weapon Tree or KatSmithy three do, and the smithy one follows at the first update. Forge's default filter hides this one. |
| `Wishlist: MHGU 1.4.0 code mismatch at a required function` | A signature differs. Nothing was hooked. |
| `Wishlist: quests.bin not found; quest pins are off` | The table file is missing from the package. |
| `Wishlist: quests.bin is damaged; quest pins are off` | The table is not version 2, for example an r4 file left in place. |
| `Wishlist pins hidden: native row or atlas validation failed; stage=N` | A row failed its checks. N is where, 1..8, in `Row::read`. |
| `Wishlist pins hidden: native pin allocation or initialization failed; stage=N` | Creating a pin failed. N is the step in `gui.rs`. |
| `Wishlist: My Weapon Tree found; R3 and smithy pins stay on decorations and armor upgrades` | It saw `my_weapon_tree.nro`. Forge's default filter hides this one. |
| `Wishlist: KatSmithy found; R3 and smithy pins stay on decorations and armor upgrades` | It saw `katsmithy.nro`. Forge's default filter hides this one. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 guard OK (E92D41F0 E24DD018)`, then `installed` | KatSmithy's own line: its smithy probe took the site, so Wishlist deferred. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 GUARD MISMATCH: found ... expected ...: NOT hooked` | KatSmithy found the site already hooked at its start-up, so its smithy window probe is missing. Wishlist should install that hook at the first update, not at start-up. |
| `Wishlist smithy hook: ...` | The late smithy hook failed; R3 and smithy pins are off, the rest works. |
| `Wishlist: Could not write wishlist.ini` | A save failed. It retries once a second. |
