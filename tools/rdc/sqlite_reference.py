import sqlite3, json, ctypes, sys, time
from pathlib import Path
p = Path(sys.argv[1])
n = int(sys.argv[2])
db = p / f'catalogue-{n}.sqlite'

def ram():
    m = (ctypes.c_size_t * 12)()
    m[0] = ctypes.sizeof(m)
    assert ctypes.WinDLL('psapi.dll').GetProcessMemoryInfo(ctypes.c_void_p(-1), ctypes.byref(m), ctypes.sizeof(m))
    return m[1]

def ms(t):
    return round((time.perf_counter() - t) * 1000, 4)
base = ram()
if sys.argv[3] == 'build':
    keys = json.loads((p / 'seed.json').read_text())
    assert not db.exists()
    t = time.perf_counter()
    c = sqlite3.connect(db)
    c.executescript("pragma synchronous=FULL;\n create table names(id integer primary key,title,artist,creator,version);\n create virtual table ft using fts5(title,artist,creator,version,tokenize='trigram');\n create table maps(pos integer primary key,doc integer not null);\n create index doc_index on maps(doc,pos);")
    for i, key in enumerate(keys):
        c.execute('insert into names values(?,?,?,?,?)', [i, *key])
        c.execute('insert into ft(rowid,title,artist,creator,version) values(?,?,?,?,?)', [i, *[x.lower() for x in key]])
        c.execute('with recursive ids(i) as (values(?) union all select i+1 from ids where i+1<?) insert into maps select i,? from ids', (i * n // len(keys), (i + 1) * n // len(keys), i))
    c.commit()
    c.close()
    print('build', ms(t), base, ram(), db.stat().st_size)
else:
    t = time.perf_counter()
    c = sqlite3.connect('file:' + db.as_posix() + '?mode=ro', uri=True)

    def page(pos):
        a = c.execute('select pos,title,artist,creator,version from maps join names on doc=names.id where pos>=? order by pos limit 100', (pos,)).fetchall()
        assert len(a) == 100 and a[-1][0] == pos + 99
        return a
    a = page(0)
    first = ms(t)
    initial = ram()
    check = len(a[0][1].encode())
    t = time.perf_counter()
    for pos in (n // 2, n - 100):
        check += page(pos)[99][0]
    out = ['read', first, ms(t) / 2, base, initial]
    for term in ['night', 'love', 'absentxyz']:
        t = time.perf_counter()
        hits = []
        for doc, in c.execute('select rowid from ft where ft match ? order by rowid', (term,)):
            hits.extend((i for i, in c.execute('select pos from maps where doc=? order by pos limit ?', (doc, 100 - len(hits)))))
            if len(hits) >= 100:
                break
        out.extend((ms(t), len(hits), sum(hits)))
    print(*out, ram(), check)
