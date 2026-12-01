#!/usr/bin/env python3
"""Execute the compiled NRO's typed detour and version handshake with native-call doubles.

This checks the ARM calling convention, not Forge or in-game UI execution.
"""
import json
import struct
import subprocess
import sys
import re
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import VERSION, MOD,BUILD_ROOT,WORK_ROOT,CONFIG,input_path
from verify import symbols
from mhgu_binary import Nro,main_image
from build import record
import unicorn
from unicorn import arm_const as arm
MODULE,ENGINE,RETURN,STACK=0x31000000,0x32000000,0x32000100,0x41010000
elf,names=symbols()
data=(BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro').read_bytes()
nro=Nro(data)
regs=[getattr(arm,'UC_ARM_REG_R'+str(i)) for i in range(13)]
ds=[getattr(arm,'UC_ARM_REG_D'+str(i)) for i in range(32)]
def machine():
    u=unicorn.Uc(unicorn.UC_ARCH_ARM,unicorn.UC_MODE_ARM)
    u.ctl_set_cpu_model(arm.UC_CPU_ARM_MAX)
    u.mem_map(MODULE,((len(data)+4095)//4096+64)*4096)
    u.mem_write(MODULE,data)
    # Apply local ARM ELF REL relocations, as the loader would. External imports
    # are unused in this pass-through fixture and intentionally remain unresolved.
    if 17 in nro.tags:
        for at in range(nro.tags[17],nro.tags[17]+nro.tags[18],8):
            dest,info=struct.unpack_from('<II',data,at)
            kind=info&255
            sym=info>>8
            value=struct.unpack('<I',u.mem_read(MODULE+dest,4))[0]
            if kind==23:
                value+=MODULE
            elif kind in [2,21,22]:
                e=nro.symbols[sym][1]
                if not e[5]:
                    continue
                value=(value if kind==2 else 0)+MODULE+e[1]
            else:raise AssertionError('Unsupported relocation: '+str(kind))
            u.mem_write(MODULE+dest,struct.pack('<I',value&0xffffffff))
    u.mem_map(ENGINE,4096)
    u.mem_write(ENGINE,struct.pack('<I',0xe12fff1e))
    u.mem_map(0x41000000,0x20000)
    u.reg_write(arm.UC_ARM_REG_C1_C0_2,0xf00000)
    u.reg_write(arm.UC_ARM_REG_FPEXC,0x40000000)
    u.reg_write(arm.UC_ARM_REG_SP,STACK)
    u.reg_write(arm.UC_ARM_REG_LR,RETURN)
    return u
checks=0
# Every detour, in every GE pattern: its arguments reach the original once, and
# callee-saved state and the caller's stack survive. active=0 keeps game calls out.
notes=[('wl_notes_fill_lobby',0,1,False),('wl_notes_fill_quest',1,1,False),('wl_notes_count_lobby',2,2,True),
       ('wl_notes_count_quest',3,2,True),('wl_notes_page_lobby',4,1,True),('wl_notes_page_quest',5,1,
               True),('wl_notes_pouch',6,1,False),('wl_notes_help',7,1,False),('wl_notes_close_lobby',8,1,
                       False),('wl_notes_close_quest',9,1,False)]
for symbol,original,args,returns in [('wl_row','wl_row_original',7,False),('wl_smithy','wl_smithy_original',1,False),
                             ('wl_equipment_done','wl_equipment_original',1,False),('wl_decoration_done',
                                     'wl_decoration_original',1,False),('wl_list','wl_list_original',1,False),('wl_pad',
                                             'wl_pad_original',1,False),('wl_upgrade','wl_upgrade_original',1,
                                                     False),('wl_shop_list','wl_shop_list_original',1,False),
                             ('wl_counter_detail','wl_counter_detail_original',3,False),('wl_board_detail',
                                     'wl_board_detail_original',2,False),('wl_quest_info','wl_quest_info_original',1,
                                             False)]+\
                            [(name,('wl_call_originals',4*i),7,True) for i,name in enumerate(['wl_pouch_add',
                                    'wl_call_realtime_jingle'])]+\
                            [(name,('wl_notes_originals',4*i),args,returns) for name,i,args,returns in notes]:
  for ge in range(16):
    u=machine()
    values=[0x11220000+i*257 for i in range(args)]
    for i,r in enumerate(regs):
        u.reg_write(r,0x22440000+i*257)
    for i,r in enumerate(ds):
        u.reg_write(r,0x40010000abcd0000+i)
    initial_regs=[u.reg_read(r) for r in regs]
    initial_d=[u.reg_read(r) for r in ds]
    for i in range(min(args,4)):
        u.reg_write(regs[i],values[i])
    u.reg_write(arm.UC_ARM_REG_CPSR,0xa8000013|(ge<<16))
    stack=struct.pack('<3I',*(values[4:]+[0,0,0])[:3])+bytes(range(52))
    u.mem_write(STACK,stack)
    slot=names[original] if isinstance(original,str) else names[original[0]]+original[1]
    u.mem_write(MODULE+slot,struct.pack('<I',ENGINE))
    u.mem_write(MODULE+names['wl_active'],b'\0')
    calls=[]
    def trace(cpu,address,size,_):
        if address==RETURN:
            cpu.emu_stop()
            return
        if address!=ENGINE:
            return
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        assert sp%8==0
        actual=[cpu.reg_read(r) for r in regs[:min(args,4)]]+(list(struct.unpack('<%dI'%(args-4),cpu.mem_read(sp,
                4*(args-4)))) if args>4 else [])
        assert actual==values and cpu.reg_read(arm.UC_ARM_REG_CPSR)&0xf0000==ge<<16
        calls.append(actual)
        # A native AAPCS callee may clobber r0-r3,r12,d0-d7,d16-d31 and flags.
        for r in regs[:4]+[regs[12]]:
            cpu.reg_write(r,0xdeadbeef)
        for r in ds[:8]+ds[16:]:
            cpu.reg_write(r,0x7ff10000ffff0000)
        cpsr=cpu.reg_read(arm.UC_ARM_REG_CPSR)
        cpu.reg_write(arm.UC_ARM_REG_CPSR,(cpsr&~0xf80f0000)|0x58000000|((15-ge)<<16))
    u.hook_add(unicorn.UC_HOOK_CODE,trace)
    u.emu_start(MODULE+names[symbol],RETURN+4,count=1500)
    assert len(calls)==1 and u.reg_read(arm.UC_ARM_REG_SP)==STACK,symbol
    if returns:
        assert u.reg_read(arm.UC_ARM_REG_R0)==0xdeadbeef,symbol
    assert bytes(u.mem_read(STACK,64))==stack
    assert [u.reg_read(r) for r in regs[4:12]]==initial_regs[4:12]
    assert [u.reg_read(r) for r in ds[8:16]]==initial_d[8:16]
    checks+=1
# Verify the complete native registration record, name and canaries.
u=machine()
params=ENGINE+0x200
u.reg_write(arm.UC_ARM_REG_R0,params)
u.mem_write(params-8,b'\xa5'*86)
u.emu_start(MODULE+names['forge_onLoad'],RETURN,count=1000)
assert struct.unpack('<3H',u.mem_read(params,6))==(1,5,1)
assert bytes(u.mem_read(params+6,64)).rstrip(b'\0')==('WishFinder '+VERSION).encode()
assert bytes(u.mem_read(params-8,8))==bytes(u.mem_read(params+70,8))==b'\xa5'*8
# Compile the native header's struct without SDK includes; compiler-derived
# offsets independently agree with the production Rust compile-time assertions.
folder=WORK_ROOT/'abi'
folder.mkdir(parents=True,exist_ok=True)
header=(MOD/'research/native-hook.h').read_text()
hook=re.search(r'typedef struct Hook \{.*?\} Hook;',header,re.S).group()
(folder/'native.cpp').write_text('#include <stdint.h>\n#include <stddef.h>\n'+hook+'\n'
    'static_assert(sizeof(Hook)==24 && alignof(Hook)==4 && offsetof(Hook,context)==12'
    ' && offsetof(Hook,ctx_cell)==16 && offsetof(Hook,has_ctx)==20);\n')
compiler=Path(CONFIG['devkitarm'])/'bin'
subprocess.run([compiler/'arm-none-eabi-g++','-std=c++17','-marm','-mfloat-abi=soft','-c',folder/'native.cpp','-o',
                folder/'native.o'],check=True)
# Direct caller continuations overwrite NZCVQ before conditional use; none uses
# GE-dependent SEL before its next call/return. Retain windows for review.
image,_=main_image(input_path('main').read_bytes())
binary=WORK_ROOT/'main-image.bin'
binary.write_bytes(image)
windows={}
for at,size in [(0x616c00,48),(0x781e34,48),(0x618bc0,40),(0x618cbc,28),(0x6f4f44,32),(0x6fb000,32),(0x6fb34c,32),
                (0x7035d0,32),(0x6f513c,32)]:
    text=subprocess.check_output([compiler/'arm-none-eabi-objdump','-D','-b','binary','-m','arm',
        '--start-address='+str(at),'--stop-address='+str(at+size),binary],text=True)
    assert '\tsel\t' not in text
    windows[hex(at)]=text.split('Disassembly of section .data:')[-1].strip()
# No GE reader in any hooked function body: SEL, or MRS/MSR of the flags.
ge_readers=[]
for start,end in [(0x616cb0,0x618000),(0x6f1ae8,0x6f2948),(0x6fbcfc,0x6fbf30),(0x6fdf14,0x6fe0e8),
                  (0x7918d8,0x792084),(0x6793d0,0x6796d8),(0x792490,0x792510),(0x6786d0,0x678734),(0x790414,
                          0x790ca8),(0x677ee0,0x678290),(0x5bb5ac,0x5bb87c),(0x66fd7c,0x66fdf8),(0x79119c,
                                  0x7912fc),(0x6783bc,0x678598),(0x782af8,0x782e70),(0xbaade4,0xbab248),(0x70301c,
                                          0x7035f8),(0x58b908,0x58c3e4),(0x54d674,0x54d7b8),(0x780bc4,
                                                  0x781058),(0x614b14,0x614c7c),(0x19b7fc,0x19bbb0),(0x4ef090,
                                                          0x4ef098)]:
    for at in range(start,end,4):
        word=struct.unpack_from('<I',image,at)[0]
        if word&0x0ff00ff0==0x06800fb0 or word&0x0fbf0fff==0x010f0000 or word&0x0fb0fff0==0x0120f000:
            ge_readers.append(hex(at))
assert not ge_readers,ge_readers
record('arm.json',{'status':'PASSED','typed_detour_cases':checks,'hooks':23,'registered_name':'WishFinder '+VERSION,
                   'metadata_bytes':70,'hook_abi_bytes':24,'minimum_forge_version':'1.5.1',
        'preserved':['r4-r11','d8-d15','sp',
                'incoming stack words'],'direct_caller_windows':windows,'ge_readers_in_hooked_bodies':ge_readers,
                    'runtime_test':'NOT RUN'})
print('PASS: compiled detour forwarding in all GE patterns, callee-saved state, version handshake and native Hook ABI')
