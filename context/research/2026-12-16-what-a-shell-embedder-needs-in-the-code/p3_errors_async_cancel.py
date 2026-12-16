"""Probes of wasiverse at 923fbb2: errno from a provider, cancel, and a sync call with an async provider."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import asyncio, errno, os, warnings
os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/artifacts")
os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import wasiverse
from wasiverse import Mount, Stat

FILES = {"/work/data.txt": b"abc\n"}
class Rec:
    def __init__(self): self.seen = []
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in FILES: return Stat("file", len(FILES[path]))
        if path in ("/", "/work"): return Stat("dir")
        raise FileNotFoundError(errno.ENOENT, "no such file", path)
    def list(self, path):
        self.seen.append(("list", path)); return ["work"] if path == "/" else ["data.txt"]
    def read(self, path):
        self.seen.append(("read", path))
        if path not in FILES: raise FileNotFoundError(errno.ENOENT, "no such file", path)
        return FILES[path]
class ARec(Rec):
    async def stat(self, path): return Rec.stat(self, path)
    async def list(self, path): return Rec.list(self, path)
    async def read(self, path): return Rec.read(self, path)

CODE = "try:\n    open('/work/none.txt')\nexcept OSError as e:\n    print(type(e).__name__, e.errno)\n"
d = wasiverse.run(["-c", CODE], mounts=[Mount(Rec(), "/")], root=False)
print("1. provider raises FileNotFoundError(ENOENT) ->", d.stdout, d.stderr[-200:])

with warnings.catch_warnings(record=True) as w:
    warnings.simplefilter("always")
    r = ARec()
    try:
        d = wasiverse.run(["-c", "print(open('/work/data.txt').read())"], mounts=[Mount(r, "/")], root=False)
        print("2. sync run(), async provider -> exit", d.exit_code, d.stdout, d.stderr[-160:], "saw", r.seen)
    except Exception as e:
        print("2. sync run(), async provider ->", type(e).__name__, str(e)[:200])
    print("   warnings:", [str(x.message)[:80] for x in w])

async def main():
    task = asyncio.ensure_future(wasiverse.run_async(["-c", "while True: pass"], deadline_s=120))
    await asyncio.sleep(0.5)
    task.cancel()
    try:
        await task
        print("3. cancel -> returned normally")
    except asyncio.CancelledError:
        print("3. cancel -> CancelledError")
    print("   stats after cancel:", {k: v for k, v in wasiverse.stats().items() if k in ("sessions_open", "tool_threads_running")})
    d = await wasiverse.run_async(["-c", "import sys; print(sys.stdin.read().upper())"], stdin=b"piped\n")
    print("4. stdin bytes ->", d.stdout)
asyncio.run(main())
