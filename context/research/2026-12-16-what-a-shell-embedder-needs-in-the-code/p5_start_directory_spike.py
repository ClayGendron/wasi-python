"""Spike: a utilities guest that enters the directory PWD names at start, run as a stored module."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import errno, os
os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import sys
import wasiverse
from wasiverse import Mount, Stat

WASM = open(sys.argv[1], "rb").read()
FILES = {"/work/data.txt": b"abc\n", "/top.txt": b"xyz\n", "/work/sub/deep.txt": b"123\n"}

class Rec:
    def __init__(self): self.seen = []
    def _dir(self, p):
        pre = "/" if p == "/" else p + "/"
        return p == "/" or any(k.startswith(pre) for k in FILES)
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in FILES: return Stat("file", len(FILES[path]), 0)
        if self._dir(path): return Stat("dir")
        raise FileNotFoundError(errno.ENOENT, "no such file", path)
    def list(self, path):
        self.seen.append(("list", path))
        pre = "/" if path == "/" else path + "/"
        names = sorted({k[len(pre):].split("/")[0] for k in FILES if k.startswith(pre)})
        return [(n, "file" if pre + n in FILES else "dir") for n in names]
    def read(self, path):
        self.seen.append(("read", path))
        if path not in FILES: raise FileNotFoundError(errno.ENOENT, "no such file", path)
        return FILES[path]

def go(label, argv, env):
    r = Rec()
    d = wasiverse.run_wasm(WASM, argv, mounts=[Mount(r, "/")], env=env)
    print(f"--- {label}\n    exit {d.exit_code} trapped {d.trapped} stdout {d.stdout!r} stderr {d.stderr!r}\n    provider: {r.seen}")

go("rev data.txt, PWD=/work", ["rev", "data.txt"], {"PWD": "/work"})
go("rev sub/deep.txt, PWD=/work", ["rev", "sub/deep.txt"], {"PWD": "/work"})
go("rev ../top.txt, PWD=/work", ["rev", "../top.txt"], {"PWD": "/work"})
go("rev /top.txt (absolute), PWD=/work", ["rev", "/top.txt"], {"PWD": "/work"})
go("realpath ., PWD=/work/sub", ["realpath", "."], {"PWD": "/work/sub"})
go("rev data.txt, no PWD", ["rev", "data.txt"], {})
go("rev data.txt, PWD=/nowhere", ["rev", "data.txt"], {"PWD": "/nowhere"})
go("rev data.txt, PWD=/work/data.txt (a file)", ["rev", "data.txt"], {"PWD": "/work/data.txt"})
go("rev data.txt, PWD=work (relative: ignored)", ["rev", "data.txt"], {"PWD": "work"})
