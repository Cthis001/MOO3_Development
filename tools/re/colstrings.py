# Join spreadsheet file/table/column names with the strings each function references (functions.tsv).
# Usage: python colstrings.py Spreadsheets.mob out/functions.tsv out/col_strings.tsv
import sys,re,zipfile,collections
mob,ftsv,outp=sys.argv[1:4]
names=collections.defaultdict(set)
z=zipfile.ZipFile(mob)
for n in z.namelist():
    if not n.lower().endswith('.txt'): continue
    f=n.split('/')[-1]
    names[f].add('file '+f); names[f[:-4]].add('file '+f)
    table=None
    for line in z.read(n).decode('latin1').splitlines():
        c=[x.strip() for x in line.split('\t')]
        if c[0]=='TableStart':
            table=next((x for x in c[1:] if x),'?'); names[table].add('table %s/%s'%(f[:-4],table))
        elif c[0]=='ColumnHeadingsStart':
            for h in c[1:]:
                if len(h)>2: names[h].add('col %s/%s'%(f[:-4],table))
used=collections.defaultdict(set)
for line in open(ftsv,encoding='utf-8'):
    p=line.rstrip('\n').split('\t')
    if len(p)<5 or not re.match(r'^[0-9a-f]{8}$',p[0]): continue
    for s in p[4].split(' | '):
        s=s.strip()
        if s in names and not s.isdigit(): used[s].add(p[1]+'@'+p[0])
with open(outp,'w',encoding='utf-8') as o:
    for s in sorted(used):
        o.write('%s\t%s\t%s\n'%(s,'; '.join(sorted(names[s]))[:300],' '.join(sorted(used[s]))[:400]))
print(len(used),'spreadsheet names referenced as strings')
