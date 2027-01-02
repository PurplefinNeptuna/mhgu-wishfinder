/* WishFinder API version 9, for C++ (and C) Forge plugins.
 * Copyright (c) 2026 PurplefinNeptuna, MIT license.
 *
 * WishFinder lists the materials the player wants and marks the quests that give them. Your plugin
 * doesn't link against it. Instead, it exports wishfinder_on_register, and WishFinder calls that
 * with a table of its functions. example.cpp shows how. Without WishFinder, nothing calls it, and
 * your plugin loads and works as usual.
 *
 * The rules, in short. The WishFinder book has them in full.
 *
 * - WishFinder calls wishfinder_on_register once, from its first forge_onUpdate. Every plugin's
 *   forge_onInit has run by then, so load order doesn't matter.
 * - Keep the table: it stays valid for as long as the game runs. If your second forge_onUpdate
 *   comes without it, WishFinder is missing, switched off or older than r72.
 * - Use the table when its `version` is WISHFINDER_API_VERSION (9) or more. A later version only
 *   adds entries at the end. Call only the entries this header names.
 * - WishFinder r181 and older have version 8, without weapon_parent_full. To work with them too,
 *   accept 8 and call weapon_parent_full only from 9 on.
 * - Each table entry is the WishFinder function wishfinder_ plus the entry's name: sync is
 *   wishfinder_sync. protected_ is wishfinder_protected.
 * - add, target, remove and sync are queued for WishFinder's next update. True means the request
 *   was taken, not that the list changed yet. False means try again on a later update.
 * - Everything else answers on the spot. Nothing locks or reads files, so any thread may call.
 */
#ifndef WISHFINDER_H
#define WISHFINDER_H

#include <stdint.h>
#ifndef __cplusplus
#include <stdbool.h>
#endif

#define WISHFINDER_API_VERSION 9u

#ifdef __cplusplus
extern "C" {
#endif

/* One item on the list: up to four materials and a name for the panel. */
typedef struct {
    uint32_t key;       /* see wishfinder_key */
    uint16_t items[4];  /* game item IDs, 0 for an empty slot */
    uint8_t counts[4];  /* how many of each */
    char name[48];      /* shown in the panel; NUL-terminated or cut at 47 bytes */
} WishFinderEntry;      /* 64 bytes, 4-byte aligned */

/* The Smithy row the player is on, from smithy_node. */
typedef struct {
    uint32_t state;           /* uUIBlackSmith +4, the whole state word */
    uint16_t category;        /* +0x5c, the equipment type: weapon table + 7 */
    uint16_t number;          /* the cursor row's number, 0 for an empty row */
    uint8_t reserved[2];      /* always zero: the game carries no selected level here */
    uint16_t frame;           /* counts every fill since WishFinder loaded */
    uint8_t reserved_tail[4]; /* always zero */
} WishFinderSmithyNode;       /* 16 bytes, 4-byte aligned */

/* One weapon at one level, from weapon_parent_full. */
typedef struct {
    uint16_t category;   /* the equipment type */
    uint16_t number;     /* the weapon number */
    uint8_t level;       /* counted from 1 */
    uint8_t reserved[3]; /* always zero */
} WishFinderWeapon;      /* 8 bytes, 4-byte aligned */

/* kind 0 craft, 1 upgrade, 2 decoration, 3 kinsect level-up; category the equipment type; level counted from 0. */
static inline uint32_t wishfinder_key(uint8_t kind, uint8_t category, uint16_t number, uint8_t level) {
    return (uint32_t)(kind & 3) << 30 | (uint32_t)(level & 0x3f) << 24 | (uint32_t)category << 16 | number;
}

/* Key kinds: the Smithy screen that makes the item, in a key's top two bits. */
enum {
    WISHFINDER_KIND_FORGE = 0,
    WISHFINDER_KIND_UPGRADE = 1,
    WISHFINDER_KIND_DECORATION = 2,
    WISHFINDER_KIND_KINSECT = 3,
};

/* The kind of a key: one of the WISHFINDER_KIND_ values. */
static inline uint8_t wishfinder_key_kind(uint32_t key) {
    return (uint8_t)(key >> 30);
}

/* smithy_sound kinds: the Smithy's own tones. */
enum { WISHFINDER_SOUND_ACCEPT = 0, WISHFINDER_SOUND_CANCEL = 1, WISHFINDER_SOUND_DENY = 2 };

typedef struct {
    uint32_t version;    /* what wishfinder_api_version returns */
    bool (*add)(const WishFinderEntry *entry);
    bool (*remove)(uint32_t key);
    bool (*sync)(uint32_t owner, const WishFinderEntry *entries, uint32_t count);
    bool (*search)(uint32_t owner, uint32_t key);
    bool (*smithy_node)(WishFinderSmithyNode *out);
    uint8_t (*weapon_owned)(uint32_t category, uint16_t number);
    bool (*weapon_step)(uint32_t category, uint16_t number, uint8_t level, WishFinderEntry *out);
    bool (*weapon_parent)(uint32_t category, uint16_t number, uint8_t level, uint32_t *out);
    bool (*smithy_sound)(uint8_t kind);
    bool (*target)(const WishFinderEntry *entry);
    bool (*protected_)(uint32_t key);
    bool (*smithy_entry)(WishFinderEntry *out);
    bool (*armor_piece)(uint32_t category, uint16_t number, WishFinderEntry *out);
    uintptr_t reserved;  /* always 0 */
    bool (*weapon_parent_full)(uint32_t category, uint16_t number, uint8_t level, WishFinderWeapon *out);
} WishFinderApi;    /* 64 bytes on the Switch's 32-bit ARM */

/* Your plugin defines and exports this. WishFinder calls it. */
void wishfinder_on_register(const WishFinderApi *api);

#ifdef __cplusplus
}
#endif

#endif
