# `trace`: the game functions, Forge imports and system calls the cases answer by hand.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
def trace(cpu,address,size,_):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk
    global welcome_disk,old_cache,welcome_commits,locks
    r=[cpu.reg_read(x)for x in REGS[:4]]
    if address in doubles:
        ret(cpu,doubles[address](r))
        return
    # Purple-lib's table (`purplelib_on_register`): add_help and add_options copy the record; nothing else may be
    # called.
    if address==PURPLE_LIB:
        help_records.append(bytes(cpu.mem_read(r[0],28)))
        ret(cpu,1)
        return
    if address==PURPLE_LIB+4:
        option_records.append(bytes(cpu.mem_read(r[0],40)))
        ret(cpu,1)
        return
    assert not PURPLE_LIB<address<PURPLE_LIB+0x40,('unexpected Purple-lib call',hex(address))
    if address==RETURN or (fitting and address==GAME+0xa423cc):
        cpu.emu_stop()
        return
    if fitting and address==GAME+0xa45b58:
        # Glyph measurement and final glyph scaling are supplied; execute
        # the real AutoScale flag dispatch and native clamped scale decision.
        fit_factors.append(struct.unpack('<f',struct.pack('<I',cpu.reg_read(arm.UC_ARM_REG_S0)))[0])
        ret(cpu)
        return
    if address==MODULE+names['mwc_svc_get_info']:
        assert r[1]==18
        cpu.mem_write(r[0],struct.pack('<Q',0x0100770008dd8000))
        ret(cpu)
        return
    if address==MODULE+names['mwc_svc_flush']:
        ret(cpu)
        return
    # Run actual compiled settings/persistence code against narrow SDK and
    # ImGui doubles. AAPCS i64 offsets occupy r2/r3; buffer/count use stack.
    imported=import_by_address.get(address)
    if fakes_system(cpu,address,size,r,imported):
        return
    if fakes_gui(cpu,address,size,r,imported):
        return
    if fakes_game(cpu,address,size,r,imported):
        return
    fakes_screens(cpu,address,size,r,imported)
