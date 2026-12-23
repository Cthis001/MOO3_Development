"""Data for the structure chart: the original's functions and relations against the port.

Joins the Ghidra function index (callees), the coverage TSV from coverage.py, the
verdicts, the write-ups, the Rust comments that cite addresses, original-bugs.md and
the plan's rows. Plan and status rules: docs/plans/structure-chart.md.

Usage (from the repo root, after coverage.py):
  python tools/re/structure_chart.py --functions out/functions_<date>.tsv \
      --coverage out/function_coverage.tsv --out out/structure_chart
Writes functions.json, relations.json and plan.json there (keep them outside the
repo) flow.json (its steps are written by hand in structure_chart/flow.json) and the page.
"""
import argparse, bisect, collections, json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from coverage import addrs_in, load_functions  # noqa: E402

# the citing comment says the port leaves something of this function out
NEGATIVE = re.compile(
    r"\bnot (yet )?(ported|modell?ed|in the (port|sim))\b|(is|are)n[’']t ported|\bunported\b"
    r"|the port (does not|has no|lacks)\b|since the port has none|does not port|\bTODO\b", re.I)
# comments that still say "not ported" about code that is in the port now
STALE = {'5978a0'}
SENT = re.compile(r'(?<=[.!?:;])\s+(?=[A-Z`*(0])')
AREAS_OTHER = {'engine': 'Engine (drawing, sound, files, UI)', 'third-party': 'Third-party libraries',
               'save-load': 'Save and network field copiers', 'unknown': 'Not classified'}


def clean(s, n=260):
    s = re.sub(r'\[([^\]]+)\]\([^)]*\)', r'\1', s)
    s = re.sub(r'[*`]|^\W*(?=\w)', '', s) if s else s
    s = re.sub(r'\s+', ' ', s).strip(' -|')
    return s if len(s) <= n else s[:n].rsplit(' ', 1)[0] + '…'


def sentence(text, pos):
    """The sentence of a paragraph around a character position."""
    cuts = [0] + [m.end() for m in SENT.finditer(text)] + [len(text)]
    i = bisect.bisect_right(cuts, pos) - 1
    return text[cuts[i]:cuts[min(i + 1, len(cuts) - 1)]]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--functions', required=True)
    ap.add_argument('--coverage', required=True)
    ap.add_argument('--repo', default='.')
    ap.add_argument('--out', required=True)
    a = ap.parse_args()
    repo = lambda *p: os.path.join(a.repo, *p)
    read = lambda p: open(p, encoding='utf-8').read()

    idx = load_functions(a.functions)
    starts = sorted(idx)
    by_name = {f['name']: f['addr'] for f in idx.values()}
    rows = [l.rstrip('\n').split('\t') for l in open(a.coverage, encoding='utf-8')]
    cov = {int(r[0], 16): dict(zip(rows[0], r)) for r in rows[1:]}

    def containing(ad):
        i = bisect.bisect_right(starts, ad) - 1
        if i >= 0 and ad < starts[i] + max(idx[starts[i]]['size'], 1):
            return starts[i]

    ADDR = re.compile(r'0x(?:00)?[4-9a][0-9a-f]{5}\b', re.I)

    # the write-ups: section and sentence
    notes = collections.defaultdict(list)
    d = repo('docs', 'reverse-engineering')
    for fn in sorted(os.listdir(d)):
        if not fn.endswith('.md'):
            continue
        head = ''
        for para in re.split(r'\n\s*\n|\n(?=[|*#-] ?|\d+\. )', read(os.path.join(d, fn))):
            if para.startswith('#'):
                head = clean(para.lstrip('# ').split('\n')[0], 90)
            flat = ' '.join(para.split())
            for m in ADDR.finditer(flat):
                f = containing(int(m.group(), 16))
                if f:
                    s = flat if flat.startswith('|') else sentence(flat, m.start())
                    # a hit on the function's own start beats one inside it; a heading or a table row names it best
                    own = int(m.group(), 16) == f
                    notes[f].append((not own, fn == 'combat-and-columns.md', abs(len(s) - 130), fn[:-3], head, clean(s)))

    # the port: file, line, item, sentence
    port = collections.defaultdict(list)
    ITEM = re.compile(r'^\s*(?:pub(?:\([^)]*\))? )?(?:const |async )?(fn|struct|enum|const|static|trait|type|mod)\s+(\w+)')
    for root, _, files in os.walk(repo('crates')):
        for fn in sorted(files):
            if not fn.endswith('.rs'):
                continue
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, repo('crates')).replace('\\', '/').replace('/src/', '/')
            L = read(p).split('\n')
            for i, line in enumerate(L):
                for m in ADDR.finditer(line):
                    f = containing(int(m.group(), 16))
                    if not f:
                        continue
                    lo = hi = i
                    com = lambda k: 0 <= k < len(L) and L[k].lstrip().startswith('//') and L[k].strip(' /!') != ''
                    item = ''
                    if com(i):
                        while com(lo - 1) and not L[lo].lstrip('/! ').startswith('- '):
                            lo -= 1
                        while com(hi + 1) and not L[hi + 1].lstrip('/! ').startswith('- '):
                            hi += 1
                    text, pos = '', 0
                    for k in range(lo, hi + 1):
                        part = re.sub(r'^\s*//[/!]?\s?', '', L[k]) if com(i) else L[k][max(L[k].find('//'), 0):].lstrip('/ ')
                        if k == i:
                            q = part.find(m.group())
                            pos = len(text) + max(q, 0)
                        text += part.strip() + ' '
                    if not L[i].lstrip().startswith('//!'):
                        k = hi + 1 if com(i) else i
                        while k < len(L) and re.match(r'^\s*(//|#\[|$)', L[k]):
                            k += 1
                        im = ITEM.match(L[k]) if k < len(L) and com(i) else None
                        if not im:
                            for k in range(i, -1, -1):
                                im = re.match(r'^\s*(?:pub(?:\([^)]*\))? )?(?:const )?(fn|struct|enum)\s+(\w+)', L[k])
                                if im:
                                    break
                        item = im.group(2) if im else ''
                    s = sentence(text, pos)
                    port[f].append(dict(f=rel, l=i + 1, i=item, s=clean(re.sub(r'^- 0x[0-9a-f]+: ', '', s)),
                                        neg=bool(NEGATIVE.search(s)), test='/tests/' in rel or '/examples/' in rel))

    verdict = {}
    for l in read(repo('docs/parity/function-verdicts.tsv')).split('\n')[1:]:
        p = l.split('\t')
        if len(p) >= 5:
            verdict[int(p[0], 16)] = (p[1], p[2], p[3], clean(p[4], 400))

    bugs = collections.defaultdict(set)
    for l in read(repo('docs/original-bugs.md')).split('\n'):
        m = re.match(r'\| (\d+) \|', l)
        if m:
            for ad in addrs_in(l):
                f = containing(ad)
                if f:
                    bugs[f].add(int(m.group(1)))

    # plan rows
    plan, plan_of = [], collections.defaultdict(set)
    sec = ''
    for l in read(repo('docs/project-plan.md')).split('\n'):
        m = re.match(r'### (\d+)\. (.*)', l)
        if m:
            sec = m.group(2)
        c = [x.strip() for x in re.split(r'(?<!\\)\|', l)]
        if len(c) >= 5 and re.match(r'^\d+\.\d+[a-z]?$', c[1]):
            st = c[-2]
            t = re.sub(r'[*`]', '', st).lower()
            state = ('done' if re.match(r'(done|resolved)', t) else 'todo' if re.match(r'not start|deferred', t) else 'part')
            goal = c[3] if len(c) >= 7 else c[2]
            plan.append(dict(id=c[1], sec=sec, track=c[2] if len(c) >= 7 else '', goal=clean(goal, 420),
                             state=state, status=clean(st, 300)))
            for ad in addrs_in(l):
                f = containing(ad)
                if f:
                    plan_of[f].add(c[1])

    callees = {ad: sorted({by_name[c] for c in f['callee_names'] if c in by_name} - {ad}) for ad, f in idx.items()}

    out, tally = [], collections.Counter()
    for ad in starts:
        c, v = cov[ad], verdict.get(ad)
        cites = [p for p in port.get(ad, ()) if not p['test']]
        kind = c['kind']
        st = ''
        if v and v[1] == 'Gap':
            st = 'missing'
        elif v and v[1] == 'N/A':
            st = 'na'
        elif v and v[1] == 'Covered':
            st = 'done'
        elif cites or (c['rust_cites'] and kind != 'rule'):
            st = 'done'
        elif kind == 'rule':
            st = {'cited': 'done', 'same-data': 'part', 'traced': 'explained', 'unseen': 'unseen'}[c['status']]
        area = c['subsystem'] or AREAS_OTHER.get(kind, 'Not classified')
        if kind in AREAS_OTHER:
            area = AREAS_OTHER[kind]
        ns = sorted(notes.get(ad, ()))
        docs = []
        for n in ns:
            if n[3] not in [x[0] for x in docs]:
                docs.append([n[3], n[4]])
        best = min(cites, key=lambda p: (len(p['s']) < 25, abs(len(p['s']) - 130)), default=None)
        desc = v[3] if v and len(v[3]) > 12 else best['s'] if best and len(best['s']) >= 25 else ns[0][5] if ns else ''
        cls = c['classes'].split()
        group = cls[0] if cls else (cites[0]['f'] if cites else docs[0][0] + ' (notes)' if docs else
                                    'Helpers' if kind == 'helper' else 'Other')
        if st == 'done' and not v and any(p['neg'] for p in cites) and f'{ad:06x}' not in STALE:
            st = 'part'
        r = dict(a=f'{ad:06x}', n=c['label'], z=int(c['size']), k=kind, s=st, r=area, g=group)
        if cls: r['c'] = cls[:6]
        if c['sheet_names']: r['t'] = c['sheet_names'].split()[:12]
        if desc: r['d'] = desc
        if docs: r['w'] = docs[:4]
        seen, pl = set(), []
        for p in sorted(cites, key=lambda p: (p['i'] == '', p['f'])):
            if (p['f'], p['i']) not in seen:
                seen.add((p['f'], p['i'])); pl.append([p['f'], p['l'], p['i']])
        if pl: r['p'] = pl[:6]
        if c['same_data'] and st == 'part': r['m'] = c['same_data'].split()[:4]
        if v: r['v'] = [v[0], v[1]]
        if bugs.get(ad): r['b'] = sorted(bugs[ad])
        if plan_of.get(ad): r['o'] = sorted(plan_of[ad], key=lambda x: [int(y) for y in re.findall(r'\d+', x)])
        out.append(r)
        tally[(kind, st)] += 1

    os.makedirs(a.out, exist_ok=True)
    pos = {ad: i for i, ad in enumerate(starts)}
    dump = lambda n, rows: open(os.path.join(a.out, n), 'w', encoding='utf-8', newline='\n').write(
        '[\n' + ',\n'.join(json.dumps(r, ensure_ascii=False, separators=(',', ':')) for r in rows) + '\n]\n')
    dump('functions.json', out)
    dump('relations.json', [[pos[ad]] + [pos[c] for c in callees[ad]] for ad in starts if callees[ad]])
    dump('plan.json', plan)
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'structure_chart')
    flow = json.load(open(os.path.join(here, 'flow.json'), encoding='utf-8'))
    ids = {r['id'] for r in plan}
    steps = [s for p in flow for x in p['steps'] for s in [x] + x.get('b', [])]
    for s in steps:
        for f in s['f']:
            ad = by_name.get(f[0]) or containing(int(f[0], 16) if re.match(r'^[0-9a-f]{6}$', f[0]) else 0)
            if ad is None:
                raise SystemExit(f'flow.json: no function {f[0]} ({f[1]})')
            if f'{ad:06x}' != f[0] and f[0] not in by_name:
                print('flow.json:', f[0], 'is inside', f'{ad:06x}', f[1])
            f[0] = f'{ad:06x}'
        bad = [o for o in s.get('o', []) if o not in ids]
        if bad:
            raise SystemExit(f'flow.json: no plan row {bad}')
    dump('flow.json', flow)
    head = subprocess.run(['git', '-C', a.repo, 'log', '-1', '--format=%h, %cs', '--', 'crates'], capture_output=True, text=True).stdout.strip()
    page = read(os.path.join(here, 'index.html')).replace('__STAMP__', f'Port code as of commit {head}.', 1)
    open(os.path.join(a.out, 'index.html'), 'w', encoding='utf-8', newline='\n').write(page)
    print(len(out), 'functions', sum(len(x) for x in callees.values()), 'direct calls', len(plan), 'plan rows')
    for k in sorted(tally):
        print(k, tally[k])


if __name__ == '__main__':
    main()
