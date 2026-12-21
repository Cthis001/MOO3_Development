"""Write the Covered verdicts of docs/parity/function-verdicts.tsv into the port as comments.

Each port file named by a Covered verdict gets one comment block near its top listing the
original's functions it does the work of, address first, so tools/re/coverage.py marks them
cited. Running it again adds only the addresses a file does not name yet.

Usage (from the repo root):
  python tools/re/cite_verdicts.py docs/parity/function-verdicts.tsv
"""
import collections, csv, os, re, sys, textwrap

MARK = '// Original functions this module covers (checked for plan section 8, see'
HEAD = [MARK, '// docs/parity/function-verdicts.tsv):']


def entry(addr, note):
    lines = textwrap.wrap(f'{addr}: {note}', 96)
    return ['// - ' + lines[0]] + ['//   ' + l for l in lines[1:]]


def main():
    rows = list(csv.DictReader(open(sys.argv[1], encoding='utf-8'), delimiter='\t'))
    by_file = collections.defaultdict(list)
    for r in rows:
        if r['verdict'] == 'Covered' and r['port']:
            by_file[r['port']].append(r)
    for rel, rs in sorted(by_file.items()):
        path = os.path.join('crates', rel)
        text = open(path, encoding='utf-8').read()
        lines = text.split('\n')
        new = [r for r in rs if not re.search(r'\b' + r['addr'] + r'\b', text)]
        if not new:
            continue
        add = sum((entry(r['addr'], r['note']) for r in sorted(new, key=lambda r: r['addr'])), [])
        if MARK in lines:
            i = lines.index(MARK) + len(HEAD)
            while i < len(lines) and lines[i].startswith('// '):
                i += 1
            lines[i:i] = add
        else:
            i = 0
            while i < len(lines) and lines[i].startswith('//!'):
                i += 1
            block = HEAD + add
            if i:
                lines[i:i] = [''] + block
            else:
                lines[0:0] = block + ['']
        open(path, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines))
        print(f'{rel}: {len(new)}')


if __name__ == '__main__':
    main()
