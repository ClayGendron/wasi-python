"""Fetch the Python guest set of the v0.1.8 release into build/artifacts, checked by SHA-256."""
import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import hashlib, pathlib, tarfile, urllib.request
url = "https://github.com/ClayGendron/wasi-python/releases/download/v0.1.8/wasi-python-0.1.8-wasm32-wasip1.tar.xz"
want = "643b8c25f532ddfdeb078aba2f23082a8d26847ec0f0852e14e8188296f3a332"
out_dir = pathlib.Path("build/artifacts")
out_dir.mkdir(parents=True, exist_ok=True)
tb = pathlib.Path("build/wasi-python-0.1.8-wasm32-wasip1.tar.xz")
urllib.request.urlretrieve(url, tb)
got = hashlib.sha256(tb.read_bytes()).hexdigest()
assert got == want, f"SHA-256 mismatch: got {got}, want {want}"
with tarfile.open(tb, "r:xz") as tf:
    for m in tf.getmembers():
        parts = pathlib.PurePosixPath(m.name).parts
        if len(parts) <= 1 or m.isdir() or ".." in parts or m.issym() or m.islnk():
            continue
        dest = out_dir.joinpath(*parts[1:])
        dest.parent.mkdir(parents=True, exist_ok=True)
        f = tf.extractfile(m)
        if f is not None:
            dest.write_bytes(f.read())
print("FETCH-DONE", sorted(p.name for p in out_dir.iterdir())[:12])
