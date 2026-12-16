"""Which names `import pandas` looks for in a folder placed last on the import path, on both Python binaries and from a starting image, and whether a stored file under one of them is imported."""

import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import errno
_os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/artifacts")
_os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import wasiverse
from wasiverse import Mount, Stat

class Rec:
    def __init__(self, files): self.files = dict(files); self.seen = []
    def _dir(self, p):
        pre = "/" if p == "/" else p + "/"
        return p == "/" or any(k.startswith(pre) for k in self.files)
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in self.files: return Stat("file", len(self.files[path]), 1_700_000_000_000_000_000)
        if self._dir(path): return Stat("dir")
        raise FileNotFoundError(errno.ENOENT, "no such file", path)
    def list(self, path):
        self.seen.append(("list", path))
        if not self._dir(path): raise FileNotFoundError(errno.ENOENT, "no such file", path)
        pre = "/" if path == "/" else path + "/"
        names = sorted({k[len(pre):].split("/")[0] for k in self.files if k.startswith(pre)})
        return [(n, "file" if pre + n in self.files else "dir") for n in names]
    def read(self, path):
        self.seen.append(("read", path))
        if path not in self.files: raise FileNotFoundError(errno.ENOENT, "no such file", path)
        return self.files[path]

# The guest's own code records every top-level name asked of the folder: a finder placed last.
SPY = (
    "import sys\n"
    "class Spy:\n"
    "    asked = []\n"
    "    @classmethod\n"
    "    def find_spec(cls, name, path=None, target=None):\n"
    "        if path is None: cls.asked.append(name)\n"
    "        return None\n"
    "sys.meta_path.append(Spy)\n"
    "sys.path.append('/work')\n"
    "import pandas\n"
    "print(len(Spy.asked), sorted(set(Spy.asked)))\n"
)
BASE = {"/work/keep.txt": b"x\n"}

def go(label, code, files=BASE, **kw):
    r = Rec(files)
    try:
        d = wasiverse.run(["-c", code], mounts=[Mount(r, "/")], **kw)
    except Exception as exc:
        print(f"--- {label}\n    RAISED {type(exc).__name__}: {str(exc)[:300]}")
        return
    mine = [s for s in r.seen if s[1].startswith("/work")]
    print(f"--- {label}\n    exit {d.exit_code} stdout {d.stdout[:900]!r} stderr {d.stderr[-200:]!r}")
    print(f"    provider calls under /work: {len(mine)}")

go("1. plain binary: names asked of the folder during import pandas", SPY, snapshot=False)
go("2. snapshot binary: the same", SPY, snapshot=True)
try:
    image = wasiverse.make_snapshot("import pandas")
    go("3. a starting image made by `import pandas`: the same", SPY, snapshot=image)
except Exception as exc:
    print(f"--- 3. RAISED {type(exc).__name__}: {str(exc)[:300]}")
stored = {**BASE, "/work/pyarrow.py": b"print('STORED pyarrow imported')\n", "/work/random.py": b"raise SystemExit('STORED random ran')\n"}
PLAIN = "import sys\nsys.path.append('/work')\nimport pandas, random\nprint(random.__file__)\n"
go("4. plain binary, stored /work/pyarrow.py and /work/random.py", PLAIN, files=stored, snapshot=False)
go("5. snapshot binary, the same", PLAIN, files=stored, snapshot=True)
