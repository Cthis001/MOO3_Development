# Build a per-spreadsheet usage report (markdown) from col_strings.tsv + tag_usage.tsv.
# Usage: python colreport.py Spreadsheets.mob out/col_strings.tsv out/tag_usage.tsv > report.md
import sys,zipfile,collections,re
mob,cs,tu=sys.argv[1:4]
tables=collections.OrderedDict(); cols=collections.defaultdict(set)
z=zipfile.ZipFile(mob)
for n in sorted(z.namelist(),key=str.lower):
    if not n.lower().endswith('.txt'): continue
    f=n.split('/')[-1][:-4]; tables[f]=[]; t=None
    for line in z.read(n).decode('latin1').splitlines():
        c=[x.strip() for x in line.split('\t')]
        if c[0]=='TableStart':
            t=next((x for x in c[1:] if x),'?'); tables[f].append(t)
        elif c[0]=='ColumnHeadingsStart':
            for h in c[1:]:
                if h: cols[(f,t)].add(h)
seen_t=collections.defaultdict(set); seen_c=collections.defaultdict(set); fns=collections.defaultdict(set)
for line in open(cs,encoding='utf-8'):
    s,where,funcs=line.rstrip('\n').split('\t')
    for w in where.split('; '):
        k,_,ft=w.partition(' ')
        if k=='table': f,_,t=ft.partition('/'); seen_t[f].add(t)
        elif k=='file': seen_t[ft[:-4] if ft.endswith('.txt') else ft].add('*file*')
        elif k=='col': f,_,t=ft.partition('/'); seen_c[(f,t)].add(s)
        if k in('table','file'):
            f=ft.split('/')[0].replace('.txt','')
            for fn in funcs.split(): fns[f].add(fn.split('@')[1].lstrip('0'))
for line in open(tu,encoding='utf-8'):
    tag,where,funcs=line.rstrip('\n').split('\t')
    for w in where.split('; '):
        k,_,ft=w.partition(' '); f,_,t=ft.partition('/')
        if k=='col': seen_c[(f,t)].add(tag.strip())
print('| Spreadsheet | Tables named in code | Loader function(s) | Tables never named in code |')
print('|---|---|---|---|')
for f,ts in tables.items():
    named=[t for t in ts if t in seen_t[f]]
    missing=[t for t in ts if t not in seen_t[f]]
    lf=', '.join('`0x%s`'%a for a in sorted(fns[f])[:3]) or '-'
    miss=', '.join(missing[:8])+(' ...(+%d)'%(len(missing)-8) if len(missing)>8 else '')
    print('| %s | %d of %d | %s | %s |'%(f,len(named),len(ts),lf,miss or '-'))
