"""Tests for Session, reaper, Snapshot, run_wasm, multi-program, and wasiverse-py CLI."""

from __future__ import annotations

import asyncio
import json
import subprocess
import sys
from pathlib import Path

import pytest
import wasiverse
from wasiverse._process import process
from wasiverse.tools import tool

from tests_wasiverse._fixtures import _wasiverse_test_env, artifacts_ready

__all__ = ["_wasiverse_test_env", "artifacts_ready"]


def test_session_multi_turn_async_quit_checkpoint_and_reaper(
    artifacts_ready: Path, tmp_path: Path
) -> None:
    fake_now = [1000.0]
    process().clock = lambda: fake_now[0]

    with wasiverse.Session(idle_s=10.0, lifetime_s=60.0) as sess:
        assert wasiverse.stats()["sessions_open"] >= 1
        t1 = sess.run("x = 21 * 2\nprint(x)\n")
        assert t1.exit_code == 0 and t1.stdout.strip() == b"42"

        async def _async_turn() -> wasiverse.Completed:
            return await sess.run_async("x += 8\nprint(x)\n")

        t2 = asyncio.run(_async_turn())
        assert t2.exit_code == 0 and t2.stdout.strip() == b"50"

        ckpt = sess.checkpoint()
        assert ckpt.origin.kind == "checkpoint"
        snap_path = tmp_path / "ckpt.wpsnap"
        ckpt.save(snap_path)
        reloaded = wasiverse.Snapshot.load(snap_path)
        reloaded.check()

        # Verify restored checkpoint preserves x == 50 and image_sha256.
        restored = wasiverse.run(["-c", "print(x)"], snapshot=reloaded)
        assert restored.exit_code == 0
        assert restored.stdout.strip() == b"50"
        assert restored.image_sha256 == reloaded.origin.image_sha256

        # Open FD blocks checkpoint with SnapshotFailed.
        sess.run("_f = open('/usr/local/lib/python315.zip', 'rb')\n")
        with pytest.raises(wasiverse.SnapshotFailed):
            sess.checkpoint()
        sess.run("_f.close()\n")

        # Advance injectable clock past idle_s (10s) and reap with zero wall-clock sleeps!
        fake_now[0] += 15.0
        reaped = process().reap_sessions()
        assert reaped == 1
        assert sess.ended == "idle"
        with pytest.raises(wasiverse.SessionEnded):
            sess.run("print(1)\n")

    # Separate session testing quit(3), clean shutdown_outcome, and async tools in run_async.
    @tool
    async def double(n: int) -> int:
        """Double n asynchronously."""
        await asyncio.sleep(0)
        return n * 2

    s2 = wasiverse.Session(tools=[double])
    try:

        async def _tool_turn() -> wasiverse.Completed:
            return await s2.run_async("from host import tools; print(tools.double(n=21))\n")

        tr = asyncio.run(_tool_turn())
        assert tr.exit_code == 0 and tr.stdout.strip() == b"42"

        q = s2.run("print('bye'); quit(3)\n")
        assert q.exit_code == 3
        assert q.stdout.strip() == b"bye"
        assert s2.ended == "quit"
        assert s2.shutdown_outcome == "finished"
    finally:
        s2.close()


def test_make_snapshot_and_make_package_snapshot(artifacts_ready: Path, tmp_path: Path) -> None:
    snap = wasiverse.make_snapshot("PRELUDE_N = 77\n")
    assert snap.origin.kind == "prelude"
    assert snap.origin.prelude_fuel is not None and snap.origin.prelude_fuel > 0

    out = wasiverse.run(["-c", "print(PRELUDE_N)"], snapshot=snap)
    assert out.exit_code == 0 and out.stdout.strip() == b"77"
    assert out.image_sha256 == snap.origin.image_sha256

    # Corrupt file must raise SnapshotMismatch.
    bad = tmp_path / "bad.wpsnap"
    bad.write_bytes(b"not a snapshot\n")
    bad.chmod(0o600)
    with pytest.raises(wasiverse.SnapshotMismatch):
        wasiverse.Snapshot.load(bad)

    # make_package_snapshot with a fast pure-Python package.
    pkg_snap = wasiverse.make_package_snapshot(["json"])
    out2 = wasiverse.run(["-c", "print(json.dumps([1, 2]))"], snapshot=pkg_snap)
    assert out2.exit_code == 0 and out2.stdout.strip() == b"[1, 2]"


def test_run_wasm_arbitrary_binary_and_import_sealing(tmp_path: Path) -> None:
    # Minimal valid wasm32-wasip1 binary calling proc_exit(7) (assembled as raw Wasm bytes):
    wasm_exit_7 = bytes(
        [
            0x00,
            0x61,
            0x73,
            0x6D,
            0x01,
            0x00,
            0x00,
            0x00,
            0x01,
            0x08,
            0x02,
            0x60,
            0x01,
            0x7F,
            0x00,
            0x60,
            0x00,
            0x00,
            0x02,
            0x24,
            0x01,
            0x16,
            *b"wasi_snapshot_preview1",
            0x09,
            *b"proc_exit",
            0x00,
            0x00,
            0x03,
            0x02,
            0x01,
            0x01,
            0x05,
            0x03,
            0x01,
            0x00,
            0x01,
            0x07,
            0x13,
            0x02,
            0x06,
            *b"memory",
            0x02,
            0x00,
            0x06,
            *b"_start",
            0x00,
            0x01,
            0x0A,
            0x08,
            0x01,
            0x06,
            0x00,
            0x41,
            0x07,
            0x10,
            0x00,
            0x0B,
        ]
    )
    done = wasiverse.run_wasm(wasm_exit_7)
    assert done.exit_code == 7
    assert done.trapped is None

    # Disallowed import module ("env::evil") must be refused with RuntimeError.
    wasm_bad_import = bytes(
        [
            0x00,
            0x61,
            0x73,
            0x6D,
            0x01,
            0x00,
            0x00,
            0x00,
            0x01,
            0x04,
            0x01,
            0x60,
            0x00,
            0x00,
            0x02,
            0x0C,
            0x01,
            0x03,
            *b"env",
            0x04,
            *b"evil",
            0x00,
            0x00,
            0x07,
            0x0A,
            0x01,
            0x06,
            *b"_start",
            0x00,
            0x00,
        ]
    )
    with pytest.raises(RuntimeError, match="disallowed guest import"):
        wasiverse.run_wasm(wasm_bad_import)


def _run_cli(args: list[str]) -> subprocess.CompletedProcess[str]:
    code = f"import sys; from wasiverse.cli import main; sys.exit(main({args!r}))"
    return subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        check=False,
    )


def test_multi_program_dispatch_validation_and_cli(artifacts_ready: Path) -> None:
    with pytest.raises(ValueError, match="unknown program"):
        wasiverse.run(["--version"], program="not-a-real-guest")

    res = _run_cli(["run", "--", "-c", "print(2+2)"])
    assert res.returncode == 0, res.stderr
    payload = json.loads(res.stdout)
    assert payload["exit_code"] == 0
    assert payload["stdout"] == "4\n"

    stream_res = _run_cli(["run", "--stream", "--", "-c", "print(99)"])
    assert stream_res.returncode == 0, stream_res.stderr
    lines = [json.loads(ln) for ln in stream_res.stdout.splitlines() if ln.strip()]
    assert any(row.get("stream") == "stdout" and "99" in row.get("data", "") for row in lines)
    assert lines[-1]["exit_code"] == 0

    pkg_res = _run_cli(["packages", "--json"])
    assert pkg_res.returncode == 0, pkg_res.stderr
    pkgs = json.loads(pkg_res.stdout)["packages"]
    assert any(p["name"].lower() == "numpy" for p in pkgs)

    bad_res = _run_cli(["unknown"])
    assert bad_res.returncode == 2


def test_typed_exception_translation_for_snapshot_mismatch_and_missing_artifacts(
    artifacts_ready: Path, tmp_path: Path
) -> None:
    snap = wasiverse.make_snapshot("M = 1\n")
    with pytest.raises(wasiverse.SnapshotMismatch):
        wasiverse.run(["-c", "print(M)"], snapshot=snap, memory_bytes=1024 * 1024)
    with pytest.raises(wasiverse.SnapshotMismatch):
        wasiverse.Session(snapshot=snap, memory_bytes=1024 * 1024)

    eng = process().run_engine(cache_dir=None, disable_cache=True)
    with pytest.raises(wasiverse.ArtifactsMissing):
        process().load_pre_module(
            eng, str(tmp_path / "does-not-exist.wasm"), expected_sha256=None, allow_host_door=False
        )


def test_session_mid_turn_close_waits_for_turn_before_releasing_root(
    artifacts_ready: Path,
) -> None:
    import threading

    in_cb = threading.Event()
    release_cb = threading.Event()
    observed: dict[str, object] = {}

    def _host(req: bytes) -> bytes:
        in_cb.set()
        release_cb.wait(5.0)
        return b"ok"

    sess = wasiverse.Session(root=True, host=_host)
    priv_path = sess._private_root.path if sess._private_root is not None else None
    assert priv_path is not None and priv_path.is_dir()

    def _run_turn() -> None:
        observed["res"] = sess.run("import _host; _host.call(b'hi')\n")

    turn_t = threading.Thread(target=_run_turn)
    turn_t.start()
    assert in_cb.wait(5.0)

    close_done = threading.Event()

    def _closer() -> None:
        sess.close()
        close_done.set()

    close_t = threading.Thread(target=_closer)
    close_t.start()

    # While turn is paused inside callback, close() must NOT delete private_root or finish early.
    assert priv_path.is_dir()
    assert not close_done.is_set()

    release_cb.set()
    turn_t.join(timeout=10.0)
    close_t.join(timeout=10.0)
    assert not turn_t.is_alive()
    assert close_done.is_set()
    assert not priv_path.exists()
    assert sess.ended == "closed"


def test_session_abandoned_tool_limit_holds_across_turns(artifacts_ready: Path) -> None:
    import threading

    fake_now = [200.0]
    release = threading.Event()
    entered_count = [0]

    def _clock() -> float:
        if entered_count[0] > 0:
            fake_now[0] += 15.0
        return fake_now[0]

    process().clock = _clock

    @tool(timeout_s=10.0)
    def stuck() -> str:
        """Signal entry so injectable clock advances past timeout_s, then block until released."""
        entered_count[0] += 1
        release.wait(5.0)
        return "done"

    try:
        with wasiverse.Session(
            tools=[stuck], idle_s=None, lifetime_s=None, deadline_s=None
        ) as sess:
            for _ in range(4):
                r = sess.run(
                    "from host import tools\n"
                    "try:\n"
                    "    tools.stuck()\n"
                    "except Exception as e:\n"
                    "    print(e)\n"
                )
                assert r.exit_code == 0
                assert b"timed out" in r.stdout
            fifth = sess.run(
                "from host import tools\n"
                "try:\n"
                "    tools.stuck()\n"
                "except Exception as e:\n"
                "    print(e)\n"
            )
            assert fifth.exit_code == 0
            assert b"4 earlier tool calls are still running" in fifth.stdout
            assert entered_count[0] == 4
    finally:
        release.set()


def test_run_wasm_protects_artifacts_and_validates_memory_and_determinism(
    artifacts_ready: Path,
) -> None:
    minimal_wasm = bytes(
        [
            0x00,
            0x61,
            0x73,
            0x6D,
            0x01,
            0x00,
            0x00,
            0x00,
            0x01,
            0x04,
            0x01,
            0x60,
            0x00,
            0x00,
            0x03,
            0x02,
            0x01,
            0x00,
            0x07,
            0x0A,
            0x01,
            0x06,
            *b"_start",
            0x00,
            0x00,
            0x0A,
            0x04,
            0x01,
            0x02,
            0x00,
            0x0B,
        ]
    )
    with pytest.raises(ValueError, match="overlap"):
        wasiverse.run_wasm(
            minimal_wasm,
            grants=[wasiverse.Grant(artifacts_ready, "/bad", writable=True)],
        )
    with pytest.raises(ValueError, match="4 GiB"):
        wasiverse.run_wasm(minimal_wasm, memory_bytes=(4 << 30) + 1)
    with pytest.raises(TypeError, match="DeterminismConfig"):
        wasiverse.run_wasm(minimal_wasm, determinism="bad")  # type: ignore[arg-type]
