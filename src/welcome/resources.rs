//! The welcome window's fonts and icon texture, per ImGui context.
use super::*;

/// The loaded CJK fonts belong to the context they were added to. A shutdown hook advances the epoch,
/// so a context reusing a freed one's address still loads its own (the Damage Numbers pattern).
pub(super) static FONTS: [AtomicPtr<RawFont>; 3] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 3];
pub(super) static TRIED: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
pub(super) static CONTEXT: AtomicPtr<ImGuiContext> = AtomicPtr::new(core::ptr::null_mut());
pub(super) static EPOCH: AtomicU32 = AtomicU32::new(0);
pub(super) static CONTEXT_EPOCH: AtomicU32 = AtomicU32::new(u32::MAX);
pub(super) static FONT_WARNED: AtomicBool = AtomicBool::new(false);

pub(super) unsafe extern "C" fn context_ended(_context: *mut ImGuiContext, _hook: *mut ImGuiContextHook) {
    EPOCH.fetch_add(1, Ordering::Relaxed);
}

/// The font for this language: Forge's for the Latin ones, a CJK subset for Chinese and Korean, loaded once per
/// context on first use. A missing file logs once and falls back to Forge's font.
/// Forget the fonts and the icon texture of a context that ended or was replaced (their memory went with it).
pub(super) fn this_context() {
    let context = unsafe { igGetCurrentContext() };
    let epoch = EPOCH.load(Ordering::Relaxed);
    if CONTEXT.load(Ordering::Relaxed) != context || CONTEXT_EPOCH.load(Ordering::Relaxed) != epoch {
        CONTEXT.store(context, Ordering::Relaxed);
        CONTEXT_EPOCH.store(epoch, Ordering::Relaxed);
        for (font, tried) in FONTS.iter().zip(&TRIED) {
            font.store(core::ptr::null_mut(), Ordering::Relaxed);
            tried.store(false, Ordering::Relaxed);
        }
        ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
        // SAFETY: the hook record is copied by ImGui; the callback touches only an atomic.
        unsafe {
            let hook = ImGuiContextHook {
                HookId: 0,
                Type: ImGuiContextHookType::Shutdown,
                Owner: 0,
                Callback: Some(context_ended),
                UserData: core::ptr::null_mut(),
            };
            igAddContextHook(context, &hook);
        }
    }
}

/// The imitation atlas (`native::IMITATION`'s pieces) as a texture of this context, made once the pieces are read; its
/// pixels go back to the heap as soon as the texture holds them. Null until then, or when the pieces could not be read
/// or the renderer cannot take textures: the window then draws plain shapes in their place.
pub(super) static ATLAS_TEXTURE: AtomicPtr<ImTextureData> = AtomicPtr::new(core::ptr::null_mut());
/// The texture's context shutdown hook, removed when the window frees the texture itself.
pub(super) static ATLAS_HOOK: AtomicU32 = AtomicU32::new(0);
pub(super) fn atlas_texture() -> *mut ImTextureData {
    let mut made = ATLAS_TEXTURE.load(Ordering::Relaxed);
    // A window opened again soon after the last closed finds that one's texture still being given back (`release`):
    // marked to die but not yet freed, it is kept; already freed by the renderer, it goes and a new one is made.
    // SAFETY: the texture is this context's, registered by this function; the renderer changes its status only on
    // this thread.
    unsafe {
        if let Some(t) = made.as_mut() {
            match t.Status {
                ImTextureStatus::WantDestroy => {
                    ImTextureData_SetStatus(made, ImTextureStatus::OK);
                    t.UnusedFrames = 0;
                }
                ImTextureStatus::Destroyed => {
                    igRemoveContextHook(igGetCurrentContext(), ATLAS_HOOK.load(Ordering::Relaxed));
                    igUnregisterUserTexture(made);
                    ImTextureData_destroy(made);
                    ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
                    made = core::ptr::null_mut();
                }
                _ => {}
            }
        }
    }
    // SAFETY: replaced only by `native::open_welcome`, while the window is closed.
    let Some(assets) = (unsafe { native::IMITATION.load(Ordering::Acquire).as_ref() }) else { return made };
    let pixels = assets.pixels.load(Ordering::Acquire);
    if !made.is_null() || pixels.is_null() || get_io().BackendFlags.0 & ImGuiBackendFlags::RendererHasTextures.0 == 0 {
        return made;
    }
    let bytes = imitation::ATLAS_WIDTH * imitation::ATLAS_HEIGHT * 4;
    // SAFETY: Forge's context and allocator are current; the pixels are `bytes` leaked by `settings::read_imitation`;
    // the texture is registered with this context and destroyed by `release` or its shutdown hook.
    unsafe {
        let texture = ImTextureData_ImTextureData();
        if texture.is_null() {
            return texture;
        }
        ImTextureData_Create(
            texture,
            ImTextureFormat::RGBA32,
            imitation::ATLAS_WIDTH as i32,
            imitation::ATLAS_HEIGHT as i32,
        );
        let to = ImTextureData_GetPixels(texture).cast::<u8>();
        if to.is_null() {
            ImTextureData_destroy(texture);
            return core::ptr::null_mut();
        }
        core::ptr::copy_nonoverlapping(pixels, to, bytes);
        if assets.pixels.compare_exchange(pixels, core::ptr::null_mut(), Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            drop(alloc::boxed::Box::from_raw(core::ptr::slice_from_raw_parts_mut(pixels, bytes)));
        }
        igRegisterUserTexture(texture);
        let hook = ImGuiContextHook {
            HookId: 0,
            Type: ImGuiContextHookType::Shutdown,
            Owner: 0,
            Callback: Some(texture_ended),
            UserData: texture.cast(),
        };
        ATLAS_HOOK.store(igAddContextHook(igGetCurrentContext(), &hook), Ordering::Relaxed);
        ATLAS_TEXTURE.store(texture, Ordering::Relaxed);
        texture
    }
}
/// Frames since the window closed. On closing the window gives back what it holds: the
/// icon texture (after `RELEASE_FRAMES`, so no frame still in flight samples it: Forge's backend frees a texture in
/// `WantDestroy` once `UnusedFrames` > 0, and ImGui counts those only for its own atlases). The CJK font stays for the
/// session: MHGU Recomp's `ImFontAtlas_RemoveFont` reads the font after ImGui frees it and crashes the game.
pub(super) static CLOSED_FRAMES: AtomicU32 = AtomicU32::new(0);
pub(super) const RELEASE_FRAMES: u32 = 3;
pub(super) fn release() {
    if CLOSED_FRAMES.load(Ordering::Relaxed) < RELEASE_FRAMES {
        CLOSED_FRAMES.fetch_add(1, Ordering::Relaxed);
        return;
    }
    let texture = ATLAS_TEXTURE.load(Ordering::Relaxed);
    // SAFETY: the texture is this context's (`this_context` forgets it otherwise), registered by `atlas_texture`.
    unsafe {
        if let Some(t) = texture.as_mut() {
            match t.Status {
                ImTextureStatus::Destroyed => {
                    igRemoveContextHook(igGetCurrentContext(), ATLAS_HOOK.load(Ordering::Relaxed));
                    igUnregisterUserTexture(texture);
                    ImTextureData_destroy(texture);
                    ATLAS_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
                }
                ImTextureStatus::WantDestroy => {}
                _ => {
                    ImTextureData_SetStatus(texture, ImTextureStatus::WantDestroy);
                    t.UnusedFrames = 1;
                }
            }
        }
    }
}
pub(super) unsafe extern "C" fn texture_ended(_context: *mut ImGuiContext, hook: *mut ImGuiContextHook) {
    // SAFETY: registration hands this texture to its context's shutdown exactly once.
    unsafe {
        let texture = (*hook).UserData.cast::<ImTextureData>();
        igUnregisterUserTexture(texture);
        ImTextureData_destroy(texture);
    }
}

pub(super) fn font(language: usize) -> *mut RawFont {
    let current = ImFont::current().raw();
    let Some(slot) = language.checked_sub(5).filter(|&i| i < CJK_FILES.len()) else { return current };
    if !TRIED[slot].swap(true, Ordering::Relaxed) {
        let path = alloc::ffi::CString::new(alloc::format!(
            "{}:/nativeNX/plugins/wishfinder/{}",
            forge::fs::romfs::mount_point(),
            CJK_FILES[slot]
        ))
        .unwrap();
        // SAFETY: the configuration uses Forge's ImGui allocator and is destroyed after the call; the atlas
        // owns the file data. NoLoadError makes a missing file return null instead of asserting.
        unsafe {
            let cfg = ImFontConfig_ImFontConfig();
            if !cfg.is_null() {
                (*cfg).FontDataOwnedByAtlas = true;
                (*cfg).Flags |= ImFontFlags::NoLoadError;
                if let Some(loaded) = ImFont::load_with(&path, 0.0, &*cfg, None) {
                    FONTS[slot].store(loaded.raw(), Ordering::Relaxed);
                }
                ImFontConfig_destroy(cfg);
            }
        }
        if FONTS[slot].load(Ordering::Relaxed).is_null() && !FONT_WARNED.swap(true, Ordering::Relaxed) {
            log::error!("WishFinder: {} missing; the welcome window uses Forge's font", CJK_FILES[slot]);
        }
    }
    let loaded = FONTS[slot].load(Ordering::Relaxed);
    if loaded.is_null() { current } else { loaded }
}
