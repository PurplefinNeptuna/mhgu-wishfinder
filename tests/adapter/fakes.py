# `trace`: the game functions, Forge imports and system calls the cases answer by hand.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
def trace(cpu,address,size,_):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk,welcome_disk,old_cache,welcome_commits,locks
    r=[cpu.reg_read(x)for x in REGS[:4]]
    # Purple-lib's table (`purplelib_on_register`): add_help and add_options copy the record; nothing else may be called.
    if address==PURPLE_LIB:help_records.append(bytes(cpu.mem_read(r[0],28)));ret(cpu,1);return
    if address==PURPLE_LIB+4:option_records.append(bytes(cpu.mem_read(r[0],40)));ret(cpu,1);return
    assert not PURPLE_LIB<address<PURPLE_LIB+0x40,('unexpected Purple-lib call',hex(address))
    if address==RETURN or (fitting and address==GAME+0xa423cc):cpu.emu_stop();return
    if fitting and address==GAME+0xa45b58:
        # Glyph measurement and final glyph scaling are supplied; execute
        # the real AutoScale flag dispatch and native clamped scale decision.
        fit_factors.append(struct.unpack('<f',struct.pack('<I',cpu.reg_read(arm.UC_ARM_REG_S0)))[0])
        ret(cpu);return
    if address==MODULE+names['mwc_svc_get_info']:
        assert r[1]==18;cpu.mem_write(r[0],struct.pack('<Q',0x0100770008dd8000));ret(cpu);return
    if address==MODULE+names['mwc_svc_flush']:ret(cpu);return
    # Run actual compiled settings/persistence code against narrow SDK and
    # ImGui doubles. AAPCS i64 offsets occupy r2/r3; buffer/count use stack.
    imported=import_by_address.get(address)
    if imported in ['nnosInitializeMutex','nnosLockMutex','nnosUnlockMutex','forge_nnosSignalLightEvent']:
        ret(cpu);return
    # The game's save mutex (sSavedata +0xe80): every write open and commit happens while it is held.
    if imported=='_ZN2nn2os12TryLockMutexEPNS0_9MutexTypeE':
        assert r[0]==SAVEDATA+0xe80 and locks==0;locks+=int(not game_saving[0]);ret(cpu,locks);return
    if imported=='_ZN2nn2os11UnlockMutexEPNS0_9MutexTypeE':assert r[0]==SAVEDATA+0xe80 and locks==1 and mounted==0;locks=0;ret(cpu);return
    if imported=='forge_fs_mountSaveData':
        if fs_ready and fs_fail!='mount':mounted+=1
        ret(cpu,int(fs_ready and fs_fail!='mount'));return
    if imported=='forge_fs_unmountSaveData':assert mounted>0;mounted-=1;ret(cpu);return
    if imported=='forge_singleton_getInstanceByName':
        name=text(cpu,r[0]);assert name in ['sEquipBox','sPlayer'],name
        ret(cpu,0 if not singletons else (EQUIP_BOX if name=='sEquipBox' else PLAYER));return
    if imported=='_ZN2nn2fs23ScopedAutoAbortDisablerC1Ev':word(r[0],0x123);contexts+=1;ret(cpu);return
    if imported=='_ZN2nn2fs25SetCurrentThreadFsContextEPKNS0_9FsContextE':assert r[0]==0x123;contexts-=1;ret(cpu);return
    if imported=='_ZN2nn2fs8OpenFileEPNS0_10FileHandleEPKci':
        path=text(cpu,r[1]);assert r[2]!=2 or locks,('write open without the save lock',path)
        if path=='savedata:/WishFinder/wishfinder_quests.bin':
            assert mounted>0
            if cache_disk is None:ret(cpu,0x202);return
            handle=next_handle;next_handle+=1;handles[handle]=('cache',r[2]);word(r[0],handle);ret(cpu);return
        if path=='savedata:/WishFinder/welcome.bin':
            assert mounted>0
            if welcome_disk is None:ret(cpu,0x202);return
            handle=next_handle;next_handle+=1;handles[handle]=('welcome',r[2]);word(r[0],handle);ret(cpu);return
        assert path!='app:/nativeNX/plugins/wishfinder/weaponPath.bin','nothing ships beside the NRO'
        if path.startswith('app:/nativeNX/'):
            rel=path[len('app:/nativeNX/'):]
            if rel not in files:ret(cpu,0x202);return
            assert r[2]==1;app_reads.append(rel);handle=next_handle;next_handle+=1;handles[handle]=('romfs',rel);word(r[0],handle);ret(cpu);return
        if path=='savedata:/wishfinder.ini':
            assert mounted>0 and r[2]==1
            if old_disk is None:ret(cpu,0x202);return
            handle=next_handle;next_handle+=1;handles[handle]=('old',1);word(r[0],handle);ret(cpu);return
        assert path=='savedata:/WishFinder/wishfinder.ini' and mounted>0
        if disk is None or fs_fail=='open':ret(cpu,0x202);return
        handle=next_handle;next_handle+=1;handles[handle]=r[2];word(r[0],handle);ret(cpu);return
    if imported=='_ZN2nn2fs9CloseFileENS0_10FileHandleE':assert r[0] in handles;del handles[r[0]];ret(cpu);return
    if imported=='_ZN2nn2fs11GetFileSizeEPxNS0_10FileHandleE':
        assert r[1] in handles
        if fs_fail=='size':ret(cpu,1);return
        cpu.mem_write(r[0],struct.pack('<q',len(payload(handles[r[1]]))));ret(cpu);return
    if imported=='_ZN2nn2fs15CreateDirectoryEPKc':
        assert text(cpu,r[0])=='savedata:/WishFinder' and mounted>0
        # 0x402 is the SDK's PathAlreadyExists.
        if 'WishFinder' in dirs:ret(cpu,0x402);return
        dirs.add('WishFinder');ret(cpu);return
    if imported=='_ZN2nn2fs10DeleteFileEPKc':
        path=text(cpu,r[0]);assert mounted>0 and not handles and path in ['savedata:/wishfinder.ini','savedata:/wishfinder_quests.bin'],path
        if path.endswith('.ini') and old_disk is not None:old_disk=None;ret(cpu);return
        if path.endswith('.bin') and old_cache:old_cache=False;ret(cpu);return
        ret(cpu,0x202);return
    if imported=='_ZN2nn2fs10CreateFileEPKcx':
        # A file in the folder needs the folder first.
        if 'WishFinder' not in dirs:ret(cpu,0x202);return
        if text(cpu,r[0])=='savedata:/WishFinder/wishfinder_quests.bin':
            assert mounted>0
            if cache_disk is not None:ret(cpu,1);return
            cache_disk=b'';ret(cpu);return
        if text(cpu,r[0])=='savedata:/WishFinder/welcome.bin':
            assert mounted>0
            if welcome_disk is not None:ret(cpu,1);return
            welcome_disk=b'';ret(cpu);return
        if disk is not None or fs_fail=='create':ret(cpu,1);return
        disk=b'';ret(cpu);return
    if imported=='_ZN2nn2fs11SetFileSizeENS0_10FileHandleEx':
        assert r[0] in handles and r[3]==0
        if isinstance(handles[r[0]],tuple):
            if handles[r[0]]==('welcome',2):welcome_disk=(welcome_disk+bytes(r[2]))[:r[2]];ret(cpu);return
            assert handles[r[0]]==('cache',2);cache_disk=(cache_disk+bytes(r[2]))[:r[2]];ret(cpu);return
        if fs_fail=='resize':ret(cpu,1);return
        disk=(disk+bytes(r[2]))[:r[2]];ret(cpu);return
    if imported in ['_ZN2nn2fs8ReadFileENS0_10FileHandleExPvj','_ZN2nn2fs9WriteFileENS0_10FileHandleExPKvjRKNS0_11WriteOptionE']:
        # The i64 offset is r2/r3 (AAPCS); the buffer and length are on the stack.
        assert r[0] in handles;offset=r[2]|r[3]<<32;sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        buffer,length=struct.unpack('<2I',cpu.mem_read(sp,8))
        if 'ReadFile' in imported:
            if fs_fail=='read' and not isinstance(handles[r[0]],tuple):ret(cpu,1);return
            whole=payload(handles[r[0]]);assert offset+length<=len(whole),('read past the end',handles[r[0]],offset,length)
            content=whole[offset:offset+length]
            if fs_fail=='verify' and not isinstance(handles[r[0]],tuple):content=b'!'+content[1:]
            cpu.mem_write(buffer,content);ret(cpu);return
        assert offset==0 and read(read(sp+8))==1
        if isinstance(handles[r[0]],tuple):
            if handles[r[0]]==('welcome',2):welcome_disk=bytes(cpu.mem_read(buffer,length));last_write='welcome';ret(cpu);return
            assert handles[r[0]]==('cache',2);cache_disk=bytes(cpu.mem_read(buffer,length));last_write='cache';ret(cpu);return
        if fs_fail=='write':ret(cpu,1);return
        disk=bytes(cpu.mem_read(buffer,length));last_write='ini';ret(cpu);return
    if imported=='_ZN2nn2fs9FlushFileENS0_10FileHandleE':ret(cpu,int(fs_fail=='flush' and not isinstance(handles.get(r[0]),tuple)));return
    if imported=='_ZN2nn2fs14CommitSaveDataEPKc':
        assert not handles and text(cpu,r[0])=='savedata' and locks,'commit without the save lock'
        if last_write=='cache':cache_commits+=1;last_write=None;ret(cpu);return
        if last_write=='welcome':welcome_commits+=1;last_write=None;ret(cpu);return
        commits+=1;last_write=None;ret(cpu,int(fs_fail=='commit'));return
    if imported=='_ZN2nn2fs13OpenDirectoryEPNS0_15DirectoryHandleEPKci':
        path=text(cpu,r[1]);assert path.startswith('app:/nativeNX/') and r[2]==2,(path,r[2])
        rel=path[len('app:/nativeNX/'):]
        if table_ok is None:ret(cpu,0x202);return
        # Reversed, so only a sorted fingerprint matches the saved one.
        listing=sorted(((k.rsplit('/',1)[1],len(v)) for k,v in files.items() if k.rsplit('/',1)[0]==rel),reverse=True)
        handle=next_handle;next_handle+=1;directories[handle]=listing;word(r[0],handle);ret(cpu);return
    if imported=='_ZN2nn2fs13ReadDirectoryEPxPNS0_14DirectoryEntryENS0_15DirectoryHandleEx':
        # (s64* count, entries, handle in r2, s64 max on the stack: r3 is skipped for the pair).
        assert r[2] in directories;sp=cpu.reg_read(arm.UC_ARM_REG_SP);most=struct.unpack('<q',cpu.mem_read(sp,8))[0]
        assert r[1]%8==0,'entries must be 8-aligned'
        batch,directories[r[2]]=directories[r[2]][:most],directories[r[2]][most:]
        for i,(name,size) in enumerate(batch):
            entry=bytearray(0x310);entry[:len(name)]=name.encode();entry[0x304]=1;entry[0x308:0x310]=struct.pack('<q',size)
            cpu.mem_write(r[1]+i*0x310,bytes(entry))
        cpu.mem_write(r[0],struct.pack('<q',len(batch)));ret(cpu);return
    if imported=='_ZN2nn2fs14CloseDirectoryENS0_15DirectoryHandleE':assert r[0] in directories;del directories[r[0]];ret(cpu);return
    if imported=='_ZN2nn2fs16GetFreeSpaceSizeEPxPKc':
        assert text(cpu,r[1])=='savedata:/' and mounted>0;cpu.mem_write(r[0],struct.pack('<q',free_space));ret(cpu);return
    # The SDK's zlib stream calls, over Python's zlib: z_stream is next_in, avail_in, total_in, next_out,
    # avail_out, total_out, then eight words the plugin sets and zlib owns.
    if imported=='nnutilZlib_inflateInit_':
        assert text(cpu,r[1])=='1.2.8' and r[2]==56;streams[r[0]]=zlib.decompressobj();ret(cpu,0);return
    if imported=='nnutilZlib_inflate':
        d=streams[r[0]];nin,ain,tin,nout,aout,tout=struct.unpack('<6I',cpu.mem_read(r[0],24))
        try:out=d.decompress(bytes(cpu.mem_read(nin,ain)) if ain else b'',aout)
        except zlib.error:ret(cpu,0xfffffffd);return
        used=ain-len(d.unconsumed_tail) if not d.eof else ain-len(d.unused_data)
        cpu.mem_write(nout,out);cpu.mem_write(r[0],struct.pack('<6I',nin+used,ain-used,tin+used,nout+len(out),aout-len(out),tout+len(out)))
        ret(cpu,1 if d.eof else 0);return
    if imported=='nnutilZlib_inflateEnd':streams.pop(r[0]);ret(cpu,0);return
    if imported=='_ZN2nn4util14DecompressZlibEPvjPKvjS1_j':
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);work,work_len=struct.unpack('<2I',cpu.mem_read(sp,8))
        assert work and work_len==0x10000,(hex(work),work_len)
        try:out=zlib.decompress(bytes(cpu.mem_read(r[2],r[3])))
        except zlib.error:ret(cpu,0);return
        if len(out)!=r[1]:ret(cpu,0);return
        cpu.mem_write(r[0],out);ret(cpu,1);return
    if imported in ['igSetCurrentContext','igSetAllocatorFunctions']:ret(cpu);return
    if imported=='forge_fs_fileExists':
        path=text(cpu,r[0])
        assert path in ['app:/nativeNX/plugins/my_weapon_tree.nro','app:/nativeNX/plugins/katsmithy.nro','app:/nativeNX/plugins/free_transmog.nro']
        ret(cpu,int(mwt if 'my_weapon_tree' in path else kat if 'katsmithy' in path else transmog));return
    if imported=='igTreeNode_Str':
        assert text(cpu,r[0])=='WishFinder###wishfinder'
        tree_balance+=int(panel_open);ret(cpu,int(panel_open));return
    if imported=='igTreePop':assert tree_balance==1;tree_balance-=1;ret(cpu);return
    if imported=='igColorEdit3':
        if picker_value is not None and text(cpu,r[0])=='##wl-color0':
            rgb=picker_value;cpu.mem_write(r[1],struct.pack('<3f',*((rgb>>shift&255)/255 for shift in (16,8,0))));ret(cpu,1);return
        ret(cpu);return
    if imported=='igCheckbox':
        if toggle_off is not None and text(cpu,r[0]).endswith('##wl-on%d'%toggle_off):u.mem_write(r[1],b'\0');ret(cpu,1);return
        ret(cpu);return
    # The build overlay (soft-float ABI, as Forge is built: ImVec2 and float in core registers).
    if imported=='igGetMainViewport':
        u.mem_write(VIEWPORT,struct.pack('<II10f',0,0,0,0,1280,720,1,1,0,0,1280,720));ret(cpu,VIEWPORT);return
    if imported=='igSetNextWindowPos':
        f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0];sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        drawn_windows.append(('pos',f(r[0]),f(r[1]),r[2],f(r[3]),struct.unpack('<f',cpu.mem_read(sp,4))[0]));ret(cpu);return
    if imported=='igSetNextWindowBgAlpha':ret(cpu);return
    if imported=='igBegin':drawn_windows.append(('begin',text(cpu,r[0]),r[2]));ret(cpu,1);return
    if imported=='igEnd':drawn_windows.append(('end',));ret(cpu);return
    if imported=='igProgressBar':
        f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0]
        drawn_windows.append(('bar',f(r[0]),f(r[1]),f(r[2])));ret(cpu);return
    if imported=='igButton':
        label=text(cpu,r[0])
        hit=(label.startswith('Save & apply') and save_clicked) or (label.startswith('Reset') and reset_clicked) or (label.startswith('Remove') and remove_clicked)
        ret(cpu,int(hit));return
    if imported=='igTextUnformatted':panel_text.append(bytes(cpu.mem_read(r[0],r[1]-r[0])).decode());ret(cpu);return
    if imported in ['igPushID_Int','igPopID','igSameLine','igSeparator']:ret(cpu);return
    if address==imports.get('nnosAllocateTlsSlot'):word(r[0],1);ret(cpu);return
    # A wall clock that moves one second per update; Forge's frame delta is ignored.
    if imported=='nnosGetSystemTickFrequency':cpu.reg_write(arm.UC_ARM_REG_R1,0);ret(cpu,FREQUENCY);return
    if imported=='nnosGetSystemTick':
        clock[0]+=advance[0];cpu.reg_write(arm.UC_ARM_REG_R1,clock[0]>>32);ret(cpu,clock[0]&0xffffffff);return
    if address==imports.get('forge_log_getLevel'):ret(cpu,log_level);return # Exercise both normal INFO and ERROR-only filters.
    if address==imports.get('forge_log'):startup_logs.append(text(cpu,r[2]));log_levels.append(r[0]);ret(cpu);return
    if address==imports.get('malloc'):ret(cpu,plugin_allocate(r[0]));return
    if address==imports.get('free'):ret(cpu);return
    if address==imports.get('realloc'):
        new=plugin_allocate(r[1])
        if r[0]:cpu.mem_write(new,bytes(cpu.mem_read(r[0],r[1])))
        ret(cpu,new);return
    if address==imports.get('forge_patch_create'):
        # AAPCS returns this 20-byte struct through hidden r0; arguments shift.
        out,target,source,length=r;assert length==8
        patch,original=plugin_allocate(8),plugin_allocate(8)
        cpu.mem_write(patch,bytes(cpu.mem_read(source,8)));cpu.mem_write(original,bytes(cpu.mem_read(target,8)))
        cpu.mem_write(out,struct.pack('<5I',target,8,patch,original,0));ret(cpu,out);return
    if address in [imports.get('forge_patch_enable'),imports.get('forge_patch_disable'),imports.get('forge_patch_destroy')]:
        target,length,patch,original,enabled=struct.unpack('<5I',cpu.mem_read(r[0],20))
        if address==imports.get('forge_patch_enable'):
            cpu.mem_write(target,bytes(cpu.mem_read(patch,length)));word(r[0]+16,1)
        elif enabled:
            cpu.mem_write(target,bytes(cpu.mem_read(original,length)));word(r[0]+16,0)
        ret(cpu);return
    if address==imports.get('forge_hook_create'):
        # Matching 24-byte Hook uses hidden r0 too. Forge owns the continuation.
        out,target,detour,original_out=r;hook_count+=1
        continuation=ENGINE+0x800+(hook_count-1)*16
        code=bytes(cpu.mem_read(target,8))+struct.pack('<II',0xe51ff004,target+8)
        if hook_count==fail_hook:code=b'\0'*4+code[4:]
        cpu.mem_write(continuation,code);word(original_out,continuation);continuations[continuation]=target-GAME
        cpu.mem_write(target,struct.pack('<II',0xe51ff004,detour))
        cpu.mem_write(out,struct.pack('<6I',target,detour,continuation,0,0,0));ret(cpu,out);return
    site=continuations.get(address)
    if site in (0x7918d8,0x6793d0):
        # The fill copies one default over all seven entries, then writes its rows.
        rows=read(r[0]+0xb0)
        for i in range(7):word(rows+i*8,0);word(rows+i*8+4,DATA+0x2fe000)
        if read(r[0]+0x4c)==5:
            for i in range(menu_rows[0]):word(rows+i*8,1);word(rows+i*8+4,DATA+0x2fe100+i*16)
        calls.append('notes-fill');ret(cpu);return
    if site in (0x792490,0x6786d0):
        # 0x670098(menu, rows, 1) stores the cursor's row count at +0xfc+0x14.
        if r[1]==5:half(r[0]+0xfc+0x14,menu_rows[0])
        calls.append('notes-count');ret(cpu,int(r[1]==5));return
    if site in (0x790414,0x677ee0):calls.append('notes-game-page');ret(cpu,0);return
    if site==0x5bb5ac:calls.append('pouch-drawn');ret(cpu);return
    if site in (0x54d674,0x780bc4):calls.append(('detail-original',site,tuple(r[:3] if site==0x54d674 else r[:2])));ret(cpu);return
    if site==0x614b14:calls.append(('info-original',r[0]));ret(cpu);return
    if site==0x19b7fc:calls.append(('pouch-original',tuple(r[:4])));ret(cpu,1);return
    if site==0x4ef090:calls.append(('sound-original',site,tuple(r[:4])));ret(cpu);return
    # Quest Info: the accepted quest in town, and the page cursor's page getter (vtable +0x24).
    if address==GAME+0x3bd96c:ret(cpu,info_quest[0]);return
    if address==GAME+0x10e8:ret(cpu,info_page[0]);return
    # Quest pages: rQuestData::getData (its data 0x100 on), the page 2 fill, the detail's text setter, two
    # vtable stubs (show, hide) and the board's posted-quest lookups.
    if address==GAME+0x39b848:assert r[1]==0;ret(cpu,r[0]+0x100);return
    if address==GAME+0x613954:page_fills.append(tuple(r));ret(cpu);return
    if address==GAME+0x56fc28:page_texts[(r[0],r[1])]=text(cpu,r[2]);ret(cpu);return
    if address in (GAME+0x10e0,GAME+0x10e4):page_fills.append(('show' if address==GAME+0x10e0 else 'hide',r[0]));ret(cpu);return
    if address==GAME+0x3be79c:ret(cpu,board_posted[0]);return
    if address==GAME+0x3bf718:ret(cpu,board_quest[0]);return
    if address==GAME+0x3b9fd4:assert r[1]==board_quest[0];ret(cpu,board_data[0]);return
    if address==GAME+0x523da4:ret(cpu,0);return
    if site==0x66fd7c:calls.append('notes-game-help');ret(cpu);return
    if site in (0x79119c,0x6783bc):calls.append('notes-game-close');ret(cpu);return
    # The Item Pouch screen's game side, as the page drives it.
    if address==GAME+0x1869ec:assert r[0]==MENU+0x220;calls.append('pouch-open');ret(cpu);return
    if address==GAME+0x188bec:assert r[0]==MENU+0x220;calls.append('pouch-close');ret(cpu);return
    if address==GAME+0x65cb3c and r[0]==SMITHY and r[1] in (5,6):ret(cpu,SMITHY_PANELS+0x100*(r[1]-5));return
    if address==GAME+0x57e65c:arrows.append(((r[0]-SMITHY_PANELS)//0x100+5,r[1]));ret(cpu);return
    if address==GAME+0xdae68:ret(cpu,0 if r[0] in (7,20) else 255);return
    # The kinsect window on the smithy page: a copy of the source glaive (the box slot 0x143894 last named), its
    # kinsect getter and setters on the copy's +0x10 (ID) and +0x11 (level from 0), the window's equipment set
    # (+0x20f0) rebuilt around it, and the draw of panel 5 with the kinsect flags.
    if address==GAME+0xdaba4:kinsect_copy[0]=r[0];u.mem_write(r[0],bytes(44));ret(cpu);return
    if address==GAME+0xdadf0 and r[0]==kinsect_copy[0]:
        assert r[1]==UPGRADE_RECORD;u.mem_write(r[0],bytes(u.mem_read(UPGRADE_RECORD_OF[0],44)));ret(cpu);return
    if address==GAME+0xdcb8c and r[0]==kinsect_copy[0]:ret(cpu,u.mem_read(r[0]+0x10,1)[0]);return
    if address in (GAME+0xdcba8,GAME+0xdcbd8) and r[0]==kinsect_copy[0]:
        u.mem_write(r[0]+(0x10 if address==GAME+0xdcba8 else 0x11),bytes([r[1]&255]));ret(cpu);return
    if address in (GAME+0xddd48,GAME+0xdad24) and r[0]==kinsect_copy[0]:kinsect_window.append(hex(address-GAME));ret(cpu);return
    if address in (GAME+0x26e43c,GAME+0x26e600,GAME+0x26fd98,GAME+0x26e580,GAME+0x26fc24) and r[0]==SMITHY+0x20f0:
        kinsect_window.append(hex(address-GAME));ret(cpu);return
    if address==GAME+0x26e964 and r[0]==SMITHY+0x20f0:
        assert (r[1],r[2],r[3])==(kinsect_copy[0],0xffff,0);kinsect_window.append(('worn',tuple(u.mem_read(r[1]+0x10,2))));ret(cpu);return
    if address==GAME+0x57e698:assert r[0]==SMITHY_PANELS;kinsect_window.append('cleared');ret(cpu);return
    if address==GAME+0x57f468:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);rest=struct.unpack('<4I',cpu.mem_read(sp,16))
        kinsect_window.append(('drawn',r[0]-SMITHY_PANELS,r[1]-(SMITHY+0x20f0),r[2],r[3]-SMITHY)+rest);ret(cpu);return
    if address==GAME+0x57edac:
        # The page count for the gear entry the list reads: slot 0 of the player's gear (0x277454, 0xdf814).
        assert (r[0],r[1],r[2])==(GEAR+124+4+20,0,0x8048),(hex(r[0]),r[1],hex(r[2]));ret(cpu,2);return
    if address==GAME+0x65cb3c:ret(cpu,POUCH_OBJECT if (r[0],r[1])==(MENU,4) else GUIDE if (r[0],r[1])==(GUIDE_MANAGER,5) else 0);return
    if address==GAME+0x55d2b4:assert (r[0],r[1])==(GUIDE_MANAGER,0);ret(cpu,GUIDE_MANAGER);return
    if address==GAME+0x6439ec:assert r[0]==GUIDE and r[3]==1;relaid.append((r[1],r[2]));ret(cpu);return
    if address==GAME+0x65f858:ret(cpu,swapped[0]);return
    if address in(GAME+0x65dce4,GAME+0x65dd24):
        # The popup group: begin opens one, end closes it as (first line, line count).
        if address==GAME+0x65dce4:assert not groups or type(groups[-1])is tuple,'groups nest';groups.append(len(popups))
        else:groups[-1]=(groups[-1],len(popups)-groups[-1])
        ret(cpu,0);return
    if address==GAME+0x65ddc4:
        # The popup's type-2 request: refused (-1) while popup_refuse counts down, as while the game loads.
        if popup_refuse[0]:popup_refuse[0]-=1;ret(cpu,0xffffffff);return
        popups.append((r[0],r[1],text(cpu,r[2]),r[3]));ret(cpu,len(popups));return
    if address==GAME+0x545a04:
        # The pouch screen's GUI node positions: node 0 and node 39, four floats each.
        # Nodes 6, 7, 25 and 49 are the side menu's (pane_at): the answer is the pane's +0x90.
        if r[1] in MENU_PANES:assert r[0]==POUCH_GUI;ret(cpu,pane_at(r[1])+0x90);return
        assert r[0]==POUCH_GUI and r[1] in (0,39);ret(cpu,POUCH_GUI+0x100+(16 if r[1] else 0));return
    if address==GAME+0x5ba2b8:assert r[0]==DESC_WINDOW;placed.append(struct.unpack('<4f',cpu.mem_read(r[1],16)));ret(cpu);return
    if address==GAME+0x56e808:pouch_texts[(r[0],r[1],r[2])]=text(cpu,r[3]);ret(cpu);return
    if address==GAME+0x56e6fc:pouch_colours[(r[0],r[1],r[2])]=r[3];ret(cpu);return
    if address==GAME+0x560e90:ret(cpu,0x7000+r[1]);return
    if address==GAME+0x5bc490:assert r[0]==POUCH_OBJECT;calls.append('pouch-no-confirm');ret(cpu);return
    if address==GAME+0x5bc304:assert (r[0],r[1])==(POUCH_OBJECT,0);calls.append('pouch-no-delivery');ret(cpu);return
    if address==GAME+0x65e794:guides.append((r[0],r[1]));ret(cpu);return
    if address==GAME+0x56ea08 and r[1] in (5,16):list_panes.append((r[0],r[1],r[2],text(cpu,r[3])));ret(cpu);return
    if address==GAME+0x56e528:list_panes.append((r[0],r[1],r[2]));ret(cpu);return
    if address==GAME+0x54ecc0 and r[0]==SMITHY+0x1f88:screen.append(('cursor-reset',r[0]-SMITHY,r[1]));ret(cpu);return
    if address==GAME+0x56e530:icons[(r[0],r[1],r[2],'shown')]=r[3];ret(cpu);return
    if address==GAME+0x56ea38:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert struct.unpack('<2I',cpu.mem_read(sp,8))==(0,1) and r[2] in (1,2)
        icons[(r[0],r[1])]=struct.unpack('<HH',cpu.mem_read(r[3]+4,4));ret(cpu);return
    if address==GAME+0x65e5bc and r[0]==0x14 and (r[1],r[2],r[3])==(0,1,14):
        # A Yes/No with WishFinder's own text: group 0 file 1 (CommonMsg) message 14 is %s, the text its one argument.
        # Group 1 is the smithy's messages, where file 1 message 14 is "HR 3+".
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);choice,count,line=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert count==1;crafting.append(('ask',choice,text(cpu,line)));ret(cpu);return
    if address==GAME+0x65e5bc and r[0]==0x14:
        # The list's Yes/No in the help window: (0x14, 1, 14, message, choice, priced, price).
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);choice,priced,price=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert (r[1],r[2])==(1,0xe);crafting.append(('dialog',r[3],choice,priced,price));ret(cpu);return
    if address==GAME+0x65e5bc and (r[0],r[1],r[2])==(4,1,14):
        # The game's own help line from table 14.
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert struct.unpack('<2I',cpu.mem_read(sp,8))==(0,0);help_lines.append(('game',r[3]));ret(cpu);return
    if address==GAME+0x65e5bc:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);e,va,line=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert (r[0],r[1],r[2],r[3],e,va)==(4,0,1,14,0,1);help_lines.append(text(cpu,line));ret(cpu);return
    # The Forge list's record walk, scoring and row fill, for the page's game-built row: one record.
    if address==GAME+0x6f9658:assert r[0]==SMITHY;ret(cpu,CRAFT_RECORD if (r[1],r[2])==(7,0) else 0);return
    if address==GAME+0x10b0:assert r[0]==CRAFT_RECORD;ret(cpu,59 if r[1]==0 else 0);return
    if address==GAME+0x6f9798:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);flag,level=struct.unpack('<2I',cpu.mem_read(sp,8))
        assert (r[0],r[1],r[2],r[3],flag,level)==(SMITHY,CRAFT_RECORD,0,0,0,1),(r[:4],flag,level);ret(cpu,0);return
    if address==GAME+0x6f53e4:
        assert (r[0],r[1],r[2])==(SMITHY,0,0) and struct.unpack('<HBBH',cpu.mem_read(SMITHY+0xcc,6))==(0,0,0,1)
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        row=struct.pack('<HHHHB7xI',0,59,0,0,1,1400)+b''.join(struct.pack('<HBB',i,c,0) for i,c in ((1300,5),(1303,2),(537,5),(375,1)))
        cpu.mem_write(SMITHY+0x28d4,row);crafting.append('fill');ret(cpu);return
    if address==GAME+0x6fcabc:assert (r[0],r[1],r[2])==(SMITHY,7,59);ret(cpu,1);return
    # The decoration list's recipe walk, unlock check, scoring and row fill, over the recipes the two-recipe case
    # lays out (recipe virtual +0x1c count, +0x20 item, +0x24 count of material k).
    if address==GAME+0x4c0e60:
        table=r[0];ret(cpu,read(table+0x6c)+r[1]*20 if r[1]<read(table+0x64) else 0);return
    if address==GAME+0x10c0:ret(cpu,2);return
    if address==GAME+0x10c4:ret(cpu,(341,396)[r[1]]);return
    if address==GAME+0x10c8:ret(cpu,(1,2)[r[1]]);return
    if address==GAME+0x19443c:assert r[0]==ITEMS;ret(cpu,0 if r[1] in unseen else 1);return
    if address==GAME+0x6fad14:
        assert struct.unpack('<HBB',cpu.mem_read(SMITHY+0xcc,4))[1:]==(0,255) and read(SMITHY+0x62)&0xffff==1 and read(SMITHY+0x3c)&255==1
        cpu.mem_write(SMITHY+0xcf,bytes([deco_status[0]]));ret(cpu,1);return
    if address==GAME+0x6fdb84:
        assert (r[0],r[1],r[2])==(SMITHY,0,0);recipe=struct.unpack('<H',cpu.mem_read(SMITHY+0xcc,2))[0]
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        row=struct.pack('<HHH10xI',read(SMITHY+0xcf)&255,2825,recipe,400)+struct.pack('<HBBHBB',341,1,0,396,2,0)
        cpu.mem_write(SMITHY+0x28d4,row);crafting.append(('decoration-fill',recipe));ret(cpu);return
    if address==GAME+0x6f8a08:assert r[0]==SMITHY;screen.append('decoration-records');ret(cpu);return
    # The list's Yes/No input: A answers Yes, B back.
    if address==GAME+0x54fd94:assert r[0]==SMITHY+0x43;ret(cpu,1 if r[1]&0x2000 else 2 if r[1]&0x4000 else 0);return
    if address==GAME+0x6fd690:assert r[0]==SMITHY;ret(cpu,1);return
    if address==GAME+0x6fb224:assert r[0]==SMITHY;crafting.append(('craft',read(SMITHY+0x44)&255,read(SMITHY+0x84)));ret(cpu);return
    # The value-material picker: its candidate fill (two candidates, {item, count}), the list draws, a pick of the
    # amount at +0x3202 of the candidate under the row cursor (value of one at +0x3208), and taking the last back.
    if address==GAME+0x6fcbcc:
        assert r[0]==SMITHY and read(SMITHY+0x84)==read(SMITHY+0x8c)==0;word(SMITHY+0x88,len(PICKER_CANDIDATES))
        for i,(item,count) in enumerate(PICKER_CANDIDATES):cpu.mem_write(SMITHY+0x2ad4+i*4,struct.pack('<Hh',item,count))
        crafting.append('pick-fill');ret(cpu);return
    if address in (GAME+0x6fb8e4,GAME+0x6fcea8):assert r[0]==SMITHY;screen.append(('pick-draw' if address==GAME+0x6fb8e4 else 'pick-page',r[1]));ret(cpu);return
    if address==GAME+0x6f8e48:assert r[0]==SMITHY;screen.append(('pick-detail',read(SMITHY+4)&0xffff));ret(cpu);return
    if address==GAME+0x6fcfe4:assert r[0]==SMITHY;screen.append('pick-side');ret(cpu);return
    if address==GAME+0x6fd448:
        picks=read(SMITHY+0x84);amount=read(SMITHY+0x3202)&0xffff;item=read(SMITHY+0x2ad4+(read(SMITHY+0x1ff4+0xd)&255)*4)&0xffff
        cpu.mem_write(SMITHY+0x2a54+picks*4,struct.pack('<Hh',item,amount));word(SMITHY+0x84,picks+1)
        word(SMITHY+0x8c,read(SMITHY+0x8c)+amount*read(SMITHY+0x3208));crafting.append(('pick',item,amount));ret(cpu);return
    if address==GAME+0x6fb720:
        picks=read(SMITHY+0x84);assert picks;item,amount=struct.unpack('<Hh',cpu.mem_read(SMITHY+0x2a54+(picks-1)*4,4))
        word(SMITHY+0x84,picks-1);word(SMITHY+0x8c,read(SMITHY+0x8c)-amount*read(SMITHY+0x3208));crafting.append('unpick');ret(cpu);return
    # The amount input: A takes the most it offers (r1), B goes back.
    if address==GAME+0x54fa74:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert r[0]==SMITHY+0x3202 and struct.unpack('<I',cpu.mem_read(sp,4))[0]==SMITHY+0x320c
        if r[2]&0x2000:cpu.mem_write(r[0],struct.pack('<H',r[1]))
        ret(cpu,1 if r[2]&0x2000 else 2 if r[2]&0x4000 else 0);return
    if address==GAME+0x54fbb0:assert (r[0],r[2],r[3])==(SMITHY+0x43,0x80,0x20);ret(cpu,1 if r[1]&0x2000 else 2 if r[1]&0x4000 else 0);return
    if address==GAME+0x142a38:assert r[1]==0;ret(cpu,box_room[0]);return
    if address==GAME+0x5ba1b4:assert r[0]==DESC_WINDOW and r[2]==2;described.append(r[1]);cpu.mem_write(r[0]+0x50,struct.pack('<H',r[1]));cpu.mem_write(r[0]+0x52,b'\1');ret(cpu);return
    if address==GAME+0x1f80:u.mem_write(DESC_WINDOW+0x18,b'\1');described.append('show');ret(cpu);return
    if address==GAME+0x1f84:u.mem_write(DESC_WINDOW+0x18,b'\0');described.append('hide');ret(cpu);return
    if address==GAME+0x65f8c4:ret(cpu,0x100);return
    if address==GAME+0x65f914:ret(cpu,0x200);return
    if address==GAME+0x54ee98:
        # The game's cursor, rows mode 1 and pages mode 3: up/down wrap on the page, left/right turn it.
        c,bits=r[0],r[1];row=read(c+0xd)&255;per=read(c+0xe)&255;page,pages=struct.unpack('<2H',u.mem_read(c+0x10,4))
        if bits&0x40:row=(row+1)%per
        if bits&0x10:row=(row-1)%per
        if bits&0x20:page=(page+1)%pages
        if bits&0x80:page=(page-1)%pages
        if c==SMITHY+0x1f88:
            # The detail panel's page cursor: 0x400 stands for L or R here; it answers what it turned.
            if bits&0x400:panel_pages.append(1)
            ret(cpu,bits&0x400);return
        u.mem_write(c+0xd,bytes([row]));u.mem_write(c+0x10,struct.pack('<H',page));ret(cpu,bits&0xf0);return
    if address==MODULE+names['mwc_svc_query']:
        # The process as the plugin sees it: Forge's stubs (ENGINE) and the game's image and data (GAME) mapped
        # RWX, everything else unmapped, each gap reported up to the next mapping as the kernel does, so a walk
        # over the address space (`memory::code_mappings`) moves on.
        # The u64 address is r2/r3 (AAPCS).
        query=r[2]|r[3]<<32
        mapped=[(ENGINE,4096),(GAME,GAME_BYTES)]
        hit=next(((b,n) for b,n in mapped if b<=query<b+n),None)
        if hit:region,size,perm=hit[0],hit[1],7
        else:
            region=max([b+n for b,n in mapped if b+n<=query],default=0)
            size=min([b for b,_ in mapped if b>query],default=1<<32)-region;perm=0
        cpu.mem_write(r[0],struct.pack('<QQ6I',region,size,0,0,perm,0,0,0));word(r[1],0);ret(cpu);return
    if address==imports.get('forge_mem_getMainTextAddr'):ret(cpu,GAME);return
    if site==0x616cb0:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert r+list(struct.unpack('<3I',cpu.mem_read(sp,12)))==[UI,0,2,0,0,0,ROWS]
        calls.append('row-original');ret(cpu);return
    if site==0x6f1ae8:assert r[0]==SMITHY;calls.append('smithy-original');ret(cpu);return
    if site==0x6fbcfc:assert r[0]==SMITHY;calls.append('equipment-original');ret(cpu);return
    if site==0x6fdf14:assert r[0]==SMITHY;calls.append('decoration-original');ret(cpu);return
    if site==0x58b908:calls.append('list-original');ret(cpu);return
    if site==0x70301c:
        # The game's upgrade writes the new record, then calls the pay step (0x7035d0) on the smithy.
        assert r[0]==SMITHY;calls.append('upgrade-original');crafting.append(('upgrade-mode',read(SMITHY+0x4a)&255,read(SMITHY+0x5c)&0xffff))
        if upgrade_to:cpu.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',*upgrade_to.pop()))
        cpu.reg_write(arm.UC_ARM_REG_PC,MODULE+names['wl_equipment_done']);return
    # The Upgrade Equipment screen's pieces the page drives: the target rows of the record under the box cursor, the
    # worn check, the confirm's choice helper, the weapon registration and the re-equip.
    if address==GAME+0x6ffd40:
        assert (r[0],r[1],r[2])==(SMITHY,0,0);c=SMITHY+0x20bc;col,row,cols,rows=struct.unpack('<4B',cpu.mem_read(c,4))
        index=(struct.unpack('<H',cpu.mem_read(c+4,2))[0]*cols*rows+((cols*row+col)&255))&0xffff
        crafting.append(('upgrade-rows',index,read(SMITHY+0x5c)&0xffff,read(SMITHY+0x5e)&0xffff));cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        # As 0x700024: without the source's analysis (+0x2e20 bit 0) no target is built.
        targets=UPGRADE_TARGETS if read(SMITHY+0x2e20)&1 else []
        for i,(number,level,price) in enumerate(targets):
            cpu.mem_write(SMITHY+0x28d4+i*0x30,struct.pack('<HH5xB2xB3xI',0,number,level,1,price)+struct.pack('<HBB',862,2,0))
        half(SMITHY+0x64,len(targets));ret(cpu);return
    # The selection's analysis of a source copy: the flags at +0x2e20 (bit 0 a next level) and its number at +0x5e.
    if address==GAME+0x70a5fc:
        assert r[0]==SMITHY and r[1]==UPGRADE_RECORD;word(SMITHY+0x2e20,1);half(SMITHY+0x5e,read(UPGRADE_RECORD+6)&0xffff)
        half(SMITHY+0x60,read(UPGRADE_RECORD+4)>>5&31)
        crafting.append('source-analysed');ret(cpu);return
    # The kinsect level-up rows: one, the glaive's own kinsect one level up, in kinsect mode after the analysis.
    if address==GAME+0x70181c:
        assert (r[0],r[1],r[2])==(SMITHY,0,0) and read(SMITHY+0x4a)&255==1 and read(SMITHY+0x5c)&0xffff==20;c=SMITHY+0x20bc;col,row,cols,rows=struct.unpack('<4B',cpu.mem_read(c,4))
        index=(struct.unpack('<H',cpu.mem_read(c+4,2))[0]*cols*rows+((cols*row+col)&255))&0xffff
        kin_id,_=struct.unpack('<BB',cpu.mem_read(EQUIP_BOX+0x1c+index*44+0x10,2));kin_level=read(SMITHY+0x60)&0xffff
        crafting.append(('kinsect-rows',index));cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        built=read(SMITHY+0x2e20)&1
        if built:cpu.mem_write(SMITHY+0x28d4,struct.pack('<HH5xB2xB3xI',0,kin_id,kin_level+1,1,0)+struct.pack('<HBB',1500,1,0))
        half(SMITHY+0x64,built);ret(cpu);return
    # The kinsect level of a glaive record (+0x11) and the analysis's +0x60, the glaive's own level bits.
    if address==GAME+0xdcbbc:ret(cpu,read(UPGRADE_RECORD_OF[0]+0x11)&255);return
    if address==GAME+0x144590:assert r[0]==EQUIP_BOX;ret(cpu,1 if r[1] in worn else 0);return
    if address==GAME+0x708cdc:assert r[0]==SMITHY;ret(cpu,0);return
    if address==GAME+0x162b54:assert r[0]==DATA+0x2fd000;crafting.append(('weapon-log',r[1]));ret(cpu);return
    if address==GAME+0x26e964:assert r[0]==GEAR+124 and r[1]==UPGRADE_RECORD and r[3]==1;crafting.append(('re-equip',r[2]));ret(cpu);return
    if address==GAME+0x143894:
        assert r[0]==EQUIP_BOX and r[1]==0;box_indexes.append(r[2]);UPGRADE_RECORD_OF[0]=EQUIP_BOX+0x1c+r[2]*44;ret(cpu,UPGRADE_RECORD);return
    if address==GAME+0x54f260 and r[0]==1:crafting.append(('sound',r[1]));ret(cpu);return
    if address==GAME+0x54f260:assert r[0]==0;sounds.append(r[1]);ret(cpu);return
    if address==GAME+0x19c21c:assert r[0]==POUCH;ret(cpu,pouch.get(r[1],0));return
    if address==GAME+0x199048:assert r[0]==BOX;ret(cpu,box.get(r[1],0));return
    if address==GAME+0x13c208:
        assert r[0]==EQUIP;lookups.append((r[1],r[2]));ret(cpu,EQUIP_OBJECT if r[1] and not quest_names[0] else 0);return
    # The getter takes the row's level; the double answers with one name for any level.
    if address==GAME+0x10a0:assert r[1]==0;ret(cpu,read(r[0]+4));return
    if address==GAME+0x1f90:assert r[0]==EQUIP_OBJECT;ret(cpu,5);return
    if address==GAME+0x1f94:assert r[0]==EQUIP_OBJECT and 0<=r[1]<15;ret(cpu,DATA+0x2fd100);return
    if address==GAME+0x5bc188:assert r[0]==POUCH_OBJECT;side.append(('shown' if r[1] else 'hidden',r[2]));ret(cpu);return
    if address==GAME+0x5c5500:assert r[0]==SIDE_LIST;side.append(('count',r[1]));ret(cpu);return
    if address==GAME+0x5c55b0:assert r[0]==SIDE_LIST;side_texts[r[1]]=text(cpu,r[2]);ret(cpu);return
    if address==GAME+0x56e704:rarities[(r[0],r[1],r[2])]=r[3];ret(cpu);return
    if address==GAME+0x1090:assert r[0]==EQUIP_OBJECT and 0<=r[1]<15,(hex(r[0]),r[1],lookups[-3:]);ret(cpu,NAME);return
    # The table object's +0x20 value, which a craft's price is made from.
    if address==GAME+0x1098:assert r[0]==EQUIP_OBJECT;ret(cpu,300);return
    # +0x158(level, flag, extra): a weapon's price at a level.
    if address==GAME+0x109c:assert r[0]==EQUIP_OBJECT and (r[2],r[3])==(0,0),r[:4];prices.append(r[1]);ret(cpu,700);return
    if address==GAME+0x152960:
        # The game's find by file ID: a loaded resource with one reference taken, or 0.
        if smithy_loaded[0] and r[1] in SMITHY_RESOURCES:held[0]+=1;ret(cpu,SMITHY_RESOURCES[r[1]]);return
        ret(cpu,0);return
    if address==GAME+0x887660:assert r[0] in SMITHY_RESOURCES.values();released[0]+=1;ret(cpu);return
    if address==GAME+0x194228:assert r[0]==ITEMS;word(ITEM_RECORD+8,r[1]);ret(cpu,ITEM_RECORD);return
    # The smithy's Req. Materials window (cUIOShopCmnWindow): its title texts, the factory that makes it with
    # the real vtable, show and hide, the item colour table and its deleting destructor (vtable slot 4).
    if address==GAME+0x55bc7c:assert (r[0],r[1])==(MESSAGES,14) and r[2] in (0x1d,0x99);ret(cpu,ITEM_NAME);return
    # The page loads the window's layout by path first (sResource::create, blocking) and drops its reference.
    if address==GAME+0xbcad18:
        assert (r[0],r[1],r[3])==(RESOURCES,GAME+0x212619c,1) and text(cpu,r[2])[3:]=='\\GUI\\04_lobby\\shop\\shop_cmn_win',text(cpu,r[2])
        layouts.append(text(cpu,r[2])[:3]);calls.append('materials-layout');ret(cpu,LAYOUT);return
    if address==GAME+0xbc8414:assert (r[0],r[1])==(RESOURCES,LAYOUT);calls.append('materials-layout-released');ret(cpu);return
    if address==GAME+0x65c1e0:
        assert calls[-1]=='materials-layout','the layout is loaded before the factory looks for it'
        assert (r[0],r[1],r[2],r[3])==(FACTORY,GAME+0x189a7d8,0,0),[hex(x) for x in r]
        u.mem_write(WINDOW,bytes(84));word(WINDOW,GAME+0x176e640);u.mem_write(WINDOW+0x18,b'\1');calls.append('materials-made');ret(cpu,WINDOW);return
    if address==GAME+0x56de60:assert r[0]==WINDOW;u.mem_write(WINDOW+0x18,b'\1');ret(cpu);return
    if address==GAME+0x56dfac:assert r[0]==WINDOW;u.mem_write(WINDOW+0x18,b'\0');ret(cpu);return
    if address==GAME+0x560d3c:assert r[2]==1;ret(cpu,0xff000000|r[1]);return
    # The smithy screen's UI objects and the selected row's followers, recorded in call order.
    if address in (GAME+0x65cba0,GAME+0x65cbc4):assert r[0]==SMITHY;screen.append(('show' if address==GAME+0x65cba0 else 'hide',r[1]));ret(cpu);return
    if address==GAME+0x6f8648:assert r[0]==SMITHY;screen.append('records');ret(cpu);return
    if address==GAME+0x6fa3d8:assert r[0]==SMITHY;screen.append('materials');ret(cpu);return
    # The preview re-sizes the panel's page cursor with mode 7 while the smithy's +0x3a is set (0x552988).
    if address==GAME+0x6f9b18:assert r[0]==SMITHY;screen.append(('preview',r[1]));word(SMITHY+0x1f88+0x18,7);ret(cpu);return
    if address==GAME+0x6f4dc4:assert r[0]==SMITHY;screen.append('menu-screen');ret(cpu);return
    if address==GAME+0x560ef0:assert r[2]==1;ret(cpu,0xff000000|r[1]);return
    if address==GAME+0x58a880:assert r[0]==WINDOW;calls.append('materials-destroyed');ret(cpu);return
    # Its draw (vtable slot 0x4c) consumes the dirty bit; the title setter takes instance 1, parts 1 and 2.
    if address==GAME+0x58a900:assert r[0]==WINDOW;word(WINDOW+0x50,read(WINDOW+0x50)&~1);calls.append('materials-drawn');ret(cpu);return
    if address==GAME+0x56ea08:assert (r[0],r[1])==(WINDOW,1) and r[2] in (1,2);titles_set[r[2]]=text(cpu,r[3]);ret(cpu);return
    if address==GAME+0xb84114 and r[0]==KINSECT_TEXT:assert r[1]==7,r[1];ret(cpu,KINSECT_NAME);return
    if address==GAME+0xb84114:assert r[0]==ITEM_TEXT;ret(cpu,ITEM_NAME);return
    # The kinsect table: Bullshroud (20), message index 7.
    if address==GAME+0x13f518:assert r[0]==EQUIP and r[1]==20,r[:2];ret(cpu,KINSECT_DATA);return
    if address==GAME+0x546f28:assert r[0]==HOLDER;ret(cpu,gui_identity);return
    if address==GAME+0x7aef68:ret(cpu,MAP_DTI if r[0]==0x57fd7fb5 else DTI if r[0]==0x1b6313a3 else MESSAGE_DTI if r[0]==TITLE_CRC else UNUSED_TEXT_DTI if r[0]==0x313f6cc4 else ROOT_DTI);return
    if address==GAME+0x1000:ret(cpu,DTI);return
    if address==GAME+0x1014:ret(cpu,ROOT_DTI);return
    if address==GAME+0x1080:ret(cpu,ANIM_DTI);return
    if address==GAME+0x1084:ret(cpu,NULL_DTI);return
    if address==GAME+0xb80f94:
        assert r[:2]==[GUI_RESOURCE,20];ret(cpu,DATA+0x60000+constructing*0x40);return
    if address==GAME+0x1038:
        assert r[0]==ALLOCATOR and r[2]==16
        if r[1]==48:ret(cpu,DATA+0x2a000+constructing*0x100)
        elif r[1]==152:ret(cpu,original_caches[constructing])
        else:
            assert r[1]==(200 if foreign else 184) or r[1]==6*16+8;ret(cpu,0 if fail_cache else allocate(r[1]))
        return
    if address==GAME+0x1064:
        objects=DATA+0x2a000+constructing*0x100
        pointer=read(objects+factory_index*4);factory_index+=1;ret(cpu,pointer);return
    if address in [GAME+0xa484c4,GAME+0xa49bac,GAME+0xa49bb8,GAME+0x1060]:ret(cpu);return
    if address==GAME+0xb80fd0:
        assert r[0]==GUI_RESOURCE and r[1] in ATLAS_SIZE;word(ATLAS,r[1]);word(ATLAS+12,ATLAS_SIZE[r[1]]);ret(cpu,ATLAS);return
    if address==GAME+0x7aa47c:ret(cpu,MAP_ALLOCATOR if r[0]==MAP_DTI else ALLOCATOR);return
    if address==GAME+0x1070:
        assert r[0]==MAP_ALLOCATOR and r[2]==16
        if r[1]==48:ret(cpu,DATA+0x2a000+constructing*0x100)
        else:
            assert r[1]==(60 if foreign else 56) or r[1]==7*4
            pointer=0 if fail_mapping else allocate(r[1])
            if pointer:mapping_allocations.append(pointer)
            ret(cpu,pointer)
        return
    if address==GAME+0x1074:
        assert r[0]==MAP_ALLOCATOR;release(r[1]);ret(cpu);return
    if address==GAME+0x1030:
        assert r==[ALLOCATOR,304,16,0x1b6313a3];object_attempts+=1
        ret(cpu,0 if fail_object or object_attempts==fail_at else allocate(304));return
    if address==GAME+0x1034:release(r[1]);ret(cpu);return
    if address==GAME+0xa4f60c:
        assert r[0]in allocations;created.append(r[0]) # Execute the real constructor below.
    if address in [GAME+0xa56a7c,GAME+0xa56a8c]:ret(cpu,DTI);return
    if address in [GAME+0xba2544,GAME+0xba28c4]:ret(cpu);return
    if address==GAME+0x1040:release(r[0]);ret(cpu);return
    # Style calls execute the original game instructions.
    if address==GAME+0xa4faf0:assert r[1] in ATLAS_SIZE
    if address==GAME+0xa4fb58:assert tuple(struct.unpack('<4f',cpu.mem_read(r[1],16))) in ICONS+[SHIELD]
    if address-GAME in STYLE:styles.setdefault(r[0],{})[address-GAME]=r[1]
    if address==GAME+0xba2280:
        assert r[:3]==[pool,draw_object+0xbc,96]
        word(r[1],vertex_offset);word(r[1]+4,0x01800060);vertex_offset+=96
        word(commands+0x138,read(r[1]));ret(cpu,1);return
    if address in [GAME+0xa4eb9c,GAME+0xa3e3b0,GAME+0x541624,GAME+0x541844,GAME+0x542aa0,
                   GAME+0x8826fc,GAME+0x882760]:ret(cpu);return
    if address==GAME+0x93eff4:
        quads.append((draw_object,bytes(cpu.mem_read(vertices+read(draw_object+0xbc),96))))
        ret(cpu);return
    if address in [GAME+0xb375c4,GAME+0xb37dcc,GAME+0xb38004,GAME+0xb3880c]:
        raise AssertionError(('badge entered native mask pass instead of colour rendering',hex(address)))
    if address==GAME+0xa47950:
        states[r[0]]=r[1]
    if address==GAME+0xa4e0b8:
        assert r[2]<4;colors[r[0]]=read(r[1])
    if address in [GAME+0x1050,GAME+0x1054,GAME+0x1058,GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc]:
        if address in [GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc] and read(r[0]+0x50) in (SHADOW_ID,PIN_ID):
            if address==GAME+0xa4e628:
                # Bounding-box calculation precedes this dispatch in the game;
                # suppress that separate stage, without changing material mode.
                word(r[0]+0xd0,read(r[0]+0xd0)&~1)
            if address==GAME+0xa4fc9c:drawn.append(r[0]);draw_object=r[0]
        else:ret(cpu);return
    if ENGINE+0x300<=address<ENGINE+4096:raise AssertionError(('unexpected import',import_by_address.get(address),hex(address)))
