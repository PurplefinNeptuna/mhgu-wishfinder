#!/usr/bin/env python3
"""Offline standalone candidate build. No command installs or starts a game."""
import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import zipfile
import zlib
from html import escape
from pathlib import Path
from paths import MOD, ROOT, CONFIG, BUILD_ROOT, WORK_ROOT, CARGO_TARGET, PYTHON, VERSION, input_path

def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()
def source_hashes():
    """Tie receipts to the exact owned executable/resource recipe inputs."""
    files=['Cargo.toml','Cargo.lock','.cargo/config.toml','armv7a-none-eabi.json','build.rs',
           'scripts/generate_quests.py','scripts/generate_weapon_path.py']
    files += [str(p.relative_to(MOD)) for folder in ['src','core/src','link']
              for p in sorted((MOD/folder).rglob('*')) if p.is_file()]
    return {n:digest(MOD/n) for n in files}
def record(name, value):
    BUILD_ROOT.mkdir(parents=True, exist_ok=True)
    (BUILD_ROOT/name).write_text(json.dumps(value,indent=2)+'\n')
def run(args, **kw):
    subprocess.run(list(map(str,args)),check=True,**kw)
def environment():
    env=os.environ.copy()
    env.update(WISHFINDER_VERSION=VERSION)
    runtime=ROOT/'tools/mhgu-dti-dumper'
    rust=Path(CONFIG.get('rust_bin',runtime/'rustup/toolchains/nightly-x86_64-unknown-linux-gnu/bin'))
    compiler=CONFIG.get('devkitarm') or env.get('DEVKITARM')
    if not compiler:
        raise ValueError('Set devkitarm in build.local.json or DEVKITARM')
    env.update(CARGO_HOME=str(CONFIG.get('cargo_home',runtime/'cargo')), RUSTUP_HOME=str(runtime/'rustup'),
               RUSTUP_TOOLCHAIN='nightly',RUSTC=str(rust/'rustc'),CARGO_NET_OFFLINE='true',
               DEVKITARM=str(compiler),CARGO_TARGET_DIR=str(CARGO_TARGET))
    env['PATH']=os.pathsep.join([str(rust),str(Path(compiler)/'bin'),env.get('PATH','')])
    return env,rust

def converter():
    return Path(CONFIG.get('cargo_forge',ROOT/'tools/mhgu-dti-dumper/cargo/bin/cargo-forge'))
def doctor():
    env,rust=environment()
    lock=json.loads((MOD/'dependencies.lock.json').read_text())
    version=subprocess.check_output([rust/'rustc','--version'],env=env,text=True).strip()
    if version!=lock['rust_version']:
        raise ValueError('Pinned Rust version differs')
    pinned_tools=[('rustc',rust/'rustc'),('cargo_forge',converter())]
    pinned_tools.extend((name,Path(CONFIG.get('devkitarm',env['DEVKITARM']))/'bin'/name)
                        for name in lock['tool_sha256'] if name.startswith('arm-none-eabi-'))
    for n,p in pinned_tools:
        if digest(p)!=lock['tool_sha256'][n]:
            raise ValueError('Pinned tool differs: '+n)
    if not (MOD/'vendor/crates').is_dir():
        raise ValueError('Dependencies missing: run ./build.sh fetch')
    for n,h in lock['files'].items():
        if digest(MOD/n)!=h:
            raise ValueError('Pinned source differs: '+n)
    for n,h in lock['inputs'].items():
        if digest(input_path(n))!=h:
            raise ValueError('Supplied native/resource input differs: '+n)
    if digest(rust.parent/'lib/rustlib/src/rust/library/Cargo.lock')!=digest(MOD/'research/sysroot-Cargo.lock'):
        raise ValueError('Pinned rust-src resolver differs')
    print('PASS: pinned Rust, Forge sources, registry sources and copied inputs')

def prepare():
    doctor()
    # quests.bin holds game-derived IDs, so it is generated from the user's dump and pinned as an
    # input. It is not shipped: the plugin builds the same bytes from the game's files at its first
    # start, and the test below holds its builder to this file.
    from generate_quests import pack
    table=input_path('quests.bin').read_bytes()
    weapon=input_path('weaponPath.bin').read_bytes()
    record('resource.json',{'table_sha256':digest(input_path('quests.bin')),'table_bytes':len(table),
        'quests':int.from_bytes(table[8:12],'little'),
        'weapon_table_sha256':digest(input_path('weaponPath.bin')),'weapon_table_bytes':len(weapon),
        'weapon_table_version':int.from_bytes(weapon[4:8],'little'),
        'weapon_classes':int.from_bytes(weapon[8:12],'little'),'archive_replacements':0})

def table():
    from generate_quests import build as generate
    from generate_weapon_path import build as generate_weapon
    romfs=CONFIG.get('romfs')
    if not romfs:
        raise ValueError('Set romfs in build.local.json to a dumped RomFS')
    for name,fn in (('quests.bin',generate),('weaponPath.bin',generate_weapon)):
        out=input_path(name)
        out.parent.mkdir(parents=True,exist_ok=True)
        out.write_bytes(fn(romfs))
        print('Wrote',out,out.stat().st_size,'bytes, sha256',digest(out))

def unpackaged():
    # A packaged candidate's bytes are what a tester runs: a new build needs a new version first.
    if (BUILD_ROOT/'delivery').exists():
        raise ValueError(VERSION+' is already packaged; bump the version in scripts/paths.py first')

def build():
    unpackaged()
    prepare()
    env,_=environment()
    lock=digest(MOD/'Cargo.lock')
    link=MOD/'target'
    output=MOD/'wishfinder.nro'
    if link.exists() or link.is_symlink() or output.exists():
        raise ValueError('Preserving existing target/ or loose NRO')
    CARGO_TARGET.mkdir(parents=True,exist_ok=True)
    link.symlink_to(CARGO_TARGET,target_is_directory=True)
    try:
        run([converter(),'forge','build','--release'],cwd=MOD,env=env)
    finally:
        link.unlink()
        if output.exists():
            shutil.move(output,CARGO_TARGET/output.name)
    if digest(MOD/'Cargo.lock')!=lock:
        raise ValueError('Cargo.lock changed during build')
    dest=BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro'
    dest.parent.mkdir(parents=True,exist_ok=True)
    shutil.copy2(CARGO_TARGET/output.name,dest)
    # Mod managers read manifest.json beside romfs/ (docs/DEVELOPMENT.md, Releases).
    shutil.copy2(MOD/'manifest.json',BUILD_ROOT/'package/manifest.json')
    # Beside the NRO the welcome window's CJK fonts (assets/, cut by scripts/cjk_fonts.py) and the text files; both
    # tables are built in the game from its own files.
    fonts=dest.parent/'wishfinder'
    if fonts.exists():
        shutil.rmtree(fonts)
    fonts.mkdir()
    for name in ('cjk-hant.ttf','cjk-hans.ttf','cjk-kore.ttf'):
        shutil.copy2(MOD/'assets'/name,fonts/name)
    # The text files, one per game language (lang/lang_<code>.txt), read by the plugin when the language is known.
    (fonts/'lang').mkdir()
    for path in sorted((MOD/'lang').glob('lang_*.txt')):
        shutil.copy2(path,fonts/'lang'/path.name)
    record('build.json',{'version':VERSION,'status':'BUILT','nro_sha256':digest(dest),'forge_rs_revision':
        'd1865b68e9b194eb3eacc8bd71bbf601a5fac63e','runtime_active':True,'source_sha256':source_hashes(),
            'runtime_test':'NOT RUN'})

def test():
    unpackaged()
    env,rust=environment()
    # The symbol reader that finds wishfinder_on_register runs on this build's own NRO against its nm listing.
    staged=BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro'
    elf=CARGO_TARGET/'armv7a-none-eabi/release/libwishfinder.so'
    if not staged.exists() or not elf.exists():
        raise ValueError('Build first: the symbol reader test reads the staged NRO')
    WORK_ROOT.mkdir(parents=True,exist_ok=True)
    listing=WORK_ROOT/'symbols.txt'
    listing.write_text(subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-n',elf],text=True))
    env.update(WISHFINDER_NRO=str(staged),WISHFINDER_SYMBOLS=str(listing),
               WISHFINDER_ROMFS=str(CONFIG['romfs']))
    # The Rust API example goes into a forge-rs plugin, so it must build without std.
    nostd=WORK_ROOT/'example-no-std'
    nostd.mkdir(parents=True,exist_ok=True)
    # The bindings and the example, laid out as a plugin's lib.rs declares them.
    lib='#![no_std]\n'+''.join('#[path = "%s"]\npub mod %s;\n'%(MOD/'examples/rust'/(name+'.rs'),
            name) for name in ('wishfinder','example'))
    (nostd/'lib.rs').write_text(lib)
    run([rust/'rustc','--edition','2024','--crate-type','rlib','-D','warnings','--out-dir',nostd,nostd/'lib.rs'],
        cwd=MOD.parent,env=env)
    for manifest in ['core/Cargo.toml']:
        run([rust/'cargo','test','--locked','--config',MOD/'.cargo/vendor.toml','--manifest-path',MOD/manifest,
             '--target','x86_64-unknown-linux-gnu'],cwd=MOD.parent,env=env)
    run([PYTHON,MOD/'tests/table.py'])
    # The plugin's quest table builder over the same dump must give generate_quests.py's bytes.
    romfs=CONFIG.get('romfs')
    if not romfs:
        raise ValueError('Set romfs in build.local.json to the dump quests.bin was generated from')
    built=BUILD_ROOT/'quest-build.bin'
    run([rust/'cargo','run','-q','--release','--locked','--config',MOD/'.cargo/vendor.toml','--manifest-path',
         MOD/'core/Cargo.toml',
         '--target','x86_64-unknown-linux-gnu','--example','build_quests','--',romfs,built],cwd=MOD.parent,env=env)
    if digest(built)!=digest(input_path('quests.bin')):
        raise ValueError('The plugin builder and generate_quests.py disagree')
    record('quest-build.json',{'status':'PASSED','sha256':digest(built),'bytes':built.stat().st_size})
    # The plugin's weapon step builder over the same dump's tables must give generate_weapon_path.py's bytes.
    steps=BUILD_ROOT/'weapon-build.bin'
    run([rust/'cargo','run','-q','--release','--locked','--config',MOD/'.cargo/vendor.toml','--manifest-path',
         MOD/'core/Cargo.toml',
         '--target','x86_64-unknown-linux-gnu','--example','build_weapon_path','--',romfs,steps],cwd=MOD.parent,env=env)
    if digest(steps)!=digest(input_path('weaponPath.bin')):
        raise ValueError('The plugin weapon builder and generate_weapon_path.py disagree')
    record('weapon-build.json',{'status':'PASSED','sha256':digest(steps),'bytes':steps.stat().st_size})
    run([PYTHON,MOD/'tests/weapon_path.py'])
    # The Korean patch check over real bytes: the base game's English text is not Korean, MHGU-Korean 1.0.5's is.
    for root,expected in ((romfs,'false'),(input_path('korean-1.0.5'),'true')):
        out=subprocess.run(list(map(str,[rust/'cargo','run','-q','--release','--locked','--config',
                                         MOD/'.cargo/vendor.toml','--manifest-path',MOD/'core/Cargo.toml',
            '--target','x86_64-unknown-linux-gnu','--example','korean','--',root])),cwd=MOD.parent,env=env,check=True,
                capture_output=True,text=True).stdout.strip()
        if out!=expected:
            raise ValueError(f'Korean patch check on {root}: {out}, expected {expected}')
    record('korean-check.json',{'status':'PASSED','base':'false','korean_1_0_5':'true'})
    arm_python=CONFIG.get('arm_python',ROOT/'tools/mwc-analysis-venv/bin/python')
    run([arm_python,MOD/'tests/arm.py'])
    run([arm_python,MOD/'tests/native_adapter.py'])
    verify()
    record('tests.json',{'status':'PASSED',
                         'nro_sha256':digest(BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro'),
                     'archive_replacements':0,
                     'host':True,'resource':True,'arm':True,'runtime_test':'NOT RUN'})
def verify():
    run([PYTHON,MOD/'scripts/verify.py'])
def api_kit(dest):
    """The API kit for other mods' authors: the built book, the examples and the book's
    third-party licenses, exactly the files DISTRIBUTION.json `archives` lists (book/build.py keeps
    that list in step with book/html/). Fixed timestamps and sorted names make its bytes match the
    kit the release packager builds from the same entry."""
    name='wishfinder-api-'+VERSION+'.zip'
    kit=dest/name
    entries=json.loads((MOD/'DISTRIBUTION.json').read_text())['archives'][name]
    # Sources are workspace paths (mods/wishfinder/...); read them from MOD, which works in the
    # workspace and in a standalone export alike.
    source=lambda n:MOD/Path(entries[n]).relative_to('mods/wishfinder')
    kit_files=sorted(entries)
    with zipfile.ZipFile(kit,'w') as z:
        for n in kit_files:
            info=zipfile.ZipInfo(n,(1980,1,1,0,0,0))
            info.compress_type=zipfile.ZIP_DEFLATED
            info.external_attr=0o100644<<16
            z.writestr(info,source(n).read_bytes(),compresslevel=9)
    with zipfile.ZipFile(kit) as z:
        assert z.testzip() is None and z.namelist()==kit_files
        assert all(z.read(n)==source(n).read_bytes() for n in kit_files)
    return kit
def package():
    spec=json.loads((MOD/'DISTRIBUTION.json').read_text())
    if spec['status'] in ('READY_TO_DISTRIBUTE','PUBLISHED'):
        verify()
        # Promote pinned accepted bytes through the existing distribution engine;
        # do not rewrite the original candidate or rebuild the tested runtime.
        import mod_distribution as distribution
        print('Verified release:',distribution.package(spec['mod'],ROOT))
        return
    verify()
    source=BUILD_ROOT/'package'
    nro=source/'romfs/nativeNX/plugins/wishfinder.nro'
    test_record=json.loads((BUILD_ROOT/'tests.json').read_text())
    if (test_record['status']!='PASSED' or test_record['nro_sha256']!=digest(nro)
        or test_record.get('archive_replacements')!=0):
        raise ValueError('Test this exact build first')
    dest=BUILD_ROOT/'delivery'
    dest.mkdir(parents=True,exist_ok=True)
    payloads={str(p.relative_to(source)):digest(p) for p in source.rglob('*') if p.is_file()}
    spec=json.loads((MOD/'DISTRIBUTION.json').read_text())
    package_name=spec['package_name']
    named=dest/package_name
    previous={str(p.relative_to(named)) for p in named.rglob('*') if p.is_file()}
    if previous-payloads.keys():
        raise ValueError('Preserving unexpected previous candidate files')
    shutil.copytree(source,named,dirs_exist_ok=True)
    guide=(MOD/'README.md').read_text().encode()
    (dest/'README.md').write_bytes(guide)
    archive=dest/('wishfinder-'+VERSION+'-candidate.zip')
    with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
        z.writestr('README.md',guide)
        for n in sorted(payloads):
            z.write(source/n,package_name+'/'+n)
    api_kit(dest)
    import mod_distribution as distribution
    (dest/'README.html').write_bytes(distribution.readme_html(guide))
    (dest/'GAMEBANANA_README.html').write_bytes(distribution.gamebanana_readme_html(guide,spec['gamebanana']))
    notices='\n\n'.join((MOD/n).read_text() for n in ['DISTRIBUTION_NOTICES.md','LICENSE','licenses/FORGE-RS-MIT.txt',
        'vendor/libnx/LICENSE-MIT','licenses/FORGE-MIT.txt','licenses/LOG-MIT.txt','licenses/RUST-MIT.txt',
            'licenses/UNICODE-3.0.txt','licenses/COMPILER_BUILTINS.txt','licenses/NOTO-CJK-OFL.txt'])
    (dest/'NOTICES.txt').write_text(notices)
    (dest/'NOTICES.html').write_text('<pre>'+escape(notices)+'</pre>\n')
    evidence={n:json.loads((BUILD_ROOT/(n+'.json')).read_text()) for n in ['resource','build','arm','native-adapter',
            'verify','tests']}
    (dest/'VALIDATION.json').write_text(json.dumps(evidence,indent=2)+'\n')
    manifest={'mod':'wishfinder','version':VERSION,'status':'DEVELOPMENT','runtime_test':'NOT RUN',
              'runtime_active':True,'package_name':package_name,'payloads':payloads,'archive_sha256':digest(archive)}
    (dest/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    (dest/'SHA256SUMS').write_text(''.join(digest(p)+'  '+str(p.relative_to(dest))+'\n'
                 for p in sorted(dest.rglob('*')) if p.is_file() and p.name!='SHA256SUMS'))
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None and z.read('README.md')==guide
        assert set(z.namelist())=={'README.md',*(package_name+'/'+n for n in payloads)}
        for n,h in payloads.items():
            assert hashlib.sha256(z.read(package_name+'/'+n)).hexdigest()==h==digest(named/n)
    for line in (dest/'SHA256SUMS').read_text().splitlines():
        h,n=line.split('  ',1)
        assert digest(dest/n)==h
    # Validate both variant deliveries with the same complete candidate checker.
    spec.update(version=VERSION,archive=archive.name,candidate=str(dest.relative_to(ROOT)))
    distribution.verify_candidate(spec, ROOT)
    print('Verified active DEVELOPMENT candidate:',archive)

def fetch():
    import fetch_vendor
    fetch_vendor.main()
def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('command',choices=['doctor','fetch','table','prepare','build','test','verify','package','export'])
    p.add_argument('--output',type=Path)
    a=p.parse_args()
    if a.command=='export':
        if a.output is None:
            p.error('export requires --output')
        run([PYTHON,MOD/'scripts/export_source.py','--output',a.output])
    else: globals()[a.command]()
if __name__=='__main__':
    try:
        main()
    except (ValueError,OSError,subprocess.CalledProcessError) as e:
        print(e,file=sys.stderr)
        sys.exit(1)
