# `fakes_system`: Forge, file system and SDK imports; `trace` in fakes.py calls it.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace.
def fakes_system(cpu,address,size,r,imported):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk
    global welcome_disk,old_cache,welcome_commits,locks
    if imported in ['nnosInitializeMutex','nnosLockMutex','nnosUnlockMutex','forge_nnosSignalLightEvent']:
        ret(cpu)
        return True
    # The game's save mutex (sSavedata +0xe80): every write open and commit happens while it is held.
    if imported=='_ZN2nn2os12TryLockMutexEPNS0_9MutexTypeE':
        assert r[0]==SAVEDATA+0xe80 and locks==0
        locks+=int(not game_saving[0])
        ret(cpu,locks)
        return True
    if imported=='_ZN2nn2os11UnlockMutexEPNS0_9MutexTypeE':
        assert r[0]==SAVEDATA+0xe80 and locks==1 and mounted==0
        locks=0
        ret(cpu)
        return True
    if imported=='forge_fs_mountSaveData':
        if fs_ready and fs_fail!='mount':
            mounted+=1
        ret(cpu,int(fs_ready and fs_fail!='mount'))
        return True
    if imported=='forge_fs_unmountSaveData':
        assert mounted>0
        mounted-=1
        ret(cpu)
        return True
    if imported=='forge_singleton_getInstanceByName':
        name=text(cpu,r[0])
        assert name in ['sEquipBox','sPlayer'],name
        ret(cpu,0 if not singletons else (EQUIP_BOX if name=='sEquipBox' else PLAYER))
        return True
    if imported=='_ZN2nn2fs23ScopedAutoAbortDisablerC1Ev':
        word(r[0],0x123)
        contexts+=1
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs25SetCurrentThreadFsContextEPKNS0_9FsContextE':
        assert r[0]==0x123
        contexts-=1
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs8OpenFileEPNS0_10FileHandleEPKci':
        path=text(cpu,r[1])
        assert r[2]!=2 or locks,('write open without the save lock',path)
        if path=='savedata:/WishFinder/wishfinder_quests.bin':
            assert mounted>0
            if cache_disk is None:
                ret(cpu,0x202)
                return True
            handle=next_handle
            next_handle+=1
            handles[handle]=('cache',r[2])
            word(r[0],handle)
            ret(cpu)
            return True
        if path=='savedata:/WishFinder/welcome.bin':
            assert mounted>0
            if welcome_disk is None:
                ret(cpu,0x202)
                return True
            handle=next_handle
            next_handle+=1
            handles[handle]=('welcome',r[2])
            word(r[0],handle)
            ret(cpu)
            return True
        assert path!='app:/nativeNX/plugins/wishfinder/weaponPath.bin','nothing ships beside the NRO'
        if path.startswith('app:/nativeNX/'):
            rel=path[len('app:/nativeNX/'):]
            if rel not in files:
                ret(cpu,0x202)
                return True
            assert r[2]==1
            app_reads.append(rel)
            handle=next_handle
            next_handle+=1
            handles[handle]=('romfs',rel)
            word(r[0],handle)
            ret(cpu)
            return True
        if path=='savedata:/wishfinder.ini':
            assert mounted>0 and r[2]==1
            if old_disk is None:
                ret(cpu,0x202)
                return True
            handle=next_handle
            next_handle+=1
            handles[handle]=('old',1)
            word(r[0],handle)
            ret(cpu)
            return True
        # The counter pages read the downloaded event quests from the game's own save file; none here.
        if path.startswith('savedata:/') and flow=='board' and 'WishFinder' not in path:
            assert r[2]==1,'the game save is only read'
            assert path=='savedata:/'+('mhgu-loader' if umhguex else 'system'),path
            ret(cpu,0x202)
            return True
        assert path=='savedata:/WishFinder/wishfinder.ini' and mounted>0
        if disk is None or fs_fail=='open':
            ret(cpu,0x202)
            return True
        handle=next_handle
        next_handle+=1
        handles[handle]=r[2]
        word(r[0],handle)
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs9CloseFileENS0_10FileHandleE':
        assert r[0] in handles
        del handles[r[0]]
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs11GetFileSizeEPxNS0_10FileHandleE':
        assert r[1] in handles
        if fs_fail=='size':
            ret(cpu,1)
            return True
        cpu.mem_write(r[0],struct.pack('<q',len(payload(handles[r[1]]))))
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs15CreateDirectoryEPKc':
        assert text(cpu,r[0])=='savedata:/WishFinder' and mounted>0
        # 0x402 is the SDK's PathAlreadyExists.
        if 'WishFinder' in dirs:
            ret(cpu,0x402)
            return True
        dirs.add('WishFinder')
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs10DeleteFileEPKc':
        path=text(cpu,r[0])
        assert mounted>0 and not handles and path in ['savedata:/wishfinder.ini','savedata:/wishfinder_quests.bin'],path
        if path.endswith('.ini') and old_disk is not None:
            old_disk=None
            ret(cpu)
            return True
        if path.endswith('.bin') and old_cache:
            old_cache=False
            ret(cpu)
            return True
        ret(cpu,0x202)
        return True
    if imported=='_ZN2nn2fs10CreateFileEPKcx':
        # A file in the folder needs the folder first.
        if 'WishFinder' not in dirs:
            ret(cpu,0x202)
            return True
        if text(cpu,r[0])=='savedata:/WishFinder/wishfinder_quests.bin':
            assert mounted>0
            if cache_disk is not None:
                ret(cpu,1)
                return True
            cache_disk=b''
            ret(cpu)
            return True
        if text(cpu,r[0])=='savedata:/WishFinder/welcome.bin':
            assert mounted>0
            if welcome_disk is not None:
                ret(cpu,1)
                return True
            welcome_disk=b''
            ret(cpu)
            return True
        if disk is not None or fs_fail=='create':
            ret(cpu,1)
            return True
        disk=b''
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs11SetFileSizeENS0_10FileHandleEx':
        assert r[0] in handles and r[3]==0
        if isinstance(handles[r[0]],tuple):
            if handles[r[0]]==('welcome',2):
                welcome_disk=(welcome_disk+bytes(r[2]))[:r[2]]
                ret(cpu)
                return True
            assert handles[r[0]]==('cache',2)
            cache_disk=(cache_disk+bytes(r[2]))[:r[2]]
            ret(cpu)
            return True
        if fs_fail=='resize':
            ret(cpu,1)
            return True
        disk=(disk+bytes(r[2]))[:r[2]]
        ret(cpu)
        return True
    if imported in ['_ZN2nn2fs8ReadFileENS0_10FileHandleExPvj',
                    '_ZN2nn2fs9WriteFileENS0_10FileHandleExPKvjRKNS0_11WriteOptionE']:
        # The i64 offset is r2/r3 (AAPCS); the buffer and length are on the stack.
        assert r[0] in handles
        offset=r[2]|r[3]<<32
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        buffer,length=struct.unpack('<2I',cpu.mem_read(sp,8))
        if 'ReadFile' in imported:
            if fs_fail=='read' and not isinstance(handles[r[0]],tuple):
                ret(cpu,1)
                return True
            whole=payload(handles[r[0]])
            assert offset+length<=len(whole),('read past the end',handles[r[0]],offset,length)
            content=whole[offset:offset+length]
            if fs_fail=='verify' and not isinstance(handles[r[0]],tuple):
                content=b'!'+content[1:]
            cpu.mem_write(buffer,content)
            ret(cpu)
            return True
        assert offset==0 and read(read(sp+8))==1
        if isinstance(handles[r[0]],tuple):
            if handles[r[0]]==('welcome',2):
                welcome_disk=bytes(cpu.mem_read(buffer,length))
                last_write='welcome'
                ret(cpu)
                return True
            assert handles[r[0]]==('cache',2)
            cache_disk=bytes(cpu.mem_read(buffer,length))
            last_write='cache'
            ret(cpu)
            return True
        if fs_fail=='write':
            ret(cpu,1)
            return True
        disk=bytes(cpu.mem_read(buffer,length))
        last_write='ini'
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs9FlushFileENS0_10FileHandleE':
        ret(cpu,int(fs_fail=='flush' and not isinstance(handles.get(r[0]),tuple)))
        return True
    if imported=='_ZN2nn2fs14CommitSaveDataEPKc':
        assert not handles and text(cpu,r[0])=='savedata' and locks,'commit without the save lock'
        if last_write=='cache':
            cache_commits+=1
            last_write=None
            ret(cpu)
            return True
        if last_write=='welcome':
            welcome_commits+=1
            last_write=None
            ret(cpu)
            return True
        commits+=1
        last_write=None
        ret(cpu,int(fs_fail=='commit'))
        return True
    if imported=='_ZN2nn2fs13OpenDirectoryEPNS0_15DirectoryHandleEPKci':
        path=text(cpu,r[1])
        assert path.startswith('app:/nativeNX/') and r[2]==2,(path,r[2])
        rel=path[len('app:/nativeNX/'):]
        if table_ok is None:
            ret(cpu,0x202)
            return True
        # Reversed, so only a sorted fingerprint matches the saved one.
        listing=sorted(((k.rsplit('/',1)[1],len(v)) for k,v in files.items() if k.rsplit('/',1)[0]==rel),reverse=True)
        handle=next_handle
        next_handle+=1
        directories[handle]=listing
        word(r[0],handle)
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs13ReadDirectoryEPxPNS0_14DirectoryEntryENS0_15DirectoryHandleEx':
        # (s64* count, entries, handle in r2, s64 max on the stack: r3 is skipped for the pair).
        assert r[2] in directories
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        most=struct.unpack('<q',cpu.mem_read(sp,8))[0]
        assert r[1]%8==0,'entries must be 8-aligned'
        batch,directories[r[2]]=directories[r[2]][:most],directories[r[2]][most:]
        for i,(name,size) in enumerate(batch):
            entry=bytearray(0x310)
            entry[:len(name)]=name.encode()
            entry[0x304]=1
            entry[0x308:0x310]=struct.pack('<q',size)
            cpu.mem_write(r[1]+i*0x310,bytes(entry))
        cpu.mem_write(r[0],struct.pack('<q',len(batch)))
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs14CloseDirectoryENS0_15DirectoryHandleE':
        assert r[0] in directories
        del directories[r[0]]
        ret(cpu)
        return True
    if imported=='_ZN2nn2fs16GetFreeSpaceSizeEPxPKc':
        assert text(cpu,r[1])=='savedata:/' and mounted>0
        cpu.mem_write(r[0],struct.pack('<q',free_space))
        ret(cpu)
        return True
    # The SDK's zlib stream calls, over Python's zlib: z_stream is next_in, avail_in, total_in, next_out,
    # avail_out, total_out, then eight words the plugin sets and zlib owns.
    if imported=='nnutilZlib_inflateInit_':
        assert text(cpu,r[1])=='1.2.8' and r[2]==56
        streams[r[0]]=zlib.decompressobj()
        ret(cpu,0)
        return True
    if imported=='nnutilZlib_inflate':
        d=streams[r[0]]
        nin,ain,tin,nout,aout,tout=struct.unpack('<6I',cpu.mem_read(r[0],24))
        try:
            out=d.decompress(bytes(cpu.mem_read(nin,ain)) if ain else b'',aout)
        except zlib.error:
            ret(cpu,0xfffffffd)
            return True
        used=ain-len(d.unconsumed_tail) if not d.eof else ain-len(d.unused_data)
        cpu.mem_write(nout,out)
        cpu.mem_write(r[0],struct.pack('<6I',nin+used,ain-used,tin+used,nout+len(out),aout-len(out),tout+len(out)))
        ret(cpu,1 if d.eof else 0)
        return True
    if imported=='nnutilZlib_inflateEnd':
        streams.pop(r[0])
        ret(cpu,0)
        return True
    if imported=='_ZN2nn4util14DecompressZlibEPvjPKvjS1_j':
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        work,work_len=struct.unpack('<2I',cpu.mem_read(sp,8))
        assert work and work_len==0x10000,(hex(work),work_len)
        try:
            out=zlib.decompress(bytes(cpu.mem_read(r[2],r[3])))
        except zlib.error:
            ret(cpu,0)
            return True
        if len(out)!=r[1]:
            ret(cpu,0)
            return True
        cpu.mem_write(r[0],out)
        ret(cpu,1)
        return True
    if imported in ['igSetCurrentContext','igSetAllocatorFunctions']:
        ret(cpu)
        return True
    if imported=='forge_fs_fileExists':
        path=text(cpu,r[0])
        plugins={'katsmithy':kat,'free_transmog':transmog,'mhgu_loader':umhguex}
        ret(cpu,int(plugins[path.removeprefix('app:/nativeNX/plugins/').removesuffix('.nro')]))
        return True
    if imported=='igTreeNode_Str':
        assert text(cpu,r[0])=='WishFinder###wishfinder'
        tree_balance+=int(panel_open)
        ret(cpu,int(panel_open))
        return True
    return False
