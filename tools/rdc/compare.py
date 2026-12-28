"""Run after cargo build --release -p ritsu-desktop --example rdc_bench.

Pass the executable and a local linked-*.jsonl snapshot. The scratch directory
contains only a synthetic sorted text fixture, no media, scores or file hashes.
Needs Python with SQLite FTS5 trigram support. Peak memory is Windows-only.
"""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile


def fixture(snapshot, folder):
    with snapshot.open("rb") as f:
        next(f)
        rows = [json.loads(row) for row in f if row.strip()]
    if len(rows) != 424:
        raise ValueError("This comparison expects 424 source rows")
    keys = [[r[k] for k in ("title", "artist", "creator", "version")] for r in rows]
    ordered = lambda row: tuple(v.lower() for v in row)
    keys.sort(key=ordered)
    keys = sorted([[r[0] + " " + str(i), *r[1:]] for i in range(100) for r in keys],
                  key=ordered)
    (folder / "seed.json").write_text(json.dumps(keys), encoding="utf-8")


def compare(exe, snapshot):
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        fixture(snapshot, folder)
        commands = {"RDC": [exe], "SQLite": [sys.executable, Path(__file__).with_name("sqlite_reference.py")]}
        for n in (42400, 424000, 10000000):
            reads = {key: [] for key in commands}
            expected = None
            for i in range(8):
                mode = "read" if i else "build"
                for key in (commands if i % 2 == 0 else reversed(commands)):
                    line = subprocess.check_output([*commands[key], folder, str(n), mode], text=True)
                    data = list(map(float, line.split()[1:]))
                    if not i:
                        ms, base, peak, size = data
                        print(n, key, "build ms / extra MiB / disk MiB", ms, (peak-base)/2**20, size/2**20)
                        continue
                    signature = tuple(data[j] for j in (5, 6, 8, 9, 11, 12, 14))
                    if expected is not None and expected != signature:
                        raise ValueError("Different query counts, ID sums or page checks")
                    expected = signature
                    reads[key].append((data[0], (data[3]-data[2])/2**20, data[1], data[4], data[7], data[10]))
            for key, values in reads.items():
                print(n, key, "open ms / extra MiB / jump ms / night, love, absentxyz ms",
                      *(round(statistics.median(col), 4) for col in zip(*values)))


if __name__ == "__main__":
    compare(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
