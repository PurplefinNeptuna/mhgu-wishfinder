# `fakes_gui`: ImGui, the settings panel and the log; `trace` in fakes.py calls it.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace.
def fakes_gui(cpu,address,size,r,imported):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk
    global welcome_disk,old_cache,welcome_commits,locks
    if imported=='igTreePop':
        assert tree_balance==1
        tree_balance-=1
        ret(cpu)
        return True
    if imported=='igColorEdit3':
        if picker_value is not None and text(cpu,r[0])=='##wl-color0':
            rgb=picker_value
            cpu.mem_write(r[1],struct.pack('<3f',*((rgb>>shift&255)/255 for shift in (16,8,0))))
            ret(cpu,1)
            return True
        ret(cpu)
        return True
    if imported=='igCheckbox':
        if toggle_off is not None and text(cpu,r[0]).endswith('##wl-on%d'%toggle_off):
            u.mem_write(r[1],b'\0')
            ret(cpu,1)
            return True
        ret(cpu)
        return True
    # The panel's wishlist stick: never clicked here.
    if imported=='igRadioButton_Bool':
        ret(cpu)
        return True
    # The build overlay (soft-float ABI, as Forge is built: ImVec2 and float in core registers).
    if imported=='igGetMainViewport':
        u.mem_write(VIEWPORT,struct.pack('<II10f',0,0,0,0,1280,720,1,1,0,0,1280,720))
        ret(cpu,VIEWPORT)
        return True
    if imported=='igSetNextWindowPos':
        f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0]
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        drawn_windows.append(('pos',f(r[0]),f(r[1]),r[2],f(r[3]),struct.unpack('<f',cpu.mem_read(sp,4))[0]))
        ret(cpu)
        return True
    if imported=='igSetNextWindowBgAlpha':
        ret(cpu)
        return True
    if imported=='igBegin':
        drawn_windows.append(('begin',text(cpu,r[0]),r[2]))
        ret(cpu,1)
        return True
    if imported=='igEnd':
        drawn_windows.append(('end',))
        ret(cpu)
        return True
    if imported=='igProgressBar':
        f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0]
        drawn_windows.append(('bar',f(r[0]),f(r[1]),f(r[2])))
        ret(cpu)
        return True
    if imported=='igButton':
        label=text(cpu,r[0])
        hit=(label.startswith('Save & apply') and save_clicked) or (label.startswith('Reset')
                and reset_clicked) or (label.startswith('Remove') and remove_clicked)
        ret(cpu,int(hit))
        return True
    if imported=='igTextUnformatted':
        panel_text.append(bytes(cpu.mem_read(r[0],r[1]-r[0])).decode())
        ret(cpu)
        return True
    if imported in ['igPushID_Int','igPopID','igSameLine','igSeparator']:
        ret(cpu)
        return True
    if address==imports.get('nnosAllocateTlsSlot'):
        word(r[0],1)
        ret(cpu)
        return True
    # A wall clock that moves one second per update; Forge's frame delta is ignored.
    if imported=='nnosGetSystemTickFrequency':
        cpu.reg_write(arm.UC_ARM_REG_R1,0)
        ret(cpu,FREQUENCY)
        return True
    if imported=='nnosGetSystemTick':
        clock[0]+=advance[0]
        cpu.reg_write(arm.UC_ARM_REG_R1,clock[0]>>32)
        ret(cpu,clock[0]&0xffffffff)
        return True
    if address==imports.get('forge_log_getLevel'):
        ret(cpu,log_level)
        return True # Exercise both normal INFO and ERROR-only filters.
    if address==imports.get('forge_log'):
        startup_logs.append(text(cpu,r[2]))
        log_levels.append(r[0])
        ret(cpu)
        return True
    if address==imports.get('malloc'):
        ret(cpu,plugin_allocate(r[0]))
        return True
    if address==imports.get('free'):
        plugin_release(r[0])
        ret(cpu)
        return True
    if address==imports.get('realloc'):
        new=plugin_allocate(r[1])
        if r[0]:
            cpu.mem_write(new,bytes(cpu.mem_read(r[0],min(r[1],plugin_sizes[r[0]]))))
            plugin_release(r[0])
        ret(cpu,new)
        return True
    if address==imports.get('forge_patch_create'):
        # AAPCS returns this 20-byte struct through hidden r0; arguments shift.
        out,target,source,length=r
        assert length==8
        patch,original=plugin_allocate(8),plugin_allocate(8)
        cpu.mem_write(patch,bytes(cpu.mem_read(source,8)))
        cpu.mem_write(original,bytes(cpu.mem_read(target,8)))
        cpu.mem_write(out,struct.pack('<5I',target,8,patch,original,0))
        ret(cpu,out)
        return True
    if address in [imports.get('forge_patch_enable'),imports.get('forge_patch_disable'),
                   imports.get('forge_patch_destroy')]:
        target,length,patch,original,enabled=struct.unpack('<5I',cpu.mem_read(r[0],20))
        if address==imports.get('forge_patch_enable'):
            cpu.mem_write(target,bytes(cpu.mem_read(patch,length)))
            word(r[0]+16,1)
        elif enabled:
            cpu.mem_write(target,bytes(cpu.mem_read(original,length)))
            word(r[0]+16,0)
        ret(cpu)
        return True
    if address==imports.get('forge_hook_create'):
        # Matching 24-byte Hook uses hidden r0 too. Forge owns the continuation.
        out,target,detour,original_out=r
        hook_count+=1
        continuation=ENGINE+0x800+(hook_count-1)*16
        code=bytes(cpu.mem_read(target,8))+struct.pack('<II',0xe51ff004,target+8)
        if hook_count==fail_hook:
            code=b'\0'*4+code[4:]
        cpu.mem_write(continuation,code)
        word(original_out,continuation)
        continuations[continuation]=target-GAME
        cpu.mem_write(target,struct.pack('<II',0xe51ff004,detour))
        cpu.mem_write(out,struct.pack('<6I',target,detour,continuation,0,0,0))
        ret(cpu,out)
        return True
    return False
