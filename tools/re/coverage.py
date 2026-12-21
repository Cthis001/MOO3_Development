"""Coverage map: the original moo3.exe's game-rule functions against the Rust port.

Finds game-rule functions by evidence (spreadsheet names they read, game classes
whose vtables hold them, RE write-ups that cite them), drops engine plumbing,
then says for each which port module covers it:
  cited      a Rust file in crates/ names its address
  same-data  no citation, but Rust code reads the same spreadsheet names
  traced     an RE write-up explains it, nothing in the port cites it or its data
  unseen     none of the above
Plan and how to read the result: docs/plans/function-coverage.md,
docs/parity/function-coverage.md.

Usage (from the repo root):
  python tools/re/coverage.py --functions %USERPROFILE%/MOO3_RE/out/functions_2026-12-20.tsv \
      --vtables %USERPROFILE%/MOO3_RE/out/vtables.json --mob <Spreadsheets.mob> \
      --tsv %USERPROFILE%/MOO3_RE/out/function_coverage.tsv --md docs/parity/function-coverage.md

The TSV (every function, its class and evidence) stays outside the repo; the
Markdown holds only addresses, Ghidra labels and spreadsheet names.
"""
import argparse, collections, json, os, re, zipfile, datetime

# ---------------------------------------------------------------- inputs

def load_functions(path):
    """functions.tsv from FunctionIndex.java. Strings may hold raw newlines, so a
    record starts only at a line that begins with an 8-digit address."""
    recs, cur = [], None
    for line in open(path, encoding='utf-8'):
        if re.match(r'^[0-9a-f]{8}\t', line):
            if cur is not None:
                recs.append(cur)
            cur = line.rstrip('\n')
        elif cur is not None:
            cur += ' ' + line.rstrip('\n')
    if cur is not None:
        recs.append(cur)
    funcs = {}
    for r in recs:
        p = r.split('\t')
        while len(p) < 6:
            p.append('')
        a = int(p[0], 16)
        funcs[a] = dict(addr=a, name=p[1], size=int(p[2] or 0), ncallers=int(p[3] or 0),
                        strings=[s.strip() for s in p[4].split(' | ') if s.strip()],
                        callee_names=[c for c in p[5].split(',') if c])
    return funcs


def load_sheet_names(mob):
    """name -> set of 'File/Table' it belongs to: file, table, column and row names."""
    names = collections.defaultdict(set)
    z = zipfile.ZipFile(mob)
    for n in z.namelist():
        if not n.lower().endswith('.txt'):
            continue
        f = n.split('/')[-1][:-4]
        names[f + '.txt'].add(f); names[f].add(f)
        table, rows = '?', False
        for line in z.read(n).decode('latin1').splitlines():
            c = [x.strip() for x in line.split('\t')]
            if not c or not c[0] and len(c) < 2:
                continue
            if c[0] == 'TableStart':
                table = next((x for x in c[1:] if x), '?'); rows = False
                names[table].add(f + '/' + table)
            elif c[0] == 'ColumnHeadingsStart':
                for h in c[1:]:
                    names[h].add(f + '/' + table)
            elif c[0] == 'RowHeadingsStart':
                rows = True
            elif c[0] == 'TableEnd':
                rows = False
            elif rows:
                # a data row: its heading and (often) its short tag in the next cell
                for h in c[:2]:
                    if re.match(r'^[A-Za-z][A-Za-z0-9_]{3,}$', h):
                        names[h].add(f + '/' + table)
    return names


ADDR = re.compile(r'0x00([4-9a][0-9a-f]{5})\b|0x([4-9a][0-9a-f]{5})\b', re.I)


def addrs_in(text):
    for m in ADDR.finditer(text):
        yield int(m.group(1) or m.group(2), 16)

# ---------------------------------------------------------------- classes of code

ENGINE_CLASS = re.compile(
    r'^t(UI|SR|DD|GL|GDI|Decompress|Mouse|Thumb|Scroll|Slider|Accordion|DropDown|Edit|Toggle|Animate'
    r'|BasicFile|FS|Buf|Image|BMP|PNG|GARB|Aiff|Au|Wave|StandardAudio|Audio|Sound|Playing|Music|Movie'
    r'|TrackBink|Scene|Voxel|Win|Console|Debug|Arena|Say|OSDisplay|FreeType|LineArt|Content|ComponentContent'
    r'|ComponentHandler|ComponentNode|DataTag|DataField|CharStringDataField|DoubleDataField|Int64DataField'
    r'|WideStringDataField|VoidDataTag|Collection|Spinner|ValueSpinner|Bevel|Border|Background|Bitmap'
    r'|AnimatedBitmap|BasicDataTag|StarTargeting|Dynamic|ScrollRegion|UISitrep|Smart|Triple|ColorFill|Graphic|Aperture|CloseAperture|DoubleAperture|LesserAccordion'
    r'|Simple|Snapshot|Fade|KeyHit|Hyperlink|CallBack|CallUser|FunctionPtr|MenuChoice|PopupMenu|RadioButton'
    r'|RemoveOnMouse|RightClick|ConstrainToBounds|StarDisplay|SysViewSurveyMode|MapDisplay|PrefsClass'
    r'|BasicButton|Connection|QueryPing|EncryptedPlayerCommandBuffer|TagValueOperator|ModifierTag'
    r'|StartUpInfo|Application$|Test|SCD_(Base|Energy|Explosion|Missle|Shield|ShipTrail|StartWeapons'
    r'|VisualEffects|Handler|ShipStackDestruction|FighterManuvering|FormationManuvering)'
    r'|GameState(Test|Event|Movie|Planet|SR|ShipDesign|StarMap|TechScreen|TechTest|UIEdit|EditorPanels'
    r'|Boilerplate|TitleScreen|FSMovie|OptionScreen|MultiPlayerScreen|Encyclopedia|LoadingAssets|FileCopy'
    r'|GenericWait|Waiting|PlanetsScreen|TaskForceScreen|Solitaire|NewMulti|Main$|Base$|MooBase$))')

ENGINE_STR = re.compile(
    r'\.(tga|bmp|png|dds|wav|aif|au|bik|mp3|qsm|ttf|fnt|lyt|dat|x)$|DirectX|Direct3D|DirectDraw|surface'
    r'|^(but|pic|pulldn|SRLine|SCRect|RBtn)|_Template$|_Panel$|Btn$|Rct$|Hook|Thmb|No Help Text Yet'
    r'|^f[A-Z][A-Za-z]+$|font|glyph|primitive|render|canvas|window|cursor|mouse', re.I)

STL_STR = re.compile(r'length error|std::|logic_error|out_of_range|!std', re.I)

THIRD_PARTY = [(0x7c0000, 0x7fc000, 'FreeType, libpng, zlib, runtime'),
               (0x9e0000, 0xb00000, 'SecuROM layer'),
               (0x769a10, 0x76bc00, 'Winsock wrapper and GameSpy'),
               (0x790000, 0x7b0000, 'heap, debug window, runtime')]

ENGINE_DOCS = {'ui-layouts.md', '3d-models.md', 'movies.md', 'music.md', 'original-install-map.md',
               'exe-first-pass.md', 'save-files.md'}

# subsystem by keyword, tried in order against doc names, sheet files and class names
SUBSYSTEMS = [
    ('Space combat', r'combat-and|SpaceCombat|CollateralDamage|WeaponsTable|MissileInfo|fighterweapons|BattlePlan'
                     r'|AdvanceAfterCombat|^tSC|^tQuery|^tSCAI|^tSCD|Combat|Bombard|Missile|Fighter|Weapon'),
    ('Ground combat', r'ground-combat|GroundCombat|GCArmySize|gcRace|GroundForce|Grunt|LandGround'),
    ('Ships and task forces', r'ships-and|ship-designer|ship-designs|TaskForceRules|StartShips|shipVisual|UnitValues'
                              r'|^tShip|TaskForce|Flotilla|DelayBox|ReserveShips|ActiveShips|ShipDesign|^tSC_'),
    ('AI', r'^ai\.md|AITables|AIPlanet|MilitaryAI|^tAI|planet-governor'),
    ('New game setup', r'ConfigChoices|HomeWorldDefault|StartShips'),
    ('Diplomacy', r'diplomacy|^Diplo|^tDiplo|ForeignRelations|BaseRelations|Message$|Treaty|Tribute|Embargo|Sanction'
                  r'|Alliance|Peace|War|Pronouncement|Exchange|Gift|Threat|Punishment|Condemnation|Commendation'
                  r'|CivRelationship|ForeignOffices'),
    ('Senate', r'senate|OrionSenate|^tOrion|Senate|Membership'),
    ('Espionage', r'spies|^Spy|Intelligence|Disinformation|Spy|Steal|Sabotage|Agent'),
    ('Leaders', r'leaders|LeaderPersonality|Leader|Entourage'),
    ('Research', r'research|Research|TechTables|SciRep|Tech'),
    ('Economy and population', r'economy|population|migration|forced-labour|terraforming|DEATables|Population'
                               r'|habitability|ForcedLabor|InterestRate|unrest|GovernModifiers|bonustables'
                               r'|government|DEA$|FLU$|^tDEA|Colony|Outpost|Building|Region|Planet|Moon|Political|Sector|Empire|Development'),
    ('Galaxy and specials', r'galaxy|star-system|planet-specials|Specials|HomeWorld|MOO3_Starsheet|SystemEval'
                            r'|^tSpec|Star|Lane|Wormhole|BlackHole|Neutron|Galactic|DeepSpace|^tSystem'),
    ('Events, Antarans, New Orions', r'random-events|antarans|new-orions|breakaway|RandomEvents|Antaran|Orion|Event'),
    ('Victory and reports', r'victory|sitreps|masters-notes|fog-of-war|PowerGraph|MastersNotes|Sitrep|Victory'
                            r'|EndGame|Statement'),
    ('Turn processing and orders', r'turn-and|orders-espionage|ProcessGameTurn|Command|PlayingGame|Player'),
    ('Modifiers and rule tables', r'Modifiers|Restrictions|Roadblocks|racemodifiers|Effect$'),
]


def subsystem_of(keys):
    for k in keys:
        for name, rx in SUBSYSTEMS:
            if re.search(rx, k):
                return name
    return 'Other rules'

# ---------------------------------------------------------------- main


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--functions', required=True)
    ap.add_argument('--vtables', required=True)
    ap.add_argument('--mob', required=True)
    ap.add_argument('--repo', default='.')
    ap.add_argument('--tsv', required=True)
    ap.add_argument('--md', required=True)
    a = ap.parse_args()

    funcs = load_functions(a.functions)
    by_name = {f['name']: f['addr'] for f in funcs.values()}
    starts = sorted(funcs)
    callers = collections.defaultdict(set)
    for f in funcs.values():
        f['callees'] = {by_name[c] for c in f['callee_names'] if c in by_name}
        for c in f['callees']:
            callers[c].add(f['addr'])

    import bisect

    def containing(addr):
        i = bisect.bisect_right(starts, addr) - 1
        if i < 0:
            return None
        s = starts[i]
        return s if addr < s + max(funcs[s]['size'], 1) else None

    # classes: function -> game classes whose vtables hold it
    vt = json.load(open(a.vtables))
    cls = collections.defaultdict(set)
    for c, tabs in vt.items():
        for t in tabs:
            for v in t['virt']:
                cls[int(v, 16)].add(c)

    sheet = load_sheet_names(a.mob)
    use_count = collections.Counter(s for f in funcs.values() for s in set(f['strings']) if s in sheet)
    STOP = {'Name', 'Value', 'Type', 'Cost', 'Level', 'Size', 'None', 'Default', 'Index', 'Description',
            'Target', 'Missing', 'value', 'Orbital', 'Defend', 'Unicode', 'NoEntry', 'level', 'school',
            'Summary', 'Delete', 'TableType', 'Total', 'Turns', 'Empire', 'Planet', 'System', 'Ships', 'Notes',
            'Priority', 'Cancel', 'Music', 'Modifiers', 'Exchange', 'Offer', 'Proposal', 'Declaration', 'Base'}

    def specific(s):
        return s in sheet and s not in STOP and len(s) >= 4 and not s.isdigit() and use_count[s] <= 40

    # RE docs: function -> docs that cite an address inside it
    docs_dir = os.path.join(a.repo, 'docs', 'reverse-engineering')
    doc_cites = collections.defaultdict(set)
    labels = {f['name']: f['addr'] for f in funcs.values() if not f['name'].startswith(('FUN_', 'thunk_'))}
    label_rx = re.compile(r'\b(t[A-Za-z_]+_v\d+|[a-z][a-z0-9]*_[a-z0-9_]+)\b')

    def cited_in(text):
        for ad in addrs_in(text):
            f = containing(ad)
            if f is not None:
                yield f
        for m in label_rx.finditer(text):
            if m.group(1) in labels:
                yield labels[m.group(1)]

    for d in sorted(os.listdir(docs_dir)):
        if d.endswith('.md'):
            for f in cited_in(open(os.path.join(docs_dir, d), encoding='utf-8').read()):
                doc_cites[f].add(d)

    # Rust: function -> files citing it; spreadsheet name -> files with it as a string literal
    rust_cites = collections.defaultdict(set)
    rust_names = collections.defaultdict(set)
    lit = re.compile(r'"([^"\\\n]{4,60})"')
    for root, _, files in os.walk(os.path.join(a.repo, 'crates')):
        for fn in files:
            if not fn.endswith('.rs'):
                continue
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, os.path.join(a.repo, 'crates')).replace('\\', '/')
            rel = rel.replace('/src/', '/')
            text = open(p, encoding='utf-8').read()
            for f in cited_in(text):
                rust_cites[f].add(rel)
            if not rel.startswith(('moo3-sim/', 'moo3-data/')):
                continue        # only rule code counts for "same data" (the client's literals are UI words)
            for m in lit.finditer(text):
                for piece in re.split(r'[\s,;:|/]+', m.group(1)):
                    if piece in sheet:
                        rust_names[piece].add(rel)

    # classify each function
    def third_party(ad):
        return next((n for lo, hi, n in THIRD_PARTY if lo <= ad < hi), None)

    SERIAL = {'FUN_006eb550'}                       # copies a field to or from a save/network buffer
    LOADER = {'ss_table', 'ss_row', 'ss_cell', 'ss_col', 'ss_col_of', 'ss_nrows'}
    for f in funcs.values():
        ad = f['addr']
        f['role'] = ('save/load' if SERIAL & set(f['callee_names'])
                     else 'table loader' if LOADER & set(f['callee_names']) else '')
        f['classes'] = sorted(cls.get(ad, ()))
        f['sheet'] = sorted({s for s in f['strings'] if specific(s)})
        game_cls = [c for c in f['classes'] if not ENGINE_CLASS.match(c)]
        eng_cls = [c for c in f['classes'] if ENGINE_CLASS.match(c)]
        rule_docs = sorted(doc_cites.get(ad, set()) - ENGINE_DOCS)
        plain = [s for s in f['strings'] if not STL_STR.search(s)]
        eng_str = [s for s in plain if ENGINE_STR.search(s) and s not in sheet]
        f['docs'] = sorted(doc_cites.get(ad, ()))
        f['rust'] = sorted(rust_cites.get(ad, ()))
        f['evidence'] = []
        if f['sheet']:
            f['evidence'].append('data')
        if game_cls:
            f['evidence'].append('class')
        if rule_docs:
            f['evidence'].append('doc')
        tp = third_party(ad)
        if tp:
            f['kind'] = 'third-party'
        elif f['role'] == 'save/load':
            f['kind'] = 'save-load'         # writes or reads an object's fields: the save and network format
        elif eng_cls and not game_cls and not rule_docs:
            f['kind'] = 'engine'            # a UI, file or test-screen class's method
        elif f['evidence'] == ['class'] and f['size'] < 64:
            f['kind'] = 'accessor'          # a game class's small method: getter, setter, forwarder
        elif f['evidence'] and (f['sheet'] or rule_docs or len(eng_str) <= len(game_cls)):
            # engine strings alone do not outweigh a spreadsheet read or a rule write-up
            f['kind'] = 'rule'
        elif eng_str or eng_cls or (f['strings'] and all(STL_STR.search(s) for s in f['strings'])):
            f['kind'] = 'engine'
        else:
            f['kind'] = 'unknown'
        # spreadsheet files first, then classes, then write-ups (combat-and-columns.md maps columns for
        # every subsystem, so it comes last)
        weak = 'combat-and-columns.md'
        f['sub'] = subsystem_of([x.split('/')[0] for s in f['sheet'] for x in sorted(sheet[s])] + game_cls
                                + [d for d in rule_docs if d != weak] + [d for d in rule_docs if d == weak]) if f['kind'] in ('rule', 'accessor') else ''

    # helpers: no evidence of their own, every caller a rule function (or helper) -> fold into callers
    changed = True
    while changed:
        changed = False
        for f in funcs.values():
            if f['kind'] != 'unknown':
                continue
            cs = callers.get(f['addr'], set())
            if cs and all(funcs[c]['kind'] in ('rule', 'helper', 'accessor') for c in cs):
                f['kind'] = 'helper'
                f['sub'] = collections.Counter(funcs[c]['sub'] for c in cs).most_common(1)[0][0]
                changed = True
    # then: called only from engine code -> engine; called mostly from rule code -> helper too
    RULE_SIDE, ENGINE_SIDE = ('rule', 'helper', 'accessor'), ('engine', 'third-party', 'save-load')
    changed = True
    while changed:
        changed = False
        for f in funcs.values():
            if f['kind'] != 'unknown':
                continue
            cs = [funcs[c] for c in callers.get(f['addr'], ())]
            if not cs:
                continue
            r = [c for c in cs if c['kind'] in RULE_SIDE]
            e = [c for c in cs if c['kind'] in ENGINE_SIDE]
            if not r and len(e) == len(cs):
                f['kind'] = 'engine'; changed = True
            elif r and len(r) * 2 > len(cs):
                f['kind'] = 'helper'; changed = True
                f['sub'] = collections.Counter(c['sub'] for c in r).most_common(1)[0][0]

    # coverage of rule functions
    for f in funcs.values():
        f['status'] = ''
        f['same'] = []
        if f['kind'] != 'rule':
            continue
        same = sorted({m for s in f['sheet'] for m in rust_names.get(s, ())})
        f['same'] = same
        if f['rust']:
            f['status'] = 'cited'
        elif same:
            f['status'] = 'same-data'
        elif f['docs']:
            f['status'] = 'traced'
        else:
            f['status'] = 'unseen'

    # helpers inherit "covered" if any caller is cited (for the totals only)
    with open(a.tsv, 'w', encoding='utf-8') as o:
        o.write('addr\tlabel\tsize\tkind\trole\tsubsystem\tstatus\tevidence\tclasses\tsheet_names\tdocs\trust_cites\tsame_data\n')
        for ad in starts:
            f = funcs[ad]
            o.write('\t'.join([f'0x{ad:06x}', f['name'], str(f['size']), f['kind'], f['role'], f['sub'], f['status'],
                               ','.join(f['evidence']), ' '.join(f['classes']), ' '.join(f['sheet']),
                               ' '.join(f['docs']), ' '.join(f['rust']), ' '.join(f['same'])]) + '\n')

    write_md(a.md, funcs, starts, a.functions)


MIN_LIST = 150


def write_md(path, funcs, starts, src):
    rules = [funcs[a] for a in starts if funcs[a]['kind'] == 'rule']
    kinds = collections.Counter(f['kind'] for f in funcs.values())
    kbytes = collections.Counter()
    for f in funcs.values():
        kbytes[f['kind']] += f['size']
    subs = collections.defaultdict(list)
    for f in rules:
        subs[f['sub']].append(f)
    helpers = collections.defaultdict(lambda: [0, 0])
    for f in funcs.values():
        if f['kind'] == 'helper':
            helpers[f['sub']][0] += 1; helpers[f['sub']][1] += f['size']
    ST = ['cited', 'same-data', 'traced', 'unseen']

    def pct(n, d):
        return f'{100 * n // d}%' if d else '-'

    L = []
    w = L.append
    w('# Coverage map: the original\'s game-rule functions against the port')
    w('')
    w(f'Made by `tools/re/coverage.py` on {datetime.date.today().isoformat()} from the Ghidra function index '
      f'(`{os.path.basename(src)}`), the vtables, `Spreadsheets.mob`, the RE write-ups in '
      '`docs/reverse-engineering/` and the Rust sources in `crates/`. Plan, method and what the first run '
      'found: [`docs/plans/function-coverage.md`](../plans/function-coverage.md). Run the script again after a PR '
      'that cites new addresses; do not edit this file by hand.')
    w('')
    w('## How to read it')
    w('')
    w('Ghidra keeps no original function names, so the map matches by evidence. A **game-rule function** '
      'reads a spreadsheet by name, sits in the vtable of a game class (`tEmpire`, `tQuery_*`, `tAI*`, '
      'treaty messages and so on), or is explained by a rule write-up. Engine code (drawing, sound, files, '
      'UI widgets, networking, third-party libraries) is counted but not listed.')
    w('')
    w('Each rule function gets one status:')
    w('')
    w('* **cited**: a Rust file names its address. The port has code for it, written against it.')
    w('* **same data**: no citation, but Rust code reads the same spreadsheet names. Probably covered; '
      'check before trusting.')
    w('* **traced**: an RE write-up explains it, but no Rust file cites it or reads its data.')
    w('* **unseen**: nothing in the docs or the port points at it. The real gap list.')
    w('')
    w('Byte counts are the function\'s size in the exe, a rough measure of how much rule each one holds. '
      'Small helpers with no evidence of their own that only rule functions call are folded into their '
      'callers\' subsystem (the "helpers" column) and get no status.')
    w('')
    w('## Totals')
    w('')
    w('| Kind | Functions | Bytes |')
    w('|---|---:|---:|')
    for k, label in [('rule', 'Game rules'), ('accessor', 'Small methods of game classes (under 64 bytes)'),
                     ('helper', 'Helpers of rule code'),
                     ('save-load', 'Save and network field copiers'), ('engine', 'Engine plumbing'),
                     ('third-party', 'Third-party libraries'), ('unknown', 'Not classified (shared, or no evidence either way)')]:
        w(f'| {label} | {kinds[k]:,} | {kbytes[k]:,} |')
    w('')
    tot = collections.Counter(f['status'] for f in rules)
    totb = collections.Counter()
    for f in rules:
        totb[f['status']] += f['size']
    allb = sum(totb.values())
    w('| Rule functions by status | Functions | Bytes | Share of rule bytes |')
    w('|---|---:|---:|---:|')
    for s in ST:
        w(f'| {s} | {tot[s]:,} | {totb[s]:,} | {pct(totb[s], allb)} |')
    w('')
    w('## By subsystem')
    w('')
    w('| Subsystem | Rule functions | cited | same data | traced | unseen | Unseen bytes | Helpers |')
    w('|---|---:|---:|---:|---:|---:|---:|---:|')
    order = sorted(subs, key=lambda s: -sum(f['size'] for f in subs[s] if f['status'] == 'unseen'))
    for s in order:
        c = collections.Counter(f['status'] for f in subs[s])
        ub = sum(f['size'] for f in subs[s] if f['status'] == 'unseen')
        w(f'| {s} | {len(subs[s])} | {c["cited"]} | {c["same-data"]} | {c["traced"]} | {c["unseen"]} '
          f'| {ub:,} | {helpers[s][0]} |')
    w('')
    w('## Gaps, by subsystem')
    w('')
    w('Each list holds the subsystem\'s **unseen** and **traced** functions, biggest first. "Reads" is the '
      'spreadsheet names it uses (up to six); "class" is the game class whose vtable holds it. A label other '
      'than `FUN_...` was given in Ghidra by an earlier pass.')
    for s in order:
        gaps = sorted((f for f in subs[s] if f['status'] in ('unseen', 'traced')), key=lambda f: -f['size'])
        if not gaps:
            continue
        big = [f for f in gaps if f['size'] >= MIN_LIST]
        small = len(gaps) - len(big)
        w('')
        w(f'### {s}')
        w('')
        w('| Address | Label | Bytes | Status | Role | Reads / class | Write-ups |')
        w('|---|---|---:|---|---|---|---|')
        for f in big:
            ev = ', '.join(f'`{x}`' for x in f['sheet'][:6]) or ', '.join(f['classes'][:2])
            w(f'| `0x{f["addr"]:06x}` | {f["name"]} | {f["size"]:,} | {f["status"]} | {f["role"]} | {ev} '
              f'| {", ".join(d[:-3] for d in f["docs"])} |')
        if small:
            w('')
            w(f'Plus {small} smaller ones (under {MIN_LIST} bytes, {sum(f["size"] for f in gaps) - sum(f["size"] for f in big):,} '
              'bytes in all), listed in the full TSV.')
    w('')
    w('## Same data: probably covered, check')
    w('')
    w('Rule functions no Rust file cites, whose spreadsheet names the port reads. The module column says '
      'where; adding the address there as a comment, once checked, moves the row to cited.')
    w('')
    w('| Address | Label | Bytes | Reads | Port modules |')
    w('|---|---|---:|---|---|')
    for f in sorted((f for f in rules if f['status'] == 'same-data'), key=lambda f: -f['size']):
        w(f'| `0x{f["addr"]:06x}` | {f["name"]} | {f["size"]:,} | {", ".join(f"`{x}`" for x in f["sheet"][:4])} '
          f'| {", ".join(f["same"][:3])} |')
    w('')
    w('## Cited: where the port covers what')
    w('')
    w('| Port module | Rule functions cited | Bytes |')
    w('|---|---:|---:|')
    mods = collections.defaultdict(lambda: [0, 0])
    for f in rules:
        for m in f['rust']:
            mods[m][0] += 1; mods[m][1] += f['size']
    for m, (n, b) in sorted(mods.items(), key=lambda kv: -kv[1][1]):
        w(f'| {m} | {n} | {b:,} |')
    w('')
    open(path, 'w', encoding='utf-8', newline='\n').write('\n'.join(L))


if __name__ == '__main__':
    main()
