"""Writes licenses/crates.txt: the notices of every library built into PortBox.exe (Windows), from the sources cargo fetched.

Run after a change to Cargo.lock; the file must go with any copy of PortBox.exe that is handed on.

    python tools/make_notices.py
"""
import json, os, re, subprocess, sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
TARGET = 'x86_64-pc-windows-msvc'
NAMED = re.compile(r'^(licen[cs]e|copying|notice|copyright|unlicense|ofl|ufl)', re.I)


def cargo(*args):
    return subprocess.run(['cargo', *args], cwd=ROOT, capture_output=True, check=True).stdout.decode('utf-8')


def main():
    tree = cargo('tree', '--offline', '--locked', '-e', 'normal', '--target', TARGET, '--prefix', 'none', '--format', '{p}')
    used = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
    meta = json.loads(cargo('metadata', '--offline', '--locked', '--format-version', '1', '--filter-platform', TARGET))
    texts, rows, bare = {}, [], []
    for p in sorted(meta['packages'], key=lambda p: (p['name'], p['version'])):
        if (p['name'], 'v' + p['version']) not in used or p['source'] is None:
            continue
        who = f"{p['name']} {p['version']}"
        rows.append(f"{who} | {p['license'] or 'see its licence file'} | {p['repository'] or ''}")
        top = os.path.dirname(p['manifest_path'])
        found = False
        for d, dirs, files in os.walk(top):
            dirs[:] = [x for x in dirs if x not in ('target', 'tests', 'examples', 'benches', '.git')]
            for f in sorted(files):
                if NAMED.match(f) and not f.endswith(('.rs', '.py')):
                    with open(os.path.join(d, f), encoding='utf-8', errors='replace') as h:
                        t = h.read().replace('\r\n', '\n').strip()
                    rel = os.path.relpath(os.path.join(d, f), top).replace('\\', '/')
                    texts.setdefault(t, []).append(f'{who} ({rel})')
                    found = True
        if not found:
            bare.append(f"{who}: {p['license']}; {', '.join(p['authors']) or 'authors: see its repository'}")
    out = ['The libraries built into PortBox.exe and their licences. Written by tools/make_notices.py.', '', *rows]
    if bare:
        out += ['', 'No licence file in their packages:', *bare]
    for t, who in texts.items():
        out += ['', '=' * 100, *who, '-' * 100, t]
    path = os.path.join(ROOT, 'licenses', 'crates.txt')
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as h:
        h.write('\n'.join(out) + '\n')
    print(f'{len(rows)} libraries, {len(texts)} different texts, {len(bare)} without one: {path}')


if __name__ == '__main__':
    sys.exit(main())
