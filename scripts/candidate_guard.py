#!/usr/bin/env python3
"""Run one scripts/build.py command without changing a version that was already handed out.

The build folder (`paths.BUILD_ROOT`, build/NAME/candidates/VERSION) takes writes only while
DISTRIBUTION.json names that same version as DEVELOPMENT. Once the folder holds a packaged
delivery, a command may rewrite it only if the runtime it leaves there is byte-identical to that
delivery. Otherwise the folder is put back exactly as it was and the command fails. A changed
runtime is a new version: `python3 scripts/mod_lifecycle.py start NAME` from the workspace.
build.sh and `mod_distribution.py package` run every command through this file.

`verify` and `test` also run the mod's tests/game_files.py when its source names a game file. That test
runs the mod's own readers on the files in $MHGU_ROMFS/nativeNX. Without the test the command fails.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
MOD = SCRIPTS.parent
# Commands that never write under the build folder.
READ_ONLY = {'doctor', 'fetch', 'export', 'help', '-h', '--help'}
# In the workspace, released versions have their folders under build/ and stay frozen. An exported
# source tree builds into its own folder, so a released version can be rebuilt there.
WORKSPACE = MOD.parent.name == 'mods' and (MOD.parent.parent / 'scripts/mod_lifecycle.py').is_file()

GAME_FILE_COMMANDS = {'verify', 'test'}
SOURCE = {'.rs', '.c', '.cc', '.cpp', '.h', '.hpp'}
NOT_THE_PLUGIN = {'vendor', 'target', 'build', 'work', 'tools', 'tests', 'examples'}
# A quoted path to a game file the plugin opens: nativeNX/ outside plugins/, an arc/ folder or an .arc archive.
# Backslash paths, as in loc\arc\quest, go to the game's own loader, which reads the file itself.
GAME_FILE = re.compile(r'"[^"\n]*(?:nativeNX(?![/\\]+plugins\b)|\barc/|\.arc\b)[^"\n]*"')


def inventory(folder):
    """Every file under `folder` with its SHA-256, or None when the folder is missing."""
    if not folder.is_dir():
        return None
    return {str(p.relative_to(folder)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in sorted(folder.rglob('*')) if p.is_file()}


def refuse(message):
    print(f'candidate_guard: refused: {message}', file=sys.stderr)
    sys.exit(2)


def mod_paths():
    sys.path.insert(0, str(SCRIPTS))
    import paths
    return paths


def game_file_line():
    """The first source line that names a game file, as FILE:LINE, or None."""
    for folder, folders, names in os.walk(MOD):
        folders[:] = sorted(d for d in folders if d not in NOT_THE_PLUGIN and not d.startswith('.'))
        for path in (Path(folder) / name for name in sorted(names)):
            if path.suffix not in SOURCE:
                continue
            for number, line in enumerate(path.read_text(errors='replace').splitlines(), 1):
                if not line.lstrip().startswith('//') and GAME_FILE.search(line):
                    return f'{path.relative_to(MOD)}:{number}'
    return None


def game_file_test():
    """Run tests/game_files.py if this mod needs it. Returns the result line, None when it does not."""
    line = game_file_line()
    if line is None:
        return None
    test = MOD / 'tests/game_files.py'
    if not test.is_file():
        refuse(f'{line} names a game file, but tests/game_files.py is missing. It must run the mod\'s own '
               'readers on the real files ("Test readers on the real game files" in the forge-modding '
               'skill\'s references/validation-and-delivery.md)')
    paths = mod_paths()
    # `romfs` in build.local.json, else the workspace's copy beside it.
    choices = [MOD / value for value in [getattr(paths, 'CONFIG', {}).get('romfs')] if value]
    if WORKSPACE:
        choices.append(MOD.parents[2] / 'MHGURecomp/data/romfs')
    romfs = next((folder for folder in choices if (folder / 'nativeNX').is_dir()), None)
    if romfs is None:
        return 'SKIPPED, NOT PASSED: tests/game_files.py has no game files. Set romfs in build.local.json'

    def run(folder, **options):
        return subprocess.run([str(getattr(paths, 'PYTHON', sys.executable)), str(test)],
                              env={**os.environ, 'MHGU_ROMFS': str(folder)}, **options).returncode

    # A test that passes with no files would also hide a reader that finds nothing.
    with tempfile.TemporaryDirectory(prefix='mhgu-no-romfs-') as empty:
        (Path(empty) / 'nativeNX').mkdir()
        if run(empty, capture_output=True) == 0:
            refuse('tests/game_files.py passes on an empty RomFS, so it does not test the real files')
    if run(romfs) != 0:
        refuse(f'tests/game_files.py failed on the game files in {romfs}')
    return f'PASS: tests/game_files.py on the game files in {romfs}'


def main(argv):
    run = [sys.executable, str(SCRIPTS / 'build.py'), *argv]
    if not argv or argv[0] in READ_ONLY:
        return subprocess.call(run)
    spec = json.loads((MOD / 'DISTRIBUTION.json').read_text())
    mod, version, status = spec['mod'], spec.get('version'), spec['status']
    folder = Path(mod_paths().BUILD_ROOT)
    if folder.parent.name != 'candidates' or folder.parent.parent.name != mod:
        refuse(f'scripts/paths.py builds into {folder}, which is not build/{mod}/candidates/VERSION')
    if folder.name != version and not folder.name.startswith(f'{version}-'):
        refuse(f'scripts/paths.py builds {folder.name}, but DISTRIBUTION.json is at {version}. '
               f'Start versions with `python3 scripts/mod_lifecycle.py start {mod}`, which moves both')
    if WORKSPACE and status != 'DEVELOPMENT':
        refuse(f'{version} is {status}, so build/{mod}/candidates/{folder.name} is frozen. '
               f'Start a new version first: `python3 scripts/mod_lifecycle.py start {mod}`')
    result = None
    if argv[0] in GAME_FILE_COMMANDS and '--host' not in argv:
        result = game_file_test()
    code = run_guarded(run, spec, folder)
    if result:
        print(result)
    return code


def run_guarded(run, spec, folder):
    """Run the command; put a packaged folder back if it fails or leaves another runtime."""
    mod = spec['mod']
    # Packaging needs a package_name, so a mod without one has no delivery to keep.
    delivered = folder / 'delivery' / spec.get('package_name', '')
    packaged = inventory(delivered) if spec.get('package_name') else None
    if packaged is None:
        return subprocess.call(run)
    with tempfile.TemporaryDirectory(prefix=f'{mod}-{folder.name}-') as temp:
        snapshot = Path(temp) / 'snapshot'
        shutil.copytree(folder, snapshot, symlinks=True)
        if inventory(snapshot) != inventory(folder):
            refuse(f'the snapshot of {folder} reads back differently; nothing was run')
        code = subprocess.call(run)
        staged = inventory(folder / 'package')
        changed = inventory(delivered) != packaged or (staged is not None and staged != packaged)
        if code != 0 or changed:
            shutil.rmtree(folder)
            shutil.copytree(snapshot, folder, symlinks=True)
            if changed:
                refuse(f'{folder.name} is packaged (delivery/), and this run left a different runtime. '
                       f'The folder is restored as it was. A runtime change is a new version: '
                       f'`python3 scripts/mod_lifecycle.py start {mod}`')
            print(f'candidate_guard: the command failed; {folder} is restored as it was', file=sys.stderr)
    return code


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
