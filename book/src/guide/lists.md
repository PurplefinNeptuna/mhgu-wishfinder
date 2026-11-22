# The player's list and yours

WishFinder keeps two kinds of entries, and you choose between them by what the item is to the
player.

## The player's own list

Use [`add`](../functions/add.md) and [`remove`](../functions/remove.md) when the player asks your
mod to list or unlist something, for example with a button on a crafting screen of yours. They do
what the right stick does in the Smithy:

- the item joins the player's own list and is saved in `wishfinder.ini`;
- the player can remove it again from WishFinder's panel and from Hunter's Notes;
- it leaves the list by itself when the player makes it, as long as its key is the one the Smithy
  reports (see [Keys](../reference/keys.md)).

Adding a key that is already listed changes nothing, and so does removing one that isn't. A weapon
level is listed only once: adding a weapon step whose level is already listed with the other kind
(0 forged, 1 upgraded) changes nothing either. So when the player has Super Nova 5 listed as an
upgrade and then asks for Super Nova 7, the forge step for level 5 is skipped and 6 and 7 build on
the upgrade. The player's list holds 64 entries.

## A list of your mod's own

Use [`sync`](../functions/sync.md) when your mod keeps a list and WishFinder should mirror it. Each
call replaces everything your mod listed before. Your entries:

- show in the panel as `[TAG] Craft: name`, where `TAG` is your owner tag, with no Remove button;
- are not saved, so send your list again after every start;
- change only when your mod sends a new list.

Every mod that syncs shares one limit of 64 entries, apart from the player's 64.

## Asking

[`search`](../functions/search.md) tells you whether a key is listed: owner 0 asks about the
player's list, your tag about your synced entries. [`protected_`](../functions/protected.md) tells
you whether the player's list keeps a key for a chain target (see
[Weapon lines and chain targets](chains.md)).

## Owner tags

An owner tag is four ASCII bytes read as a little-endian `uint32_t`, so `'M' | 'W' << 8 | 'T' << 16`
is `MWT`. WishFinder shows its printable bytes up to the first zero. Tag 0 is the player's own list,
so `sync` refuses it.

```c
static const uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;   /* shown as [EXA] */
```
