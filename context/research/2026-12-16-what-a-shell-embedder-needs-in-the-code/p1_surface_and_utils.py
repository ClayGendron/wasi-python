"""Probes of wasiverse at 923fbb2: working directory, catalogue, async, stdin."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import asyncio, inspect, os, pathlib, sys, tomllib
import wasiverse
from wasiverse import Mount, Stat

ROOT = REPO
UTILS = (ROOT / "guests/utils/target/wasm32-wasip1/release").glob("*.wasm")
UTILS = next(iter(UTILS)).read_bytes()

FILES = {"/work/data.txt": b"abc\ndef\n", "/top.txt": b"top\n"}

class Rec:
    def __init__(self): self.seen = []
    def _dir(self, p):
        pre = p.rstrip("/") + "/"
        return p == "/" or any(k.startswith(pre) for k in FILES)
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in FILES: return Stat("file", len(FILES[path]))
        if self._dir(path): return Stat("dir")
        raise FileNotFoundError(path)
    def list(self, path):
        self.seen.append(("list", path))
        pre = "/" if path == "/" else path + "/"
        return sorted({k[len(pre):].split("/")[0] for k in FILES if k.startswith(pre)})
    def read(self, path):
        self.seen.append(("read", path))
        return FILES[path]

def show(label, done, rec=None):
    print(f"--- {label}")
    print("exit", done.exit_code, "trapped", done.trapped)
    print("stdout", done.stdout[:300])
    print("stderr", done.stderr[:300])
    if rec is not None: print("provider saw", rec.seen)

print("== A. public names about the catalogue")
print(sorted(n for n in dir(wasiverse) if not n.startswith("_") and any(w in n.lower() for w in ("catalog", "program", "manual"))))
print("run_wasm_async" in dir(wasiverse), "<- run_wasm_async exists")
print("cwd" in inspect.signature(wasiverse.run).parameters, "<- run() takes cwd")
print("cwd" in inspect.signature(wasiverse.run_wasm).parameters, "<- run_wasm() takes cwd")

print("== B. utils guest, mount at /, relative operand, no PWD")
r = Rec(); show("rev data.txt", wasiverse.run_wasm(UTILS, ["rev", "data.txt"], mounts=[Mount(r, "/")]), r)
r = Rec(); show("rev /work/data.txt", wasiverse.run_wasm(UTILS, ["rev", "/work/data.txt"], mounts=[Mount(r, "/")]), r)
r = Rec(); show("rev top.txt", wasiverse.run_wasm(UTILS, ["rev", "top.txt"], mounts=[Mount(r, "/")]), r)
print("== C. same, PWD=/work in env")
r = Rec(); show("PWD=/work rev data.txt", wasiverse.run_wasm(UTILS, ["rev", "data.txt"], mounts=[Mount(r, "/")], env={"PWD": "/work"}), r)
r = Rec(); show("PWD=/work realpath .", wasiverse.run_wasm(UTILS, ["realpath", "."], mounts=[Mount(r, "/")], env={"PWD": "/work"}), r)
r = Rec(); show("PWD=/work realpath data.txt", wasiverse.run_wasm(UTILS, ["realpath", "data.txt"], mounts=[Mount(r, "/")], env={"PWD": "/work"}), r)

print("== D. --help of a utility")
show("rev --help", wasiverse.run_wasm(UTILS, ["rev", "--help"]))
show("du --help", wasiverse.run_wasm(UTILS, ["du", "--help"]))

print("== E. stdin as an iterator")
try:
    wasiverse.run_wasm(UTILS, ["rev"], stdin=iter([b"ab\n"]))
except Exception as e:
    print(type(e).__name__, e)
show("rev < bytes", wasiverse.run_wasm(UTILS, ["rev"], stdin=b"ab\ncd\n"))

print("== F. sync run_wasm with an async provider")
class ARec(Rec):
    async def stat(self, path): return Rec.stat(self, path)
    async def list(self, path): return Rec.list(self, path)
    async def read(self, path): return Rec.read(self, path)
r = ARec()
try:
    show("async provider, sync run_wasm", wasiverse.run_wasm(UTILS, ["rev", "/work/data.txt"], mounts=[Mount(r, "/")]), r)
except Exception as e:
    print(type(e).__name__, str(e)[:300])
async def inside_loop():
    r = ARec()
    try:
        show("async provider, sync run_wasm inside a running loop", wasiverse.run_wasm(UTILS, ["rev", "/work/data.txt"], mounts=[Mount(r, "/")]), r)
    except Exception as e:
        print(type(e).__name__, str(e)[:300])
asyncio.run(inside_loop())

print("== G. catalogue parses per call of a program that is not installed")
os.environ["WASIVERSE_ARTIFACTS"] = "/nonexistent-store"
calls = {"n": 0}
real = tomllib.loads
def counting(s, *a, **k):
    calls["n"] += 1
    return real(s, *a, **k)
tomllib.loads = counting
for i in range(3):
    try:
        wasiverse.run(["x"], program="rev")
    except Exception as e:
        err = f"{type(e).__name__}: {str(e)[:140]}"
print("tomllib.loads calls in 3 runs:", calls["n"]); print(err)
tomllib.loads = real
