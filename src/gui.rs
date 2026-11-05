//! The pin: two native texture children on each quest row, a black shadow and the
//! coloured shape over it. The game owns their MT allocations and draw caches; no
//! archive replacement, overlay, or game pointer is retained by this plugin.
use crate::memory::{self, BASE};
use core::sync::atomic::{AtomicU32, Ordering};
use forge::mt::dti::MtDti;

const SHADOW_ID: u32 = 0x574c5331; // WLS1, outside the counter's object IDs.
const PIN_ID: u32 = 0x574c5032; // WLP2.
const TEXTURE_BYTES: usize = 304;
const BASE_NODES: u32 = 12; // The row resource's lookup objects, root included.
const BASE_DRAWABLES: u32 = 9;
const MAX_NODES: u32 = 64;
const ATLAS: u32 = 22; // HD_lobby00, loaded with the row.
const PIN_RECT: [f32; 4] = [425., 272., 445., 298.];
const PIN_SIZE: [f32; 2] = [20., 26.];
const SHADOW_OFFSET: f32 = 2.0;
const SHADOW_COLOR: u32 = 0xff00_0000;
// The row's own objects use Priority 0..2. Shadow first, so a child re-sort
// (0xa4915c, ascending by +0x60) keeps the draw order the sibling links give.
const SHADOW_PRIORITY: u32 = 3;
const PIN_PRIORITY: u32 = 4;
static FAILURE: AtomicU32 = AtomicU32::new(0);
pub fn take_failure() -> u32 {
    FAILURE.swap(0, Ordering::Relaxed)
}
fn base() -> u32 {
    BASE.load(Ordering::Relaxed)
}
fn method(object: u32, offset: u32) -> Option<u32> {
    let vft = memory::word(object)?;
    let f = memory::word(vft.checked_add(offset)?)?;
    memory::executable(f, 4).then_some(f)
}
fn is_type(object: u32, dti: u32) -> bool {
    let Some(f) = method(object, 0x14) else {
        return false;
    };
    let get: unsafe extern "C" fn(u32) -> u32 = unsafe { core::mem::transmute(f as usize) };
    unsafe { get(object) == dti }
}
// Callers checked writable storage and native ownership before using these
// scalar writes. No references are formed to the game's mutable objects.
unsafe fn word(address: u32, value: u32) {
    unsafe { core::ptr::write_volatile(address as *mut u32, value) };
}
unsafe fn bits(address: u32, value: f32) {
    unsafe { word(address, value.to_bits()) };
}
fn integer(offset: u32, object: u32, value: u32) {
    let f: unsafe extern "C" fn(u32, u32) =
        unsafe { core::mem::transmute((base() + offset) as usize) };
    unsafe { f(object, value) };
}

#[derive(Clone, Copy)]
pub struct Row {
    root: u32,
    instance: u32,
    objects: u32,
    owner: u32,
    parent: u32,
    tail: u32,
    resource: u32,
    cache: u32,
    shadow: u32,
    pin: u32,
    nodes: u32,
}
impl Row {
    fn read(instance: u32, root_dti: u32, texture_dti: u32) -> Option<Self> {
        let mut stage = 1;
        let result = (|| {
            if !memory::writable(instance, 224) {
                return None;
            }
            stage = 2;
            let objects = memory::word(instance + 0xd8)?;
            let root = memory::word(instance + 0xdc)?;
            if !memory::readable(objects, BASE_NODES as usize * 4)
                || !memory::writable(root, 176)
                || memory::word(objects)? != root
                || !is_type(root, root_dti)
            {
                return None;
            }
            stage = 3;
            let description = memory::word(root + 0x9c)?;
            // The unmodified counter row is animation 20 with 12 lookup objects,
            // 15 sequences and 9 drawables. The runtime map may hold later children.
            if memory::word(description)? != 20
                || memory::half(description + 4)? != 12
                || memory::half(description + 6)? != 15
                || memory::word(description + 8)? != 9
                || memory::word(root + 0xa0)? != objects
                || memory::word(root + 0x50)? != 1
            {
                return None;
            }
            stage = 4;
            let cache = memory::word(root + 0xa4)?;
            if cache == 0
                || memory::word(root + 0x80)? != cache
                || !memory::readable(cache, BASE_DRAWABLES as usize * 16 + 8)
            {
                return None;
            }
            stage = 5;
            let parent = memory::word(objects + 4)?;
            let source = memory::word(objects + 8)?;
            if !memory::writable(parent, 192)
                || memory::word(parent + 0x50)? != 14
                || !memory::readable(source, TEXTURE_BYTES)
                || memory::word(source + 0x50)? != 12
                || memory::word(source + 0x70)? != parent
                || !is_type(source, texture_dti)
            {
                return None;
            }
            stage = 6;
            // a38828 passes instance+0x6c to a38bc0, which assigns it to each
            // object's +0x74. This is the owning cGUI, not the animation instance.
            let owner = memory::word(instance + 0x6c)?;
            let resource = memory::word(source + 0x78)?;
            if !memory::readable(owner, 4) || resource == 0 || memory::word(source + 0x74)? != owner
            {
                return None;
            }
            stage = 7;
            let lookup: unsafe extern "C" fn(u32, u32) -> u32 =
                unsafe { core::mem::transmute((base() + 0xb80fd0) as usize) };
            let atlas = unsafe { lookup(resource, ATLAS) };
            if !memory::readable(atlas, 64)
                || memory::word(atlas)? != ATLAS
                || memory::word(atlas + 12)? != 0x02000200
                || memory::word(atlas + 0x28)? == 0
            {
                return None;
            }
            stage = 8;
            let mut tail = memory::word(parent + 0x68)?;
            let (mut shadow, mut pin) = (0, 0);
            let mut seen = [0; MAX_NODES as usize];
            // A bounded sibling chain, with cycles and marker collisions refused.
            // Only this direct parent is searched; the ticket subtree stays separate.
            for i in 0..seen.len() {
                if tail == 0
                    || seen[..i].contains(&tail)
                    || !memory::writable(tail, 0x94)
                    || memory::word(tail + 0x70)? != parent
                {
                    return None;
                }
                seen[i] = tail;
                let id = memory::word(tail + 0x50)?;
                if id == SHADOW_ID || id == PIN_ID {
                    let slot = if id == SHADOW_ID { &mut shadow } else { &mut pin };
                    if *slot != 0
                        || !memory::writable(tail, TEXTURE_BYTES)
                        || !is_type(tail, texture_dti)
                        || memory::word(tail + 0x74)? != owner
                        || memory::word(tail + 0x78)? != resource
                    {
                        return None;
                    }
                    *slot = tail;
                }
                let next = memory::word(tail + 0x6c)?;
                if next == 0 {
                    // Native cleanup 0x5456e4 indexes the map up to this linked-tree
                    // count, which includes children added by other plugins.
                    let count: unsafe extern "C" fn(u32) -> u32 =
                        unsafe { core::mem::transmute((base() + 0xa38ffc) as usize) };
                    let nodes = unsafe { count(instance) };
                    if !(BASE_NODES..=MAX_NODES).contains(&nodes)
                        || !memory::readable(objects, nodes as usize * 4)
                        || (shadow != 0) != (pin != 0)
                    {
                        return None;
                    }
                    let mapped = |object| {
                        (BASE_NODES..nodes).any(|i| memory::word(objects + i * 4) == Some(object))
                    };
                    if shadow != 0 && !(mapped(shadow) && mapped(pin)) {
                        return None;
                    }
                    return Some(Self {
                        root,
                        instance,
                        objects,
                        owner,
                        parent,
                        tail,
                        resource,
                        cache,
                        shadow,
                        pin,
                        nodes,
                    });
                }
                tail = next;
            }
            None
        })();
        if result.is_none() {
            // Store only a small stage number; game pointers never escape the callback.
            let _ = FAILURE.compare_exchange(0, stage, Ordering::Relaxed, Ordering::Relaxed);
        }
        result
    }
    pub fn hide(self) {
        if self.pin != 0 {
            integer(0xa47950, self.shadow, 0);
            integer(0xa47950, self.pin, 0);
        }
    }
    /// Colour and place the pin, creating its children the first time a row needs one.
    pub fn show(mut self, texture: &MtDti, color: u32, x: f32, y: f32) -> Result<(), u32> {
        if self.pin == 0 {
            self = create(self, texture)?;
        }
        place(self, self.pin, x, y);
        place(self, self.shadow, x + SHADOW_OFFSET, y + SHADOW_OFFSET);
        tint(self.shadow, SHADOW_COLOR);
        tint(self.pin, color);
        integer(0xa47950, self.shadow, 1);
        integer(0xa47950, self.pin, 1);
        Ok(())
    }
}

// PosX/PosY setters use the game's VFP scalar ABI. Their verified scalar fields
// plus the transform dirty bits give the same result without a float-call shim.
fn place(row: Row, object: u32, x: f32, y: f32) {
    if memory::word(object + 0x80) == Some(x.to_bits())
        && memory::word(object + 0x84) == Some(y.to_bits())
    {
        return;
    }
    unsafe {
        bits(object + 0x80, x);
        bits(object + 0x84, y);
        word(object + 0x54, memory::word(object + 0x54).unwrap() | 0x20000);
        word(row.root + 0x8c, memory::word(row.root + 0x8c).unwrap() | 2);
    }
}
fn tint(object: u32, value: u32) {
    let color: unsafe extern "C" fn(u32, *const u32, u32) =
        unsafe { core::mem::transmute((base() + 0xa4e0b8) as usize) };
    for vertex in 0..4 {
        unsafe { color(object, &value, vertex) };
    }
}

struct Allocation {
    allocator: u32,
    free: u32,
    pointer: u32,
}
impl Allocation {
    fn mapping(bytes: usize) -> Option<Self> {
        // Native map construction and destruction both use cGUIInstance's DTI
        // (verified GOT slot main+0x18422b4), independently of the Texture allocator.
        let dti = MtDti::find("cGUIInstance")?;
        let getter: unsafe extern "C" fn(u32) -> u32 =
            unsafe { core::mem::transmute((base() + 0x7aa47c) as usize) };
        let allocator = unsafe { getter(dti as *const _ as u32) };
        let allocate = method(allocator, 0x1c)?;
        let free = method(allocator, 0x34)?;
        let f: unsafe extern "C" fn(u32, u32, u32) -> u32 =
            unsafe { core::mem::transmute(allocate as usize) };
        let pointer = unsafe { f(allocator, bytes as u32, 16) };
        let result = Self {
            allocator,
            free,
            pointer,
        };
        if !memory::writable(pointer, bytes) || pointer & 15 != 0 {
            return None;
        }
        Some(result)
    }
    fn texture(dti: &MtDti) -> Option<Self> {
        let address = dti as *const _ as u32;
        let getter: unsafe extern "C" fn(u32) -> u32 =
            unsafe { core::mem::transmute((base() + 0x7aa47c) as usize) };
        let allocator = unsafe { getter(address) };
        let allocate = method(allocator, 0x20)?;
        let free = method(allocator, 0x34)?;
        let f: unsafe extern "C" fn(u32, u32, u32, u32) -> u32 =
            unsafe { core::mem::transmute(allocate as usize) };
        // The owning native destructor frees through this DTI's MT allocator.
        // Forge's malloc cannot be substituted for game-owned object memory.
        let pointer = unsafe { f(allocator, TEXTURE_BYTES as u32, 16, dti.id()) };
        if pointer == 0 {
            return None;
        }
        let result = Self {
            allocator,
            free,
            pointer,
        };
        if !memory::writable(pointer, TEXTURE_BYTES) || pointer & 15 != 0 {
            return None;
        }
        unsafe { core::ptr::write_bytes(pointer as *mut u8, 0, TEXTURE_BYTES) };
        Some(result)
    }
}
impl Drop for Allocation {
    fn drop(&mut self) {
        if self.pointer != 0 {
            let f: unsafe extern "C" fn(u32, u32) =
                unsafe { core::mem::transmute(self.free as usize) };
            unsafe { f(self.allocator, self.pointer) };
        }
    }
}
struct Constructed {
    pointer: u32,
    destroy: u32,
}
impl Drop for Constructed {
    fn drop(&mut self) {
        if self.pointer != 0 {
            let f: unsafe extern "C" fn(u32) =
                unsafe { core::mem::transmute(self.destroy as usize) };
            unsafe { f(self.pointer) };
        }
    }
}
fn texture(row: Row, dti: &MtDti, id: u32, priority: u32) -> Result<Constructed, u32> {
    let address = dti as *const _ as u32;
    let mut storage = Allocation::texture(dti).ok_or(1u32)?;
    // This game's Texture DTI has only three virtual slots: no placement
    // constructor at +0x0c. The verified standalone constructor takes storage in r0.
    let f: unsafe extern "C" fn(u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0xa4f60c) as usize) };
    let object = unsafe { f(storage.pointer) };
    if object != storage.pointer {
        return Err(2);
    }
    let destroy = method(object, 4).ok_or(3u32)?;
    let owned = Constructed {
        pointer: object,
        destroy,
    };
    storage.pointer = 0; // Constructor succeeded: the native destructor now owns the block.
    if !is_type(object, address) {
        return Err(4);
    }
    unsafe {
        word(object + 0x50, id);
        word(object + 0x74, row.owner);
        word(object + 0x78, row.resource);
        bits(object + 0xb4, PIN_SIZE[0]);
        bits(object + 0xb8, PIN_SIZE[1]);
        word(
            object + 0x54,
            memory::word(object + 0x54).ok_or(4u32)? | 0x20000,
        );
    }
    // Match Tex_icon's decoded static style. GUI kinds 17/18 store immediate
    // values: Mask=0 draws colour; Mask=1 enters the native mask-writing pass.
    // Each setter has a two-integer ABI; resource/sequence bytes stay untouched.
    for (offset, value) in [
        (0xa4dc24, 1),
        (0xa4a9f4, 0),
        (0xa47a94, 0),
        (0xa4dca0, 0),
        (0xa47a04, priority),
        (0xa4aa24, 1),
        (0xa4aa5c, 1),
        (0xa4aa94, 3),
        (0xa4aac8, 3),
        (0xa4aafc, 3),
        (0xa4dc54, 0),
        (0xa4fa5c, 0),
    ] {
        integer(offset, object, value);
    }
    integer(0xa4faf0, object, ATLAS);
    if memory::word(object + 0x104).ok_or(5u32)? == 0 {
        return Err(5);
    }
    let f: unsafe extern "C" fn(u32, *const f32) =
        unsafe { core::mem::transmute((base() + 0xa4fb58) as usize) };
    unsafe { f(object, PIN_RECT.as_ptr()) };
    integer(0xa47950, object, 0);
    Ok(owned)
}
/// Both children succeed together or the row is left exactly as it was.
fn create(mut row: Row, dti: &MtDti) -> Result<Row, u32> {
    let mut shadow = texture(row, dti, SHADOW_ID, SHADOW_PRIORITY)?;
    let mut pin = texture(row, dti, PIN_ID, PIN_PRIORITY)?;
    // One map slot per linked node, and one begin/end pair per drawable plus the
    // terminator. Nodes beyond the resource's twelve count as drawable children.
    let map_bytes = (row.nodes as usize + 2) * 4;
    let cache_bytes = ((BASE_DRAWABLES + row.nodes - BASE_NODES + 2) * 16 + 8) as usize;
    let mut mapping = Allocation::mapping(map_bytes).ok_or(9u32)?;
    // Preserve every binding at its index, including another plugin's children.
    unsafe {
        core::ptr::copy_nonoverlapping(
            row.objects as *const u8,
            mapping.pointer as *mut u8,
            map_bytes - 8,
        );
        word(mapping.pointer + row.nodes * 4, shadow.pointer);
        word(mapping.pointer + row.nodes * 4 + 4, pin.pointer);
    }
    let allocate = method(row.root, 0x58).ok_or(6u32)?;
    let release = method(row.root, 0x5c).ok_or(6u32)?;
    let f: unsafe extern "C" fn(u32, u32) -> u32 =
        unsafe { core::mem::transmute(allocate as usize) };
    let cache = unsafe { f(row.root, cache_bytes as u32) };
    if cache == 0 {
        return Err(7);
    }
    let free: unsafe extern "C" fn(u32, u32) = unsafe { core::mem::transmute(release as usize) };
    if !memory::writable(cache, cache_bytes) || cache & 15 != 0 {
        unsafe { free(row.root, cache) };
        return Err(8);
    }
    unsafe { core::ptr::write_bytes(cache as *mut u8, 0, cache_bytes) };
    // Publish only after every allocation and initialization succeeded. Root
    // destruction frees the new cache; child destruction frees the textures.
    // Publish both map aliases before linking, so the tree never has more nodes
    // than the map has entries. The walker paints in link order: shadow, then pin.
    unsafe {
        word(row.instance + 0xd8, mapping.pointer);
        word(row.root + 0xa0, mapping.pointer);
        word(row.root + 0xa4, cache);
        word(row.root + 0x80, cache);
        integer(0xa4844c, row.tail, shadow.pointer); // Also supplies the parent link.
        integer(0xa4844c, shadow.pointer, pin.pointer);
        word(
            row.parent + 0x54,
            memory::word(row.parent + 0x54).unwrap() | 0x80000,
        );
        word(row.root + 0x8c, memory::word(row.root + 0x8c).unwrap() | 3);
    }
    let old_map_free: unsafe extern "C" fn(u32, u32) =
        unsafe { core::mem::transmute(mapping.free as usize) };
    mapping.pointer = 0; // The animation destructor now owns the expanded map.
    unsafe { old_map_free(mapping.allocator, row.objects) };
    unsafe { free(row.root, row.cache) };
    row.objects = 0; // Replaced storage: this handle must not read it again.
    row.shadow = shadow.pointer;
    row.pin = pin.pointer;
    shadow.pointer = 0; // Reachable from the row: native ownership takes over.
    pin.pointer = 0;
    Ok(row)
}

pub struct Rows {
    pub rows: [Option<Row>; 8],
    pub texture: &'static MtDti,
}
/// The eight rows of the normal counter list, called only after its builder ran
/// on the GUI thread. Handles hold callback-scoped pointers; nothing is retained.
pub fn rows(ui: u32) -> Option<Rows> {
    let holder = memory::word(ui.checked_add(0x24)?)?;
    if !memory::readable(holder, 0x29c) || method(holder, 0xac).is_none() {
        return None;
    }
    let identity: unsafe extern "C" fn(u32) -> u32 =
        unsafe { core::mem::transmute((base() + 0x546f28) as usize) };
    if unsafe { identity(holder) } != 5 {
        return None;
    }
    let count = memory::word(holder + 0x298)?;
    if count > 512 {
        return None;
    }
    let texture = MtDti::find("cGUIObjTexture")?;
    let root = MtDti::find("cGUIObjRoot")?;
    if texture.size() != TEXTURE_BYTES || root.size() != 176 {
        return None;
    }
    let mut rows = [None; 8];
    for (i, row) in rows.iter_mut().enumerate() {
        let index = 16 + i as u32;
        *row = (|| {
            let (table, local) = if index < count {
                (memory::word(holder + 0xf8)?, index)
            } else {
                (memory::word(holder + 0x294)?, index - count)
            };
            if !memory::readable(table, (local as usize + 1) * 4) {
                return None;
            }
            let instance = memory::word(table.checked_add(local * 4)?)?;
            Row::read(
                instance,
                root as *const _ as u32,
                texture as *const _ as u32,
            )
        })();
    }
    Some(Rows { rows, texture })
}
