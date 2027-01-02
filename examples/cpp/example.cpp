// WishFinder example for a C++ Forge plugin.
// Copyright (c) 2026 PurplefinNeptuna, MIT license.
//
// It uses every call in WishFinder's table, for the same five jobs as the Rust example. Each
// function here has the same name, inputs and result as its Rust twin in example.rs.
//
// - keep holds a list of the mod's own on the player's WishFinder, tagged [EXA] (sync).
// - toggle_armor_piece adds or removes the armor piece under the Smithy's cursor (smithy_entry,
//   search, protected_, add, remove, smithy_sound).
// - add_armor_set adds every piece of an armor set that isn't listed yet (armor_piece).
// - toggle_line lists what the player still needs to reach a weapon level. That includes the
//   weapons it is derived from, and the last step becomes a chain target (weapon_owned,
//   weapon_step, weapon_parent_full, target). toggle_weapon_line does it for the weapon under the cursor
//   (smithy_node).
// - add_weapon_forge and add_weapon_upgrade add one weapon level the way the player picked it on
//   the mod's own screen (weapon_step, add).
//
// Without WishFinder, every function here does nothing: each checks for the table first. It builds
// like the C++ plugin template (g++ -std=c++17, no exceptions, no RTTI, no standard library). Copy
// what you need into your plugin.cpp beside wishfinder.h, with wishfinder_on_register and
// forge_onUpdate at the bottom. Add wishfinder_on_register to the symbols your plugin exports (the
// template's src/exports.txt, next to forge_onInit).
//
// The WishFinder book (wishfinder-book/index.html in the API kit) has the full rules and the key
// format.
#include <stdint.h>
#include "wishfinder.h"

namespace example {

// WishFinder's table. It stays null when WishFinder is missing or older than r190.
const WishFinderApi *g_api = nullptr;

// The player's own list, as search's owner. A mod never syncs under it.
constexpr uint32_t PLAYER = 0;
// The tag shown in WishFinder's panel: four ASCII bytes read as a little-endian word.
constexpr uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;

// ---- 1. A list of the mod's own ----------------------------------------------------------------

// ANCHOR: keep
// A checksum of the list WishFinder took last, 0 for none.
uint32_t g_sent = 0;

// Keeps `list` as this mod's entries on WishFinder, and returns whether WishFinder has it. It sends
// the list only when it changed since WishFinder took it last. If WishFinder can't queue it, the
// next call tries again. WishFinder doesn't save these entries, so call this every update.
bool keep(const WishFinderEntry *list, uint32_t count) {
    if (!g_api) return false;
    // A checksum of the list's bytes (FNV-1a). It is never 0, so an empty list still goes out once.
    const uint8_t *bytes = reinterpret_cast<const uint8_t *>(list);
    uint32_t sum = 0x811c9dc5u;
    for (uint32_t i = 0; i < count * sizeof(WishFinderEntry); ++i) {
        sum ^= bytes[i];
        sum *= 0x01000193u;
    }
    if (sum == 0) sum = 1;
    // The same list as last time: WishFinder has it already.
    if (sum == g_sent) return true;
    bool taken = g_api->sync(OWNER, list, count);
    if (taken) g_sent = sum;
    return taken;
}
// ANCHOR_END: keep

// ANCHOR: toggle
// What a toggle did. The matching Smithy tone has already played, except for Skipped.
enum class Toggle {
    // No WishFinder, or nothing to toggle here.
    Skipped,
    Added,
    Removed,
    // WishFinder refused, a chain target still needs the item, or there was nothing to add.
    Refused,
};

// Plays the Smithy's tone for a toggle's result, and returns the result.
Toggle finish(Toggle result) {
    if (!g_api) return result;
    switch (result) {
    case Toggle::Added:
        g_api->smithy_sound(WISHFINDER_SOUND_ACCEPT);
        break;
    case Toggle::Removed:
        g_api->smithy_sound(WISHFINDER_SOUND_CANCEL);
        break;
    case Toggle::Refused:
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        break;
    case Toggle::Skipped:
        break;
    }
    return result;
}
// ANCHOR_END: toggle

// ---- 2. The armor piece under the cursor -------------------------------------------------------

// ANCHOR: armor_piece
// Adds the piece under the Smithy's armor-list cursor to the player's list, or removes it when it's
// already there. The entry carries the Smithy's own key, so crafting the piece takes it off the
// list. Skipped anywhere but an armor row, or without WishFinder.
Toggle toggle_armor_piece() {
    if (!g_api) return Toggle::Skipped;
    WishFinderEntry piece{};
    if (!g_api->smithy_entry(&piece)) return Toggle::Skipped;
    Toggle result;
    if (!g_api->search(PLAYER, piece.key)) {
        result = g_api->add(&piece) ? Toggle::Added : Toggle::Refused;
    } else if (!g_api->protected_(piece.key) && g_api->remove(piece.key)) {
        result = Toggle::Removed;
    } else {
        result = Toggle::Refused;
    }
    return finish(result);
}
// ANCHOR_END: armor_piece

// ---- 3. A whole armor set ----------------------------------------------------------------------

// ANCHOR: armor_set
// The five pieces of a set share one number across the armor types 1 (head) to 5 (legs). Adds each
// piece that exists and isn't listed yet, and returns how many WishFinder queued.
uint32_t add_armor_set(uint16_t set) {
    if (!g_api) return 0;
    uint32_t added = 0;
    for (uint32_t type = 1; type <= 5; ++type) {
        WishFinderEntry piece{};
        // A set with no piece of this type answers false.
        if (!g_api->armor_piece(type, set, &piece)) continue;
        if (!g_api->search(PLAYER, piece.key) && g_api->add(&piece)) ++added;
    }
    return added;
}
// ANCHOR_END: armor_set

// ---- 4. A weapon line --------------------------------------------------------------------------

// ANCHOR: read_node
// The row read last update. A row counts as settled when two reads in a row agree. So a mod that
// rewrites the list for one frame can't steer a press. Only forge_onUpdate writes these.
WishFinderSmithyNode g_node{};
bool g_have_node = false;
bool g_settled = false;

// Call once per update.
void read_node() {
    WishFinderSmithyNode now{};
    bool ok = g_api && g_api->smithy_node(&now);
    g_settled = ok && g_have_node && now.state == g_node.state && now.category == g_node.category
        && now.number == g_node.number && now.frame == g_node.frame;
    g_node = now;
    g_have_node = ok;
}
// ANCHOR_END: read_node

// The game's weapon types are 7 to 21 without 12. Other mods add theirs from 25 to 31.
bool is_weapon(uint32_t category) {
    return (category >= 7 && category <= 21 && category != 12) || (category >= 25 && category <= 31);
}

// The weapon tables count levels from 1, and a line ends at the first level with no step.
// The equipment box has room for 32 levels.
constexpr uint8_t MAX_LEVEL = 32;

// The highest level the tables have for a weapon, 0 when they have none.
uint8_t top_level(uint32_t category, uint16_t number) {
    if (!g_api) return 0;
    WishFinderEntry step{};
    uint8_t level = 0;
    while (level < MAX_LEVEL && g_api->weapon_step(category, number, level + 1, &step)) ++level;
    return level;
}

// ANCHOR: line
// The longest line in the game has 15 steps. The rest is room for weapons other mods add.
constexpr uint32_t MAX_STEPS = 64;
// The game's lines span 5 weapons at most.
constexpr uint32_t MAX_WEAPONS = 7;

// The highest level from `to` down to just above `owned` that the Forge list makes. 0 for none.
uint8_t highest_forge(uint32_t category, uint16_t number, uint8_t owned, uint8_t to) {
    WishFinderEntry step{};
    for (uint8_t level = to; level > owned; --level) {
        if (!g_api->weapon_step(category, number, level, &step)) continue;
        if (wishfinder_key_kind(step.key) == WISHFINDER_KIND_FORGE) return level;
    }
    return 0;
}

// Fills `out` with what the player still needs to reach level `to`, by the shortest route, oldest
// step first. Returns how many steps it holds.
uint32_t weapon_line(uint32_t category, uint16_t number, uint8_t to, WishFinderEntry (&out)[MAX_STEPS]) {
    if (!g_api) return 0;
    // The levels `from` to `to` of one weapon that the player needs, both counted from 1.
    struct Span {
        uint32_t category;
        uint16_t number;
        uint8_t from, to;
    };
    Span spans[MAX_WEAPONS];
    uint32_t weapons = 0;
    // Walk back from the weapon the player wants, through the weapons it is derived from.
    while (weapons < MAX_WEAPONS && to > 0) {
        uint8_t owned = g_api->weapon_owned(category, number);
        uint8_t forge = highest_forge(category, number, owned, to);
        uint8_t from = forge != 0 ? forge : owned + 1;
        spans[weapons] = Span{category, number, from, to};
        ++weapons;
        // A level the Forge list makes, or one the player owns, is where the line starts.
        if (forge != 0 || owned > 0) break;
        // Otherwise level 1 is an upgrade from another weapon, whose steps come first.
        WishFinderWeapon parent{};
        if (!g_api->weapon_parent_full(category, number, 1, &parent)) break;
        category = parent.category;
        number = parent.number;
        to = parent.level;
    }
    // The oldest weapon's steps go first, so the list reads in the order the player makes them.
    uint32_t filled = 0;
    for (uint32_t back = weapons; back > 0; --back) {
        const Span &span = spans[back - 1];
        for (uint32_t level = span.from; level <= span.to && filled < MAX_STEPS; ++level) {
            if (g_api->weapon_step(span.category, span.number, level, &out[filled])) ++filled;
        }
    }
    return filled;
}
// ANCHOR_END: line

// ANCHOR: toggle_line
// Lists the line to level `to` of one weapon, with its last step as the chain target. When that
// target is already listed, it takes the line off instead. Plays the Smithy's tone for the result.
// Skipped without WishFinder.
Toggle toggle_line(uint32_t category, uint16_t number, uint8_t to) {
    if (!g_api) return Toggle::Skipped;
    WishFinderEntry steps[MAX_STEPS];
    uint32_t count = weapon_line(category, number, to, steps);
    // The player owns that level already, or the tables have no such level.
    if (count == 0) return finish(Toggle::Refused);
    const WishFinderEntry &last = steps[count - 1];
    if (g_api->search(PLAYER, last.key)) {
        // A step another target still needs can't be removed.
        bool removed = !g_api->protected_(last.key) && g_api->remove(last.key);
        return finish(removed ? Toggle::Removed : Toggle::Refused);
    }
    // Every call goes out even after a refusal, so as much of the line as fits gets listed.
    bool all = true;
    for (uint32_t i = 0; i + 1 < count; ++i) {
        if (!g_api->search(PLAYER, steps[i].key) && !g_api->add(&steps[i])) all = false;
    }
    if (!g_api->target(&last)) all = false;
    // A refusal usually means the list is full. The deny tone tells the player.
    return finish(all ? Toggle::Added : Toggle::Refused);
}
// ANCHOR_END: toggle_line

// The same for the weapon on the settled Smithy row, up to its top level. Skipped when the row
// isn't a settled weapon row, or without WishFinder.
Toggle toggle_weapon_line() {
    if (!g_api || !g_settled || !is_weapon(g_node.category) || g_node.number == 0) return Toggle::Skipped;
    return toggle_line(g_node.category, g_node.number, top_level(g_node.category, g_node.number));
}

// ---- 5. One weapon level, forged or upgraded --------------------------------------------------

// ANCHOR: add_weapon_level
// Adds one weapon level as a forge, the way the player picked it on your screen. `level` counts from
// 1, as the player sees it. False when the Forge list doesn't make that level, or the tables have
// no such level.
bool add_weapon_forge(uint32_t category, uint16_t number, uint8_t level) {
    if (!g_api) return false;
    WishFinderEntry entry{};
    if (!g_api->weapon_step(category, number, level, &entry)) return false;
    // weapon_step answers the forge whenever there is one, so an upgrade here means no forge.
    if (wishfinder_key_kind(entry.key) != WISHFINDER_KIND_FORGE) return false;
    return g_api->add(&entry);
}

// Adds one weapon level as an upgrade, the way the player picked it on your screen. `items` and
// `counts` are the upgrade's materials from your screen, 0 for an empty slot.
bool add_weapon_upgrade(uint32_t category, uint16_t number, uint8_t level, const uint16_t (&items)[4],
                        const uint8_t (&counts)[4]) {
    if (!g_api) return false;
    WishFinderEntry entry{};
    if (!g_api->weapon_step(category, number, level, &entry)) return false;
    // weapon_step gave the forge, so this level is made both ways. Make it the upgrade instead.
    // When the level is only an upgrade, weapon_step's own materials are already the right ones.
    if (wishfinder_key_kind(entry.key) == WISHFINDER_KIND_FORGE) {
        // The key's level counts from 0.
        entry.key = wishfinder_key(WISHFINDER_KIND_UPGRADE, (uint8_t)category, number, level - 1);
        for (int slot = 0; slot < 4; ++slot) {
            entry.items[slot] = items[slot];
            entry.counts[slot] = counts[slot];
        }
    }
    return g_api->add(&entry);
}
// ANCHOR_END: add_weapon_level

// End of namespace example.
}

// ---- What the plugin exports (the template's plugin.cpp has the rest) ---------------------------

// WishFinder finds this function by name in your plugin's symbol table and calls it once.
extern "C" void wishfinder_on_register(const WishFinderApi *api) {
    if (api && api->version >= WISHFINDER_API_VERSION) example::g_api = api;
}

// The standard library isn't linked, so names are copied by hand.
static void set_name(WishFinderEntry &entry, const char *name) {
    uint32_t i = 0;
    for (; name[i] != 0 && i < sizeof entry.name - 1; ++i) entry.name[i] = name[i];
    for (; i < sizeof entry.name; ++i) entry.name[i] = 0;
}

extern "C" void forge_onUpdate(float) {
    // Any key works in a mod's own list, as long as it's unique within it.
    static WishFinderEntry list[2] = {{1, {318, 321, 0, 0}, {5, 5, 0, 0}, {}}, {2, {323, 0, 0, 0}, {3, 0, 0, 0}, {}}};
    if (list[0].name[0] == 0) {
        set_name(list[0], "Defender");
        set_name(list[1], "Defender II");
    }
    // Sends the list only when it changed since WishFinder last took it.
    example::keep(list, 2);
    // Once per update, so a button press can tell whether the Smithy row has settled.
    example::read_node();
    // On buttons of your own while the player is in the Smithy:
    //   example::toggle_armor_piece();
    //   example::add_armor_set(1);
    //   example::toggle_weapon_line();
    // And from your own screen's buttons:
    //   example::toggle_line(9, 5, 7);
    //   example::add_weapon_forge(9, 38, 1);
}
