"""Regression checks for default disk caching, embedded catalog resolution, and >1 GiB memory."""

from __future__ import annotations

import shutil
from pathlib import Path

import pytest
import wasiverse
from wasiverse import _artifacts, _native
from wasiverse._process import process

from tests_wasiverse._fixtures import _wasiverse_test_env, artifacts_ready
from tests_wasiverse._stored_modules import run_wasm_both

__all__ = ["_wasiverse_test_env", "artifacts_ready"]

REPO_ROOT = Path(__file__).resolve().parent.parent
GUESTS_DIR = REPO_ROOT / "build" / "guests"


def _minimal_wasm_with_initial_pages(pages: int) -> bytes:
    """Encode a minimal valid WASI command module requesting `pages` initial 64 KiB memory pages."""

    def uleb(n: int) -> bytes:
        out = bytearray()
        while True:
            byte = n & 0x7F
            n >>= 7
            if n:
                out.append(byte | 0x80)
            else:
                out.append(byte)
                return bytes(out)

    def section(sec_id: int, payload: bytes) -> bytes:
        return bytes([sec_id]) + uleb(len(payload)) + payload

    # Type section: () -> ()
    type_sec = section(1, bytes([1, 0x60, 0x00, 0x00]))
    # Function section: 1 function of type 0
    func_sec = section(3, bytes([1, 0]))
    # Memory section: 1 memory with min=pages (no max)
    mem_sec = section(5, bytes([1, 0x00]) + uleb(pages))
    # Export section: export "memory" (mem 0) and "_start" (func 0)
    exp_mem = bytes([6]) + b"memory" + bytes([0x02, 0x00])
    exp_start = bytes([6]) + b"_start" + bytes([0x00, 0x00])
    export_sec = section(7, bytes([2]) + exp_mem + exp_start)
    # Code section: 1 empty body (0 locals, end)
    code_sec = section(10, bytes([1, 2, 0x00, 0x0B]))
    return b"\x00asm\x01\x00\x00\x00" + type_sec + func_sec + mem_sec + export_sec + code_sec


def test_default_disk_cache_enabled_when_env_unset(monkeypatch: pytest.MonkeyPatch) -> None:
    """When WASIVERSE_CACHE and WASI_PYTHON_CACHE are unset, NativeEngine uses default_cache_dir."""
    monkeypatch.delenv("WASIVERSE_CACHE", raising=False)
    monkeypatch.delenv("WASI_PYTHON_CACHE", raising=False)
    explicit_dir, disable_cache = _artifacts.resolve_cache_dir(None)
    assert explicit_dir is None
    assert disable_cache is False

    eng = _native.NativeEngine(cache_dir=explicit_dir, disable_cache=disable_cache)
    resolved = eng.cache_dir()
    assert resolved is not None and len(resolved) > 0

    disabled = _native.NativeEngine(cache_dir=None, disable_cache=True)
    assert disabled.cache_dir() is None


def test_embedded_catalog_resolves_aliases_artifact_store_layout_and_refuses_tamper(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """Non-Python catalog programs resolve from embedded manifest, aliases, and pinned SHA-256."""
    awk_src = GUESTS_DIR / "awk.wasm"
    utils_src = GUESTS_DIR / "wasiverse-utils.wasm"
    js_src = GUESTS_DIR / "js.wasm"
    if not (awk_src.is_file() and utils_src.is_file() and js_src.is_file()):
        pytest.skip("built guest binaries not present under build/guests/")

    # Stage an ArtifactStore layout (<root>/wasiverse-v0.1.0/<local_path>) with zero repo fallback.
    store_root = tmp_path / "store"
    for rel, src in (
        ("wasiverse-v0.1.0/awk/awk.wasm", awk_src),
        ("wasiverse-v0.1.0/utils/wasiverse-utils.wasm", utils_src),
        ("wasiverse-v0.1.0/js/js.wasm", js_src),
    ):
        dest = store_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)

    monkeypatch.setenv("WASIVERSE_ARTIFACTS", str(store_root))
    monkeypatch.setattr(_artifacts, "_REPO_ROOT", None)

    assert _artifacts.canonical_program_name("python3") == "python"
    assert _artifacts.canonical_program_name("node") == "js"
    assert _artifacts.canonical_program_name("jaq") == "jq"
    assert _artifacts.canonical_program_name("diff") == "utils"

    # Run canonical name ("awk"), multicall alias ("base64" -> utils), and host-door ("node").
    r_awk = wasiverse.run("awk", ["BEGIN { print 6 * 7 }"])
    assert r_awk.exit_code == 0 and r_awk.stdout == b"42\n"

    r_b64 = wasiverse.run("base64", [], stdin=b"hello")
    assert r_b64.exit_code == 0 and r_b64.stdout.strip() == b"aGVsbG8="

    r_node = wasiverse.run("node", ["-e", "console.log(21 * 2)"])
    assert r_node.exit_code == 0 and r_node.stdout.strip() == b"42"

    # Tampering a staged guest binary must fail pinned SHA-256 verification cleanly.
    tampered_awk = store_root / "wasiverse-v0.1.0/awk/awk.wasm"
    data = bytearray(tampered_awk.read_bytes())
    data[-1] ^= 0xFF
    tampered_awk.write_bytes(bytes(data))
    process()._pre_modules.clear()
    with pytest.raises(wasiverse.ArtifactsMissing):
        wasiverse.run("awk", ["BEGIN { print 1 }"])


def test_perl_program_mounts_stdlib_and_runs_from_catalog(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A run of perl uses perl-reactor.wasm and verifies + mounts perl-lib.zip."""
    perl_rx = GUESTS_DIR / "perl-reactor.wasm"
    perl_lib = GUESTS_DIR / "perl-lib.zip"
    if not (perl_rx.is_file() and perl_lib.is_file()):
        pytest.skip("built perl guest artifacts not present under build/guests/")

    store_root = tmp_path / "perl-store"
    for rel, src in (
        ("wasiverse-v0.1.0/perl/perl-reactor.wasm", perl_rx),
        ("wasiverse-v0.1.0/perl/perl-lib.zip", perl_lib),
    ):
        dest = store_root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dest)

    monkeypatch.setenv("WASIVERSE_ARTIFACTS", str(store_root))
    monkeypatch.setattr(_artifacts, "_REPO_ROOT", None)

    r = wasiverse.run("perl", ["-e", "use Cpanel::JSON::XS; print encode_json([6*7]);"])
    assert r.exit_code == 0 and not r.trapped and r.stdout == b"[42]"


def test_run_wasm_above_one_gib_routes_to_on_demand_engine() -> None:
    """Explicit memory_bytes between 1 GiB and 4 GiB (or None) bypasses the 1 GiB pooling cap."""
    # 16385 pages = 1,073,807,360 bytes (just above the 1 GiB pooling ceiling of 16384 pages).
    wasm_above_1gib = _minimal_wasm_with_initial_pages(16385)

    r_2gib = run_wasm_both(wasm_above_1gib, memory_bytes=2 * 1024**3)
    assert r_2gib.exit_code == 0 and r_2gib.trapped is None

    r_uncapped = run_wasm_both(wasm_above_1gib, memory_bytes=None)
    assert r_uncapped.exit_code == 0 and r_uncapped.trapped is None


def test_python_artifact_dir_discovers_artifact_store_layout(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """artifact_dir() and artifacts() discover <store>/<python_tag>/python layouts."""
    store = tmp_path / "store"
    py_dir = store / "wasiverse-v0.1.0" / "python"
    py_dir.mkdir(parents=True)
    (py_dir / "MANIFEST").write_text("python 3.15.2\n", encoding="utf-8")

    monkeypatch.setenv("WASIVERSE_ARTIFACTS", str(store))
    monkeypatch.delenv("WASI_PYTHON_ARTIFACTS", raising=False)
    monkeypatch.setattr(_artifacts, "_REPO_ROOT", None)
    monkeypatch.setattr(_artifacts, "_CHECKOUT_ARTIFACT_DIR", None)
    assert _artifacts.artifact_dir() == py_dir.resolve()
    assert wasiverse.artifacts().manifest == (py_dir / "MANIFEST").resolve()

    # Unset env vars must still fall back to default_artifacts_dir()/<python_tag>/python.
    monkeypatch.delenv("WASIVERSE_ARTIFACTS", raising=False)
    monkeypatch.setattr(_artifacts, "_default_store_dir", lambda: store.resolve())
    assert _artifacts.artifact_dir() == py_dir.resolve()
    assert wasiverse.artifacts().manifest == (py_dir / "MANIFEST").resolve()


def test_sync_sleep_enforces_deadline() -> None:
    """Synchronous wasiverse.run() bounds HostRequest::Sleep by deadline_s and reports deadline."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")
    res = wasiverse.run(
        "python",
        ["-c", "from time import sleep as _guest_sleep; _guest_sleep(10)"],
        deadline_s=0.15,
    )
    assert res.exit_code is None
    assert res.trapped == "deadline"


def test_readonly_grant_and_mount_raise_eperm_and_colon_allowed_on_posix(tmp_path: Path) -> None:
    """Read-only grants/mounts return EPERM; virtual mounts refuse ':', POSIX grants allow ':'."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")
    import os

    ro_dir = tmp_path / "ro"
    rw_dir = tmp_path / "rw"
    ro_dir.mkdir()
    rw_dir.mkdir()
    (ro_dir / "note.txt").write_text("hi", encoding="utf-8")

    class _RoProvider:
        def stat(self, p: str) -> wasiverse.Stat | wasiverse.Errno:
            if p == "/":
                return wasiverse.Stat("dir", 0, 0)
            if p == "/ok.txt":
                return wasiverse.Stat("file", 2, 0)
            return wasiverse.Errno.ENOENT

        def list(self, _p: str) -> list[tuple[str, str]]:
            return [("ok.txt", "file")]

        def read(self, p: str) -> bytes | wasiverse.Errno:
            return b"ok" if p == "/ok.txt" else wasiverse.Errno.ENOENT

    code = (
        "import errno\n"
        "for path in ('/ro/out.txt', '/virt/out.txt'):\n"
        "    try:\n"
        "        open(path, 'w').write('x')\n"
        "        raise SystemExit(10)\n"
        "    except PermissionError as e:\n"
        "        assert e.errno == errno.EPERM, (path, e.errno)\n"
        "assert open('/virt/ok.txt').read() == 'ok'\n"
        "try:\n"
        "    open('/virt/C:x')\n"
        "    raise SystemExit(11)\n"
        "except OSError as e:\n"
        "    assert e.errno == errno.EINVAL, e.errno\n"
    )
    if os.name != "nt":
        code += (
            "open('/rw/f:1.txt', 'w').write('yes')\nassert open('/rw/f:1.txt').read() == 'yes'\n"
        )
    res = wasiverse.run(
        "python",
        ["-c", code],
        grants=[
            wasiverse.Grant(ro_dir, "/ro", writable=False),
            wasiverse.Grant(rw_dir, "/rw", writable=True),
        ],
        mounts=[wasiverse.Mount(_RoProvider(), "/virt", writable=False)],
    )
    assert res.exit_code == 0, res.stderr


def test_builtin_stdlib_mounts_excluded_from_max_file_calls(tmp_path: Path) -> None:
    """Built-in Python stdlib mounts do not consume the caller's max_file_calls budget."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")
    data = tmp_path / "data"
    data.mkdir()
    (data / "f.txt").write_text("42", encoding="utf-8")

    # Importing stdlib modules and reading one granted file must fit within a small call budget.
    ok = wasiverse.run(
        "python",
        ["-c", "import json; print(json.loads(open('/data/f.txt').read()))"],
        grants=[wasiverse.Grant(data, "/data", writable=False)],
        max_file_calls=10,
    )
    assert ok.exit_code == 0 and ok.stdout.strip() == b"42", ok.stderr

    # Exceeding max_file_calls on the user grant must still trap.
    trapped = wasiverse.run(
        "python",
        ["-c", "for _ in range(20): open('/data/f.txt').read()"],
        grants=[wasiverse.Grant(data, "/data", writable=False)],
        max_file_calls=5,
    )
    assert trapped.exit_code is None
    assert trapped.trapped == "out of file calls"


def test_unclosed_session_cleans_up_private_root_on_gc() -> None:
    """An abandoned open_session("python", root=True) removes its temporary root directory on GC."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")
    import gc

    sess = wasiverse.open_session("python", root=True)
    assert sess._private_root is not None
    root_path = sess._private_root.path
    assert root_path.is_dir()
    # Unregister from process session table so GC can collect the abandoned reference cleanly.
    process().unregister_session(sess)
    del sess
    gc.collect()
    assert not root_path.exists()


def test_session_turn_none_overrides_and_lifetime_cap() -> None:
    """Explicit None on Session.run() lifts session defaults while lifetime_s still caps turns."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")

    with wasiverse.open_session("python", deadline_s=0.15) as sess:
        # Default turn inherits session deadline_s=0.15 and traps.
        bounded = sess.run("from time import sleep as _s; _s(5)")
        assert bounded.exit_code is None
        assert bounded.trapped == "deadline"

    with wasiverse.open_session("python", deadline_s=0.15) as sess:
        # Explicit deadline_s=None lifts the session's 0.15s default so a 0.25s sleep completes.
        lifted = sess.run(
            "from time import sleep as _s; _s(0.25); print('lifted')", deadline_s=None
        )
        assert lifted.exit_code == 0, lifted.stderr
        assert lifted.stdout.strip() == b"lifted"

    with wasiverse.open_session("python", lifetime_s=0.25, deadline_s=5.0) as sess:
        # Even with explicit deadline_s=None, remaining session lifetime_s still bounds the turn.
        capped = sess.run("from time import sleep as _s; _s(5)", deadline_s=None)
        assert capped.exit_code is None
        assert capped.trapped == "deadline"

    with wasiverse.open_session("python", fuel=50_000) as sess:
        trapped = sess.run("sum(range(50_000))")
        assert trapped.exit_code is None
        assert trapped.trapped == "out of fuel"

    with wasiverse.open_session("python", fuel=50_000) as sess:
        uncapped = sess.run("print(sum(range(50_000)))", fuel=None)
        assert uncapped.exit_code == 0, uncapped.stderr
        assert uncapped.stdout.strip() == b"1249975000"


def test_abandoned_session_runs_guest_shutdown_on_gc(tmp_path: Path) -> None:
    """Garbage-collecting an unclosed Session runs guest shutdown so atexit handlers flush."""
    try:
        wasiverse.artifacts()
    except wasiverse.ArtifactsMissing:
        pytest.skip("Python guest artifacts not staged")
    import gc

    out = tmp_path / "out"
    out.mkdir()
    sess = wasiverse.open_session("python", grants=[wasiverse.Grant(out, "/out", writable=True)])
    res = sess.run(
        "import atexit\n"
        "def _flush():\n"
        "    open('/out/atexit.txt', 'w').write('flushed')\n"
        "atexit.register(_flush)\n"
    )
    assert res.exit_code == 0, res.stderr
    assert not (out / "atexit.txt").exists()
    del sess
    gc.collect()
    assert (out / "atexit.txt").read_text(encoding="utf-8") == "flushed"


def test_post_fork_refuses_inherited_step_machine_and_session(tmp_path: Path) -> None:
    """In a forked child on POSIX, inherited StepMachine and Session refuse execution cleanly."""
    import os

    if not hasattr(os, "fork"):
        pytest.skip("os.fork not available on this platform")

    wasm_path = tmp_path / "noop.wasm"
    wasm_path.write_bytes(_minimal_wasm_with_initial_pages(1))
    eng = _native.NativeEngine(
        pooling=False,
        max_instances=1,
        max_memory_bytes=16 * 1024 * 1024,
        cache_dir=None,
        disable_cache=True,
        canonicalize_nans=False,
    )
    pre = eng.load_or_compile_file(str(wasm_path), None, False)
    machine = eng.start_step_machine(pre, {"args": ["prog"]}, [], {})

    sess: wasiverse.Session | None = None
    try:
        wasiverse.artifacts()
        sess = wasiverse.open_session("python")
    except wasiverse.ArtifactsMissing:
        sess = None

    pid = os.fork()
    if pid == 0:
        code = 0
        try:
            machine.step(None)
            code = 11
        except RuntimeError as exc:
            if "fork" not in str(exc).lower():
                code = 12
        except BaseException:
            code = 13
        if code == 0 and sess is not None:
            try:
                sess.run("1")
                code = 21
            except RuntimeError as exc:
                if "fork" not in str(exc).lower():
                    code = 22
            except BaseException:
                code = 23
        os._exit(code)

    try:
        _, status = os.waitpid(pid, 0)
        assert os.WIFEXITED(status), f"child did not exit cleanly: status={status}"
        assert os.WEXITSTATUS(status) == 0, f"child failed with code {os.WEXITSTATUS(status)}"
    finally:
        if sess is not None:
            sess.close()
        machine.close()
