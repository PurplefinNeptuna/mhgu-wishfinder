# Testing Wishlist r3

Nothing here has run in the game. Run on Eden with `key-quest-markers` r20 and
`wishlist` r3 installed. Send `~/.local/share/eden/log/eden_log.txt` afterwards,
and your own words on what you saw.

## Steps

1. **Smithy, weapons.** Forge Weapons, highlight an item, click the right stick.
   Expect a confirm sound. Open **Plugin UI > Wishlist**: the name and materials
   should match the screen, with the real owned count, and the item's icon gets a pin.
2. **Armor and decorations.** Repeat on Forge Armor and Decorations. Resort and
   Show Skills on Start should still work as normal.
3. **Upgrade.** Upgrade Equipment, pick a piece, click the right stick on the
   Level Up row.
4. **Remove.** Click the right stick on a listed row. Expect a cancel sound and the
   entry gone.
5. **Quest counter.** Open it in the Village and the Hub. Short materials should
   pin quests at the top left of the row, each pin with a black shadow. Scroll
   through pages. Pins should follow their quests and never stick to a reused row.
6. **Paging.** In the smithy, change pages and categories. The pin should stay on its
   item and go when you scroll away. Both pins should sit where they did in r2.
7. **Rank.** Compare a Rathian quest at low, high and G rank with a Rathian item on
   the list, such as Rathian Scale+.
8. **Colours.** Turn a source off, then Save & apply. Pins should change colour or go.
9. **Owned counts.** Get enough of one material. Reopen the counter, and its pins
   should go.
10. **Finished items.** Craft a listed weapon, armor piece, decoration and upgrade.
    Each should leave the list by itself.
11. **Restart.** The list and settings should come back.
12. **Together.** A row with both a Key Quest Markers badge and a pin should show
    both, and leaving and reopening the counter should be stable.

## What each log line means

| Line | Meaning |
| --- | --- |
| `Wishlist r3 loaded` | All four hooks installed. Forge's default filter hides this one. |
| `Wishlist: MHGU 1.4.0 code mismatch at a required function` | A signature differs. Nothing was hooked. |
| `Wishlist: quests.bin not found; quest pins are off` | The table file is missing from the package. |
| `Wishlist pins hidden: native row or atlas validation failed; stage=N` | A row failed its checks. N is where, 1..8, in `Row::read`. |
| `Wishlist pins hidden: native pin allocation or initialization failed; stage=N` | Creating a pin failed. N is the step in `gui.rs`. |
| `Wishlist: Could not write wishlist.ini` | A save failed. It retries once a second. |
