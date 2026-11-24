#!/usr/bin/env python3
"""Check and build the WishFinder book into book/html/, which the API kit packs.

Before building, the code in every page is checked. The book has C++ and Rust blocks only; a plain C
block outside the Complete examples pages fails the build.

- A ```cpp block holding a struct must match that struct in examples/cpp/wishfinder.h.
- A block marked `<!-- check: copy -->` must appear in wishfinder.h (C++) or in
  examples/rust/wishfinder.rs (Rust), comments and spacing aside.
- Every other block compiles: a page's C++ blocks as one unit in page order, with the C++ plugin
  template's flags, and its Rust blocks likewise in a module beside wishfinder.rs and example.rs.
  `<!-- check: uses g_api PLAYER -->` declares those C++ names first (see CONTEXT).
  {{#include file:anchor}} is expanded first.

After building, the sidebar is renumbered and every local link and #anchor in the HTML must
resolve. The API archive in DISTRIBUTION.json `archives` must list exactly the built book (under
wishfinder-book/), the example sources (under examples/) and the license texts of what mdBook puts
in the book (under licenses/). The build fails when it doesn't; --sync rewrites that entry.
"""
import argparse
import json
import pathlib
import re
import shutil
import subprocess
import sys

BOOK = pathlib.Path(__file__).resolve().parent
MOD = BOOK.parent
HEADER = MOD / 'examples' / 'cpp' / 'wishfinder.h'
RUST = MOD / 'examples' / 'rust'
BINDINGS = RUST / 'wishfinder.rs'
OUT = BOOK / 'html'
DISTRIBUTION = MOD / 'DISTRIBUTION.json'
# Licenses of the third-party files mdBook writes into the book. The two font licenses ship inside
# the book itself (fonts/).
LICENSES = ['MDBOOK-MPL-2.0.txt', 'HIGHLIGHT-JS-BSD-3.txt', 'ELASTICLUNR-MIT.txt', 'MARK-JS-MIT.txt',
            'CLIPBOARD-JS-MIT.txt', 'FONT-AWESOME-FREE.txt']

# C++ declarations a page may ask for with `uses`, as the example plugin declares them.
CONTEXT = {
    'g_api': 'const WishFinderApi *g_api = nullptr;',
    'PLAYER': 'constexpr uint32_t PLAYER = 0;',
    'OWNER': "constexpr uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;",
}
# The C++ plugin template's flags.
CPP = ['g++', '-std=c++17', '-fno-exceptions', '-fno-rtti', '-x', 'c++']
WARNINGS = ['-Wall', '-Wextra', '-Werror', '-Wno-unused-parameter', '-Wno-unused-function',
            '-Wno-unused-variable', '-Wno-unused-but-set-variable']
BLOCK = re.compile(r'(?:<!-- check: (?P<check>[^>]*) -->\n)?```(?P<lang>\w*)\n(?P<code>.*?)```', re.S)
STRUCT = re.compile(r'typedef struct \{(.*?)\}\s*(\w+);', re.S)
INCLUDE = re.compile(r'\{\{#include ([^}:]+)(?::([\w-]+))?\}\}')


def uncommented(text):
    """Code with its comments removed and its spacing collapsed."""
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    text = re.sub(r'//[^\n]*', '', text)
    return ' '.join(text.split())


def fields(text):
    """A struct's fields as normalised declarations."""
    return [d.strip() for d in uncommented(text).split(';') if d.strip()]


def expand(page, code):
    """Resolves mdBook includes as mdBook does: the whole file, or one ANCHOR region, without the
    ANCHOR lines."""
    def one(match):
        lines = (page.parent / match[1]).read_text().splitlines()
        if match[2]:
            start = next(i for i, l in enumerate(lines) if re.search(rf'ANCHOR:\s*{match[2]}\b', l))
            end = next(i for i, l in enumerate(lines) if re.search(rf'ANCHOR_END:\s*{match[2]}\b', l))
            lines = lines[start + 1:end]
        return '\n'.join(l for l in lines if not re.search(r'ANCHOR(_END)?:', l))
    return INCLUDE.sub(one, code)


def compile_cpp(uses, blocks):
    unit = ('#include <stdint.h>\n#include "wishfinder.h"\n' + '\n'.join(CONTEXT[u] for u in uses)
            + '\n' + '\n'.join(blocks))
    return subprocess.run([*CPP, *WARNINGS, '-fsyntax-only', '-I', str(HEADER.parent), '-'],
                          input=unit, text=True, capture_output=True, check=False)


def compile_rust(blocks, scratch):
    lib = scratch / 'lib.rs'
    # Laid out as a plugin's lib.rs declares the two files; a page sees both, as its text says.
    lib.write_text(f'#![no_std]\n#[path = "{BINDINGS}"]\npub mod wishfinder;\n'
                   f'#[path = "{RUST / "example.rs"}"]\npub mod example;\n'
                   'pub mod page {\n#![allow(dead_code, unused_imports)]\n'
                   'use crate::wishfinder::*;\nuse crate::example::*;\n'
                   + '\n'.join(blocks) + '\n}\n')
    return subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'rlib', '-D', 'warnings',
                           '--out-dir', str(scratch), str(lib)], cwd=MOD, text=True, capture_output=True,
                          check=False)


def check_code():
    """Checks every code block of every page; see the module docstring."""
    header = HEADER.read_text()
    sources = {'cpp': uncommented(header), 'rust': uncommented(BINDINGS.read_text())}
    structs = {name: fields(body) for body, name in STRUCT.findall(header)}
    failures, counts = [], {'compiled': 0, 'copied': 0}
    scratch = OUT.parent / '.check'
    scratch.mkdir(exist_ok=True)
    for page in sorted((BOOK / 'src').rglob('*.md')):
        if page.parent.name == 'examples-code':
            continue
        where = page.relative_to(BOOK)
        units, uses = {'cpp': [], 'rust': []}, set()
        for block in BLOCK.finditer(page.read_text()):
            lang, check = block['lang'], (block['check'] or '').split()
            if lang == 'c':
                failures.append(f'{where}: a C block; the book shows C++ and Rust')
            if lang not in units:
                continue
            code = expand(page, block['code'])
            struct = STRUCT.search(code) if lang == 'cpp' else None
            if struct:
                if structs.get(struct[2]) != fields(struct[1]):
                    failures.append(f'{where}: {struct[2]} differs from wishfinder.h')
                counts['copied'] += 1
            elif check == ['copy']:
                if uncommented(code) not in sources[lang]:
                    failures.append(f'{where}: a copied {lang} block is not in its source')
                counts['copied'] += 1
            elif check and check[0] != 'uses' or not set(check[1:]) <= CONTEXT.keys():
                sys.exit(f'{where}: unknown check {check}')
            else:
                uses.update(check[1:])
                units[lang].append(code)
        for lang, result in (('cpp', units['cpp'] and compile_cpp(sorted(uses), units['cpp'])),
                             ('rust', units['rust'] and compile_rust(units['rust'], scratch))):
            if result:
                counts['compiled'] += 1
                if result.returncode != 0:
                    failures.append(f'{where}: {lang} failed\n{result.stderr}')
    shutil.rmtree(scratch)
    if failures:
        sys.exit('\n'.join(failures))
    print(f'Code: {counts["compiled"]} page units compiled, {counts["copied"]} copied blocks match their source')


LABEL = re.compile(r'class="part-title">|<strong aria-hidden="true">[\d.]+</strong> ?')


def renumber():
    """mdBook numbers chapters straight through the book. Only the Manual, the first part, keeps
    its numbers; the API Reference and the Complete examples show none. The numbers show only in
    the sidebar."""
    for name in ('toc.html', 'toc.js'):
        path = OUT / name
        parts = 0

        def one(match):
            nonlocal parts
            if 'part-title' in match[0]:
                parts += 1
                return match[0]
            return match[0] if parts <= 1 else ''
        text = LABEL.sub(one, path.read_text())
        if parts != 3:
            sys.exit(f'{name}: expected 3 part titles, found {parts}')
        path.write_text(text)


def check_links():
    pages = {p: p.read_text() for p in OUT.rglob('*.html')}
    ids = {p: set(re.findall(r'id="([^"]+)"', text)) for p, text in pages.items()}
    broken = []
    for page, text in pages.items():
        # 404.html is written for a server root; print.html repeats every page's links.
        if page.name in ('404.html', 'print.html'):
            continue
        for link in re.findall(r'href="([^"?]+)"', text):
            if '://' in link or link.startswith('mailto:'):
                continue
            path, _, anchor = link.partition('#')
            target = (page.parent / path).resolve() if path else page
            if not target.exists():
                broken.append(f'{page.relative_to(OUT)}: {link}')
            elif anchor and target.suffix == '.html' and anchor not in ids.get(target, set()):
                broken.append(f'{page.relative_to(OUT)}: {link} (no such anchor)')
    if broken:
        sys.exit('Broken links:\n' + '\n'.join(broken))
    print(f'Links: every local link in {len(pages) - 2} pages resolves')


def archive_entries():
    """The API archive's files, path in the ZIP -> source path from the workspace root."""
    root = MOD.parent.parent
    entries = {f'wishfinder-book/{p.relative_to(OUT)}': str(p.relative_to(root))
               for p in sorted(OUT.rglob('*')) if p.is_file()}
    entries.update({f'examples/{p.relative_to(MOD / "examples")}': str(p.relative_to(root))
                    for p in sorted((MOD / 'examples').rglob('*')) if p.is_file()})
    entries.update({f'licenses/{name}': str((MOD / 'licenses' / name).relative_to(root)) for name in LICENSES})
    return entries


def check_archive(sync):
    spec = json.loads(DISTRIBUTION.read_text())
    name = f'wishfinder-api-{spec["version"]}.zip'
    expected = archive_entries()
    if spec.get('archives', {}).get(name) == expected:
        print(f'Archive: {name} lists the {len(expected)} files')
        return
    if not sync:
        sys.exit(f'DISTRIBUTION.json archives.{name} differs from the built book; run with --sync')
    spec['archives'] = {name: expected}
    DISTRIBUTION.write_text(json.dumps(spec, indent=2, ensure_ascii=False) + '\n')
    print(f'Archive: {name} rewritten with {len(expected)} files')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--sync', action='store_true', help='rewrite the API archive entry in DISTRIBUTION.json')
    args = parser.parse_args()
    check_code()
    # mdBook logs a missing include as an error and still writes the book.
    result = subprocess.run(['mdbook', 'build', str(BOOK)], text=True, capture_output=True)
    if result.returncode != 0 or 'ERROR' in result.stderr:
        sys.exit(result.stderr)
    renumber()
    check_links()
    print(f'Book: {OUT / "index.html"}')
    check_archive(args.sync)


if __name__ == '__main__':
    main()
