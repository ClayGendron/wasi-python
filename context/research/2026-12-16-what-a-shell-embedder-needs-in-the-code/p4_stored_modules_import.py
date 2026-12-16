"""Probes of the Python guest on wasiverse at 923fbb2: one stored file imports another through a mount."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import asyncio, collections, errno, os
os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/artifacts")
os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import wasiverse
from wasiverse import Mount, Stat

BASE = {
    "/work/main.py": b"import helper\nfrom pkg import tool\nfrom pkg.sub import deep\nprint(helper.double(21), tool.name(), deep.where())\n",
    "/work/helper.py": b"def double(x):\n    return 2 * x\n",
    "/work/pkg/__init__.py": b"",
    "/work/pkg/tool.py": b"from . import shared\ndef name():\n    return 'tool+' + shared.TAG\n",
    "/work/pkg/shared.py": b"TAG = 'shared'\n",
    "/work/pkg/sub/__init__.py": b"",
    "/work/pkg/sub/deep.py": b"from ..shared import TAG\ndef where():\n    return 'deep+' + TAG\n",
    "/lib/other.py": b"VALUE = 7\n",
    "/work/uses_other.py": b"import other\nprint(other.VALUE)\n",
    "/work/np.py": b"import numpy as np\nimport helper\nprint(helper.double(int(np.arange(4).sum())))\n",
}

class Rec:
    """Read-only path provider over a dict that records every call."""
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

class RW(Rec):
    """The same, writable: records what the guest writes."""
    def write(self, path, data): self.seen.append(("write", path)); self.files[path] = bytes(data)
    def mkdir(self, path): self.seen.append(("mkdir", path)); self.files[path + "/.keep"] = b""
    def remove(self, path): self.seen.append(("remove", path)); self.files.pop(path, None)
    def rmdir(self, path): self.seen.append(("rmdir", path))
    def rename(self, src, dst): self.seen.append(("rename", src, dst)); self.files[dst] = self.files.pop(src)

def show(label, done, rec):
    mine = [s for s in rec.seen if not s[1].startswith(("/usr", "/tmp"))]
    kinds = collections.Counter(s[0] for s in mine)
    print(f"--- {label}")
    print("exit", done.exit_code, "stdout", done.stdout[:200], "stderr", done.stderr[-300:])
    print("provider calls:", len(mine), dict(kinds), "files:", done.files.calls if done.files else None)
    return mine


def step(label, make, *args, **kw):
    r = make(BASE)
    kw["mounts"] = [Mount(r, "/", writable=isinstance(r, RW))] if isinstance(r, RW) else [Mount(r, "/")]
    try:
        done = wasiverse.run(*args, root=False, **kw)
    except Exception as exc:
        print(f"--- {label}\nRAISED {type(exc).__name__}: {exc}")
        return [], r
    return show(label, done, r), r

mine, _ = step("1. python /work/main.py: sibling module, package, relative imports (read-only mount)", Rec, ["/work/main.py"])
for s in mine: print("   ", s)
mine, _ = step("2. the same on a writable mount", RW, ["/work/main.py"])
step("3. python -c 'import helper' with no working directory", Rec, ["-c", "import helper; print(helper.double(4))"])
step("4. python -c 'import helper' with import_path=['/work']", Rec, ["-c", "import helper; print(helper.double(4))"], import_path=["/work"])
step("5. python /work/uses_other.py with PYTHONPATH=/lib in env", Rec, ["/work/uses_other.py"], env={"PYTHONPATH": "/lib"})
step("6. python -m helper with import_path=['/work']", Rec, ["-m", "helper"], import_path=["/work"])
step("7. a stored module beside numpy", Rec, ["/work/np.py"])
step("8. sys.path and sys.flags as the guest sees them", Rec, ["-c", "import sys; print(sys.path, sys.flags.safe_path, sys.flags.isolated, sys.flags.no_site, sys.flags.dont_write_bytecode, sys.argv)"])
step("8b. sys.path under a script", Rec, ["/work/helper.py"])
WORK = "import sys; sys.path.insert(0, '/work'); import runpy; runpy.run_path('/work/main.py', run_name='__main__')"
mine, r = step("9. workaround: the guest adds /work to sys.path itself (read-only mount)", Rec, ["-c", WORK])
print("   distinct paths asked:", len({s[1] for s in mine}))
for s in mine: print("   ", s)
mine, r = step("10. the same workaround on a writable mount", RW, ["-c", WORK])
print("   written by the guest:", [s for s in mine if s[0] in ("write", "mkdir", "rename", "remove")])
for s in mine: print("   ", s)

ZIPAPP = "import sys; sys.path.insert(0, '/work'); import helper, pkg.tool; print(helper.__file__, helper.__cached__ if hasattr(helper,'__cached__') else None, sys.dont_write_bytecode)"
mine, r = step("11. where an imported module says it lives", Rec, ["-c", ZIPAPP])
BIG = "import sys; sys.path.insert(0, '/work'); import helper\nfor i in range(50): __import__('pkg.tool')\nprint('ok')"
mine, r = step("12. fifty repeat imports cost no further provider call", Rec, ["-c", BIG])
