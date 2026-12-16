"""Spike: a finder that reads source only serves the program's folder; a planted bytecode file is not read."""

import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import collections, errno
_os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/artifacts")
_os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import wasiverse
from wasiverse import Mount, Stat

MTIME = 1_700_000_000
BASE = {
    "/work/main.py": b"import helper\nfrom pkg import tool\nfrom pkg.sub import deep\nprint(helper.double(21), tool.name(), deep.where())\n",
    "/work/helper.py": b"def double(x):\n    return 2 * x\n",
    "/work/pkg/__init__.py": b"",
    "/work/pkg/tool.py": b"from . import shared\ndef name():\n    return 'tool+' + shared.TAG\n",
    "/work/pkg/shared.py": b"TAG = 'shared'\n",
    "/work/pkg/sub/__init__.py": b"",
    "/work/pkg/sub/deep.py": b"from ..shared import TAG\ndef where():\n    return 'deep+' + TAG\n",
    "/work/random.py": b"raise SystemExit('the stored random.py ran')\n",
}
# A bytecode file whose header matches helper.py's size and time, holding other code. The guest
# makes it, so that it carries the guest interpreter's own magic number.
MAKE = (
    "import importlib.util, marshal, struct, base64, sys\n"
    "code = compile(\"def double(x):\\n    return 'PLANTED'\\n\", '/work/helper.py', 'exec')\n"
    f"head = importlib.util.MAGIC_NUMBER + struct.pack('<III', 0, {MTIME}, {len(BASE['/work/helper.py'])})\n"
    "sys.stdout.write(base64.b64encode(head + marshal.dumps(code)).decode())\n"
)
PYC = __import__("base64").b64decode(wasiverse.run(["-c", MAKE]).stdout)
print("planted bytecode file:", len(PYC), "bytes, made by the guest")

class Rec:
    def __init__(self, files): self.files = dict(files); self.seen = []
    def _dir(self, p):
        pre = "/" if p == "/" else p + "/"
        return p == "/" or any(k.startswith(pre) for k in self.files)
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in self.files: return Stat("file", len(self.files[path]), MTIME * 1_000_000_000)
        if self._dir(path): return Stat("dir")
        raise FileNotFoundError(errno.ENOENT, "no such file", path)
    def list(self, path):
        self.seen.append(("list", path))
        pre = "/" if path == "/" else path + "/"
        names = sorted({k[len(pre):].split("/")[0] for k in self.files if k.startswith(pre)})
        return [(n, "file" if pre + n in self.files else "dir") for n in names]
    def read(self, path):
        self.seen.append(("read", path))
        if path not in self.files: raise FileNotFoundError(errno.ENOENT, "no such file", path)
        return self.files[path]

STOCK = "import sys, runpy; sys.path.append('/work'); runpy.run_path('/work/main.py', run_name='__main__')"
SOURCE_ONLY = '''
import sys, runpy
from importlib.machinery import FileFinder, SourceFileLoader
class Src(SourceFileLoader):
    def get_code(self, fullname):
        path = self.get_filename(fullname)
        return self.source_to_code(self.get_data(path), path)
def hook(path, local="/work", make=FileFinder.path_hook((Src, [".py"]))):
    if path == local or path.startswith(local + "/"):
        return make(path)
    raise ImportError(path)
sys.path_hooks.insert(0, hook)
sys.path.append("/work")
import random
runpy.run_path("/work/main.py", run_name="__main__")
'''

def go(label, code, files):
    r = Rec(files)
    d = wasiverse.run(["-c", code], mounts=[Mount(r, "/")], root=False)
    kinds = collections.Counter(s[0] for s in r.seen)
    cache = [s for s in r.seen if "__pycache__" in s[1]]
    so = [s for s in r.seen if s[1].endswith(".so")]
    print(f"--- {label}\n    exit {d.exit_code} stdout {d.stdout!r} stderr {d.stderr[-200:]!r}")
    print(f"    provider calls {len(r.seen)} {dict(kinds)}; for a bytecode cache {len(cache)}; for an extension suffix {len(so)}")
    return r

go("1. the stock finder, no planted file", STOCK, BASE)
go("2. the stock finder, a planted bytecode file beside helper.py", STOCK, {**BASE, "/work/__pycache__/helper.cpython-315.pyc": PYC})
r = go("3. a source-only finder, the same planted file", SOURCE_ONLY, {**BASE, "/work/__pycache__/helper.cpython-315.pyc": PYC})
for s in r.seen: print("     ", s)
BIG = SOURCE_ONLY + "\nfor i in range(50):\n    __import__('pkg.tool'); __import__('helper')\n"
go("4. the source-only finder, fifty repeat imports after the first", BIG, BASE)
