"""Verification cut sheet: the coverage map's gaps (status unseen or traced) grouped into the
plan's due-out rows 8.1 to 8.12, each marked QA (check in the original and the port side by
side) or Direct (check against the code and the autosaves, then implement).

Usage (from the repo root, after tools/re/coverage.py):
  python tools/re/cut_sheet.py %USERPROFILE%/MOO3_RE/out/function_coverage.tsv docs/parity/function-cut-sheet.md [docs/parity/function-verdicts.tsv]

The optional verdicts file (address, row, verdict, port file, note; tab separated) holds the
verdicts already given. A function with one is ticked and shows it. A Covered function is cited in
the port, so the coverage map no longer lists it; Gap and N/A ones stay, ticked.
"""
import collections, csv, re, sys, datetime

MIN_ROW = 150   # functions this size or more get a row of their own

# (row, track, title, match(subsystem, first class, docs) -> bool, how to verify)
GROUPS = [
    ('8.1', 'QA', 'Space combat: the computer\'s battle tactics and the combat screens',
     lambda s, c, d: s == 'Space combat',
     'Fight the same battle in both games (a loaded save, or `--battle` in the port). Watch targets, '
     'missile and fighter interception, retreats and the results panel. In the port, '
     '`moo3-client --play --galaxy A --battle space --turns 1` stages one in a new game (the player\'s '
     'first two warship task forces at the nearest enemy home, at war) and opens the combat '
     'scheduler; `moo3-client --load %USERPROFILE%\\MOO3_RE\\longrun\\AutoSave_00100.gam --battle '
     'space --turns 1` does it in a saved game (the original\'s turn-100 autosave works). '
     '`--battle-star N` picks the star. A staged game cannot be saved. Each battle starts on Cede '
     'Control, as in the original: pick Control Combat (or Watch) before NEXT PHASE to see it; '
     '"Resolving Remaining Space Combats" shows once the battles chosen are closed.'),
    ('8.2', 'QA', 'Ground combat and invasions',
     lambda s, c, d: s == 'Ground combat',
     'Invade the same planet in both games; compare the ground combat panels, phases and losses. In '
     'the port, `moo3-client --play --galaxy A --battle invade --turns 1` stages a space battle with '
     'troops aboard and the landing on the enemy homeworld already ordered (the system screen shows '
     'it) and an escort of the player\'s best warships three times the defenders\' hull points; after '
     'the scheduler (CEDE CONTROL AND COMMIT ALL) the ground combat window opens. With '
     '`--load SAVE --battle invade --turns 1` the landing is ordered the same way. `--battle` needs '
     '`--galaxy KEY` or `--load SAVE`.'),
    ('8.3', 'QA', 'Special stars and star systems (black holes, neutron stars, wormholes, system effects)',
     lambda s, c, d: s == 'Galaxy and specials',
     'Open systems with a black hole, neutron star or wormhole in both games; compare the system '
     'screen, travel past them and what ships in them suffer.'),
    ('8.4', 'QA', 'Diplomacy: the exchange screen, treaties, punishments and their messages',
     lambda s, c, d: s == 'Diplomacy',
     'Make and answer offers (trade, peace, war, tribute, punishment) in both games; compare the '
     'replies, wording and what changes afterwards.'),
    ('8.5', 'QA', 'Orion Senate',
     lambda s, c, d: s == 'Senate',
     'Play to a Senate vote in both games; compare bills, votes, elections and sanctions.'),
    ('8.6', 'QA', 'SitReps, Victory screen, Master\'s Notes and what each empire can see',
     lambda s, c, d: s == 'Victory and reports',
     'Compare the SitRep lines, Victory tabs, Master\'s Notes and hidden or shown map items after the '
     'same turns.'),
    ('8.7', 'QA', 'Ship designs and task forces',
     lambda s, c, d: s == 'Ships and task forces',
     'Design, build and form the same ships in both games; compare the designer\'s figures and '
     'task force screens.'),
    ('8.8', 'QA', 'Leaders, Antarans and random events',
     lambda s, c, d: s in ('Leaders', 'Events, Antarans, New Orions'),
     'Hire leaders and play until an Antaran raid or event; compare Personnel, SitRep lines and '
     'effects.'),
    ('8.9', 'Direct', 'Economy: empire, sector, planet and DEA methods, colony requests',
     lambda s, c, d: s == 'Economy and population',
     'Read the function, find the port\'s matching code (hint column), and check one turn against '
     'the autosaves with the run-moo3 skill\'s compare.'),
    ('8.10', 'Direct', 'Computer players (AI ministries, planet governor, AI commands)',
     lambda s, c, d: s == 'AI',
     'Read the function and the AI write-up; compare a computer empire\'s orders against the '
     'autosaves.'),
    ('8.11', 'Direct', 'Research and espionage rolls (includes `SpeciesPrefs` and spy slot 48)',
     lambda s, c, d: s in ('Research', 'Espionage'),
     'Read the function; check the port reads the same tables and rolls the same dice in the same '
     'order (the RNG must stay in step).'),
    ('8.12', 'Direct', 'Turn order, orders, new game setup and rule tables',
     lambda s, c, d: True,
     'Read the function; check the port runs the same step in the same place in the turn.'),
]


def main():
    tsv, out = sys.argv[1:3]
    verdicts = {}
    if len(sys.argv) > 3:
        for v in csv.DictReader(open(sys.argv[3], encoding='utf-8'), delimiter='\t'):
            verdicts[v['addr']] = v
    rows = list(csv.DictReader(open(tsv, encoding='utf-8'), delimiter='\t'))
    # where the port already covers a class: files citing any method of it
    cls_files = collections.defaultdict(collections.Counter)
    for r in rows:
        for c in r['classes'].split():
            for f in r['rust_cites'].split():
                cls_files[c][f] += 1
    groups = collections.defaultdict(list)
    for r in rows:
        if r['status'] not in ('unseen', 'traced'):
            continue
        c = (r['classes'].split() or [''])[0]
        g = next(g for g in GROUPS if g[3](r['subsystem'], c, r['docs']))
        groups[g[0]].append(r)

    L = []
    w = L.append
    w('# Verification cut sheet: original game-rule functions the port does not cite yet')
    w('')
    w(f'Made by `tools/re/cut_sheet.py` on {datetime.date.today().isoformat()} from the coverage map '
      '([`function-coverage.md`](function-coverage.md)). One section per due-out row of '
      '[`project-plan.md`](../project-plan.md) (8.1 to 8.12).')
    w('')
    w('**QA** rows are checked by playing the original and the port side by side (the visual QA on '
      'the Linux PC). **Direct** rows are checked against the code and the autosaves, then fixed.')
    w('')
    w('For each function, tick it and write a verdict:')
    w('')
    w('* **Covered**: the port does this. Add the address as a comment in the port module, so the '
      'next coverage run marks it cited.')
    w('* **Gap**: the port does not do this, or does it differently. Note what differs.')
    w('* **N/A**: not a game rule after all (drawing, a test screen, a debug tool).')
    w('')
    w('"Status" is the coverage map\'s: **unseen** means nothing points at it yet, **traced** means a '
      'write-up explains it but no port code cites it. "Look in" names the port files that already '
      'cite other methods of the same class, or read the same data: the likeliest place for it.')
    w('')
    w('Verdicts already given are kept in [`function-verdicts.tsv`](function-verdicts.tsv) and shown '
      'here ticked (☑). "Open" counts the listed functions without one.')
    w('')
    w('| Row | Track | Area | Functions | Listed | Open | Bytes |')
    w('|---|---|---|---:|---:|---:|---:|')
    for g in GROUPS:
        rs = groups[g[0]]
        big = [r for r in rs if int(r["size"]) >= MIN_ROW]
        w(f'| {g[0]} | {g[1]} | {g[2]} | {len(rs)} | {len(big)} '
          f'| {sum(1 for r in big if r["addr"] not in verdicts)} | {sum(int(r["size"]) for r in rs):,} |')
    for g in GROUPS:
        rs = sorted(groups[g[0]], key=lambda r: -int(r['size']))
        big = [r for r in rs if int(r['size']) >= MIN_ROW]
        w('')
        w(f'## {g[0]} ({g[1]}): {g[2]}')
        w('')
        w(f'How to verify: {g[4]}')
        w('')
        w('| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |')
        w('|---|---|---|---:|---|---|---|---|---|')
        for r in big:
            cls = r['classes'].split()
            hint = [f for f, _ in sum((cls_files[c] for c in cls), collections.Counter()).most_common(2)]
            hint += [f for f in r['same_data'].split() if f not in hint][:2]
            ev = ', '.join(f'`{x}`' for x in r['sheet_names'].split()[:4]) or ', '.join(cls[:2])
            docs = ', '.join(d[:-3] for d in r['docs'].split())
            v = verdicts.get(r['addr'])
            tick, say = ('☑', f'**{v["verdict"]}**: {v["note"]}') if v else ('☐', '')
            w(f'| {tick} | `{r["addr"]}` | {r["label"]} | {int(r["size"]):,} | {r["status"]} | {ev} | {docs} '
              f'| {", ".join(hint)} | {say.replace("|", "/")} |')
        rest = len(rs) - len(big)
        if rest:
            w('')
            w(f'Plus {rest} smaller functions (under {MIN_ROW} bytes) in '
              '`MOO3_RE/out/function_coverage.tsv`; check them with their callers above.')
    w('')
    open(out, 'w', encoding='utf-8', newline='\n').write('\n'.join(L))
    for g in GROUPS:
        rs = groups[g[0]]
        print(g[0], g[1], len(rs), sum(1 for r in rs if int(r['size']) >= MIN_ROW), sum(int(r['size']) for r in rs))


if __name__ == '__main__':
    main()
