#!/usr/bin/env python3
"""Check and build the WishFinder book into book/html/, which the API kit packs.

Before building, every C example in the book is compiled as C11 and as C++20 against the real
examples/cpp/wishfinder.h, and every struct the book copies is compared with the header's. After
building, every local link and #anchor in the HTML must resolve.

A code block can name what it relies on in an HTML comment on the line before its fence:
  <!-- check: uses g_api PLAYER -->   declares those names first (see CONTEXT)
  <!-- check: copy -->                 the block is copied from the header and must appear in it as is

The API archive in DISTRIBUTION.json `archives` must list exactly the built book (under
wishfinder-book/), the example sources (under examples/) and the license texts of what mdBook puts
in the book (under licenses/). The build fails when it doesn't; --sync rewrites that entry.
"""
import argparse
import json
import pathlib
import re
import subprocess
import sys

BOOK = pathlib.Path(__file__).resolve().parent
MOD = BOOK.parent
HEADER = MOD / 'examples' / 'cpp' / 'wishfinder.h'
OUT = BOOK / 'html'
DISTRIBUTION = MOD / 'DISTRIBUTION.json'
# Licenses of the third-party files mdBook writes into the book. The two font licenses ship inside
# the book itself (fonts/).
LICENSES = ['MDBOOK-MPL-2.0.txt', 'HIGHLIGHT-JS-BSD-3.txt', 'ELASTICLUNR-MIT.txt', 'MARK-JS-MIT.txt',
            'CLIPBOARD-JS-MIT.txt', 'FONT-AWESOME-FREE.txt']

# Declarations a block may ask for with `uses`.
CONTEXT = {
    'g_api': 'static const WishFinderApi *g_api;',
    'PLAYER': 'static const uint32_t PLAYER = 0;',
    'OWNER': "static const uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;",
}
COMPILERS = [
    ['gcc', '-std=c11', '-x', 'c'],
    ['g++', '-std=c++20', '-x', 'c++'],
]
WARNINGS = ['-Wall', '-Wextra', '-Werror', '-Wno-unused-parameter', '-Wno-unused-function',
            '-Wno-unused-variable', '-Wno-unused-but-set-variable']
BLOCK = re.compile(r'(?:<!-- check: (?P<check>[^>]*) -->\n)?```(?P<lang>\w*)\n(?P<code>.*?)```', re.S)
STRUCT = re.compile(r'typedef struct \{(.*?)\}\s*(\w+);', re.S)


def fields(text):
    """A struct's fields as normalised declarations, comments removed."""
    text = re.sub(r'/\*.*?\*/', '', text, flags=re.S)
    text = re.sub(r'//[^\n]*', '', text)
    return [' '.join(d.split()) for d in text.split(';') if d.strip()]


def check_examples():
    header_text = HEADER.read_text()
    header_structs = {name: fields(body) for body, name in STRUCT.findall(header_text)}
    failures = 0
    count = 0
    for page in sorted((BOOK / 'src').rglob('*.md')):
        for block in BLOCK.finditer(page.read_text()):
            code, check = block['code'], (block['check'] or '').split()
            if block['lang'] != 'c' or '{{#include' in code:
                continue
            count += 1
            where = f'{page.relative_to(BOOK)}:{block.start()}'
            struct = STRUCT.search(code)
            if struct:
                if header_structs.get(struct[2]) != fields(struct[1]):
                    print(f'{where}: {struct[2]} differs from wishfinder.h')
                    failures += 1
                continue
            if check == ['copy']:
                if code.strip() not in header_text:
                    print(f'{where}: the copied block is not in wishfinder.h')
                    failures += 1
                continue
            uses = check[1:] if check[:1] == ['uses'] else []
            unknown = [u for u in uses if u not in CONTEXT]
            if unknown or (check and check[0] != 'uses'):
                sys.exit(f'{where}: unknown check {check}')
            body = code
            unit = '#include <stddef.h>\n#include "wishfinder.h"\n' + '\n'.join(CONTEXT[u] for u in uses) + '\n' + body
            for compiler in COMPILERS:
                result = subprocess.run([*compiler, *WARNINGS, '-fsyntax-only', '-I', str(HEADER.parent), '-'],
                                        input=unit, text=True, capture_output=True)
                if result.returncode != 0:
                    print(f'{where}: {compiler[0]} failed\n{result.stderr}')
                    failures += 1
    if failures:
        sys.exit(f'{failures} of {count} C examples failed')
    print(f'C examples: {count} checked with gcc and g++')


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
    check_examples()
    # mdBook logs a missing include as an error and still writes the book.
    result = subprocess.run(['mdbook', 'build', str(BOOK)], text=True, capture_output=True)
    if result.returncode != 0 or 'ERROR' in result.stderr:
        sys.exit(result.stderr)
    check_links()
    print(f'Book: {OUT / "index.html"}')
    check_archive(args.sync)


if __name__ == '__main__':
    main()
