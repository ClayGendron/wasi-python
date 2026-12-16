"""Probes of the Python guest on wasiverse at 923fbb2: working directory and an async provider at /."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import asyncio, os, pathlib
os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/artifacts")
os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
pathlib.Path(os.environ["WASIVERSE_CACHE"]).mkdir(parents=True, exist_ok=True)
os.chmod(os.environ["WASIVERSE_CACHE"], 0o700)
import wasiverse
from wasiverse import Mount, Stat

FILES = {
    "/work/data.txt": b"abc\ndef\n",
    "/work/s.py": b"import os, sys\nprint(sys.argv)\nprint(os.getcwd())\nprint(open('data.txt').read())\n",
}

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

class ARec(Rec):
    async def stat(self, path): return Rec.stat(self, path)
    async def list(self, path): return Rec.list(self, path)
    async def read(self, path): return Rec.read(self, path)

def show(label, done, rec=None):
    print(f"--- {label}")
    print("exit", done.exit_code, "trapped", done.trapped)
    print("stdout", done.stdout[:400])
    print("stderr", done.stderr[-400:])
    if rec is not None:
        print("provider saw", [s for s in rec.seen if not s[1].startswith(("/usr", "/tmp"))][:12])

r = Rec()
show("python -c getcwd + relative open, mount at /",
     wasiverse.run(["-c", "import os\nprint(os.getcwd())\ntry:\n    print(open('data.txt').read())\nexcept OSError as e:\n    print('ERR', e)\n"],
                   mounts=[Mount(r, "/")], root=False, env={"PWD": "/work"}), r)
r = Rec()
show("python -c chdir then relative open",
     wasiverse.run(["-c", "import os\nos.chdir('/work')\nprint(os.getcwd())\nprint(open('data.txt').read())\n"],
                   mounts=[Mount(r, "/")], root=False), r)
r = Rec()
show("python /work/s.py a b (script from the mount)",
     wasiverse.run(["/work/s.py", "a", "b"], mounts=[Mount(r, "/")], root=False), r)

async def main():
    r = ARec()
    done = await wasiverse.run_async(["-c", "print(open('/work/data.txt').read())"], program="python3",
                                     mounts=[Mount(r, "/")], root=False)
    show("run_async, program=python3, async provider at /", done, r)
    show("python3 --version", await wasiverse.run_async(["--version"], program="python3"))
asyncio.run(main())
print("stats", wasiverse.stats())
