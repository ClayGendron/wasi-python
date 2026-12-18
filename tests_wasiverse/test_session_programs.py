"""A session names its program first, and any catalogue program whose manifest entry says it has
sessions is driven the same way: one live instance, its `turn` export called once a turn.

Only Python has sessions in the shipped catalogue. The checks that drive another program put a
small program, `toy`, into the catalogue: a reactor written here in the WebAssembly text format
whose `turn` keeps the code of every turn and echoes it, so state across turns is visible.
"""

from __future__ import annotations

import asyncio
import copy
import hashlib
import json
import tomllib
from pathlib import Path
from typing import Any

import pytest
import wasiverse
import wasmtime
from wasiverse import _artifacts
from wasiverse._process import process

from tests_wasiverse._fixtures import REPO_ROOT, _wasiverse_test_env, artifacts_ready

__all__ = ["_wasiverse_test_env", "artifacts_ready"]

# The session's reactor. `turn` reads the first byte of its code: `a` writes the program's argv
# and `e` its environment, each as NUL-ended strings; `x` ends the turn with status 3 and `q` the
# session with status 7 (256 + 7). Any other code is kept, after what earlier turns kept, and the
# turn writes its stdin and then everything kept. What it keeps, and its length, live in linear
# memory, so a checkpoint carries them; `checkpoint` agrees to every capture, and `run`, which a
# run from a checkpoint calls, writes what was kept.
TOY_REACTOR_WAT = """
(module
  (import "wasi_snapshot_preview1" "fd_write" (func $fd_write (param i32 i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "args_sizes_get" (func $args_sizes (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "args_get" (func $args_get (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_sizes_get"
    (func $env_sizes (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "environ_get" (func $env_get (param i32 i32) (result i32)))
  (memory (export "memory") 2)
  (global $heap (mut i32) (i32.const 65536))
  (global $in_ptr (mut i32) (i32.const 0))
  (global $in_len (mut i32) (i32.const 0))
  (func $write (param $ptr i32) (param $len i32)
    (i32.store (i32.const 0) (local.get $ptr))
    (i32.store (i32.const 4) (local.get $len))
    (drop (call $fd_write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 8))))
  (func (export "host_alloc") (param $len i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $heap))
    (global.set $heap (i32.add (local.get $p) (local.get $len)))
    (local.get $p))
  (func (export "turn_input") (param $ptr i32) (param $len i32) (result i32)
    (global.set $in_ptr (local.get $ptr))
    (global.set $in_len (local.get $len))
    (i32.const 0))
  (func (export "shutdown") (result i32) (i32.const 0))
  (func (export "checkpoint") (param i32) (result i32) (i32.const 0))
  (func (export "run") (result i32)
    (call $write (i32.const 4096) (i32.load (i32.const 3072)))
    (i32.const 0))
  (func (export "turn") (param $ptr i32) (param $len i32) (result i32)
    (local $ch i32)
    (if (i32.gt_s (local.get $len) (i32.const 0))
      (then (local.set $ch (i32.load8_u (local.get $ptr)))))
    (if (i32.eq (local.get $ch) (i32.const 97))
      (then
        (drop (call $args_sizes (i32.const 16) (i32.const 20)))
        (drop (call $args_get (i32.const 1024) (i32.const 2048)))
        (call $write (i32.const 2048) (i32.load (i32.const 20)))
        (return (i32.const 0))))
    (if (i32.eq (local.get $ch) (i32.const 101))
      (then
        (drop (call $env_sizes (i32.const 16) (i32.const 20)))
        (drop (call $env_get (i32.const 1024) (i32.const 2048)))
        (call $write (i32.const 2048) (i32.load (i32.const 20)))
        (return (i32.const 0))))
    (if (i32.eq (local.get $ch) (i32.const 120)) (then (return (i32.const 3))))
    (if (i32.eq (local.get $ch) (i32.const 113)) (then (return (i32.const 263))))
    (if (i32.gt_s (global.get $in_len) (i32.const 0))
      (then (call $write (global.get $in_ptr) (global.get $in_len))))
    (global.set $in_len (i32.const 0))
    (memory.copy
      (i32.add (i32.const 4096) (i32.load (i32.const 3072))) (local.get $ptr) (local.get $len))
    (i32.store (i32.const 3072) (i32.add (i32.load (i32.const 3072)) (local.get $len)))
    (call $write (i32.const 4096) (i32.load (i32.const 3072)))
    (i32.const 0))
)
"""

# The same program's command module, which a run takes and a session never does.
TOY_COMMAND_WAT = """
(module
  (memory (export "memory") 1)
  (func (export "_start"))
)
"""


def _toy_entry(reactor_sha: str, command_sha: str, *, snapshots: bool = False) -> dict[str, Any]:
    return {
        "name": "toy",
        "aliases": ["toy-alias"],
        "tier": 3,
        "version": "1.0",
        "licence": "MIT",
        "description": "a reactor written for these checks",
        "exec_model": "command",
        "has_host_door": True,
        "supports_sessions": True,
        "supports_snapshots": snapshots,
        "files": [
            {"role": "plain", "local_path": "toy.wasm", "sha256": command_sha},
            {"role": "reactor", "local_path": "toy-reactor.wasm", "sha256": reactor_sha},
        ],
    }


def _with_program(monkeypatch: pytest.MonkeyPatch, entry: dict[str, Any]) -> None:
    """Answer catalogue questions from the shipped catalogue with `entry` added to it."""
    cat = _artifacts._catalog()
    programs = [*copy.deepcopy(cat.programs), entry]
    by_name = dict(cat.by_name)
    for name in [entry["name"], *entry["aliases"]]:
        by_name[name] = entry
    added = cat._replace(
        programs=programs,
        by_name=by_name,
        canonical_names=sorted(str(p["name"]) for p in programs),
        names=sorted(by_name),
    )
    monkeypatch.setattr(_artifacts, "_catalog", lambda: added)


def _install_toy(
    monkeypatch: pytest.MonkeyPatch, folder: Path, *, snapshots: bool, beside_python: bool = False
) -> Path:
    """Put the toy's files in `folder` and its entry in the catalogue. Beside Python, the toy's
    files are found in `folder` and the Python set where the checks stage it; otherwise only
    `folder` is searched."""
    reactor = bytes(wasmtime.wat2wasm(TOY_REACTOR_WAT))
    command = bytes(wasmtime.wat2wasm(TOY_COMMAND_WAT))
    (folder / "toy-reactor.wasm").write_bytes(reactor)
    (folder / "toy.wasm").write_bytes(command)
    if beside_python:
        monkeypatch.setattr(_artifacts, "_program_search_roots", lambda: [folder])
    else:
        monkeypatch.setenv("WASIVERSE_ARTIFACTS", str(folder))
        monkeypatch.setattr(_artifacts, "_REPO_ROOT", None)
        monkeypatch.setattr(_artifacts, "_default_store_dir", lambda: None)
    shas = (hashlib.sha256(reactor).hexdigest(), hashlib.sha256(command).hexdigest())
    _with_program(monkeypatch, _toy_entry(*shas, snapshots=snapshots))
    return folder


@pytest.fixture
def toy(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    """The `toy` program in the catalogue, its files in a folder of their own."""
    return _install_toy(monkeypatch, tmp_path, snapshots=False)


@pytest.fixture
def toy_with_snapshots(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    """The `toy` program, its catalogue entry saying it has snapshots."""
    return _install_toy(monkeypatch, tmp_path, snapshots=True)


@pytest.fixture
def toy_beside_python(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, artifacts_ready: Path
) -> Path:
    """The `toy` program with snapshots, and the staged Python set, both found."""
    return _install_toy(monkeypatch, tmp_path, snapshots=True, beside_python=True)


def _open_count() -> tuple[int, int]:
    return wasiverse.stats()["sessions_open"], len(process()._session_engines)


def test_a_session_takes_the_program_first(artifacts_ready: Path) -> None:
    with wasiverse.Session("python") as s:
        assert s.run("x = 40").exit_code == 0
        assert s.run("print(x + 2)").stdout == b"42\n"
    with wasiverse.Session(program="python3") as s:
        assert s.run("print('alias')").stdout == b"alias\n"


def test_a_python_checkpoint_starts_forks_that_name_the_program_first(
    artifacts_ready: Path,
) -> None:
    with wasiverse.Session("python") as base:
        base.run("import json\nseen = [1]")
        image = base.checkpoint()
        base.run("seen.append('base')")
    with (
        wasiverse.Session("python", snapshot=image) as a,
        wasiverse.Session("python", snapshot=image) as b,
    ):
        a.run("seen.append('a')")
        assert b.run("print(json.dumps(seen))").stdout == b"[1]\n"
        assert a.run("print(json.dumps(seen))").stdout == b'[1, "a"]\n'
    out = wasiverse.run("python", ["-c", "print(seen)"], snapshot=image)
    assert (out.exit_code, out.stdout) == (0, b"[1]\n")


@pytest.mark.parametrize("program", [["-c", "pass"], b"python", None, 3, ""])
def test_a_session_program_that_is_not_a_name_is_refused_before_any_work(
    program: object,
) -> None:
    before = _open_count()
    with pytest.raises(TypeError) as error:
        wasiverse.Session(program)  # type: ignore[arg-type]
    got = "an empty str" if program == "" else type(program).__name__
    assert str(error.value) == (
        f'Session() takes the program name first, as in Session("python"); got {got}'
    )
    assert _open_count() == before


def test_a_session_with_no_program_is_refused() -> None:
    with pytest.raises(TypeError, match="program"):
        wasiverse.Session()  # type: ignore[call-arg]
    with pytest.raises(TypeError, match="program"):
        wasiverse.Session(root=True)  # type: ignore[call-arg]


def test_a_program_without_sessions_is_refused_by_name_before_anything_starts() -> None:
    before = _open_count()
    with pytest.raises(ValueError) as error:
        wasiverse.Session("jq")
    assert str(error.value) == "'jq' has no sessions; programs with sessions: python"
    with pytest.raises(ValueError) as alias_error:
        wasiverse.Session("jaq")
    assert str(alias_error.value) == "'jaq' has no sessions; programs with sessions: python"
    # The program is the first thing checked, so a bad option after it is not what is reported.
    with pytest.raises(ValueError, match="has no sessions"):
        wasiverse.Session("perl", fuel="lots")  # type: ignore[arg-type]
    with pytest.raises(ValueError) as unknown:
        wasiverse.Session("nope")
    assert str(unknown.value).startswith("unknown program 'nope'; known programs: ")
    assert _open_count() == before


def test_the_programs_with_sessions_are_read_from_the_manifest(toy: Path) -> None:
    with pytest.raises(ValueError) as error:
        wasiverse.Session("jq")
    assert str(error.value) == "'jq' has no sessions; programs with sessions: python, toy"


def test_a_session_drives_another_program_through_its_turn(toy: Path) -> None:
    before = wasiverse.stats()["sessions_open"]
    s = wasiverse.Session("toy")
    assert wasiverse.stats()["sessions_open"] == before + 1
    first = s.run("one;")
    assert (first.exit_code, first.stdout) == (0, b"one;")
    second = s.run("two;", stdin=b"<in>")
    assert (second.exit_code, second.stdout) == (0, b"<in>one;two;")
    failed = s.run("x")
    assert failed.exit_code == 3 and s.ended is None
    third = asyncio.run(s.run_async("three;"))
    assert third.stdout == b"one;two;three;"
    last = s.run("q")
    assert last.exit_code == 7 and s.ended == "quit"
    with pytest.raises(wasiverse.SessionEnded):
        s.run("four;")
    s.close()
    assert wasiverse.stats()["sessions_open"] == before


def test_another_programs_session_gets_its_own_argv_and_environment(toy: Path) -> None:
    with wasiverse.Session("toy-alias", env={"K": "v"}) as s:
        assert s.run("a").stdout == b"toy-alias\0"
        assert s.run("e").stdout == b"K=v\0"


def test_a_session_ends_cleanly_through_the_programs_shutdown(toy: Path) -> None:
    s = wasiverse.Session("toy")
    s.run("one;")
    s.close()
    assert (s.ended, s.shutdown_outcome) == ("closed", "finished")


def test_a_session_has_no_lifetime_unless_one_is_given(
    toy: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    now = [1000.0]
    monkeypatch.setattr(process(), "clock", lambda: now[0])
    with wasiverse.Session("toy") as kept, wasiverse.Session("toy", lifetime_s=60.0) as bounded:
        # Two hours of calls, each within the idle bound: only the session given a lifetime ends.
        for _ in range(12):
            now[0] += 600.0
            assert kept.run("k;").exit_code == 0
            process().reap_sessions()
        assert (kept.ended, bounded.ended) == (None, "lifetime")
        with pytest.raises(wasiverse.SessionEnded):
            bounded.run("k;")
        # The idle bound still holds by default.
        now[0] += 901.0
        process().reap_sessions()
        assert kept.ended == "idle"


def test_a_program_without_its_session_file_is_refused(toy: Path) -> None:
    (toy / "toy-reactor.wasm").unlink()
    before = _open_count()
    with pytest.raises(wasiverse.ArtifactsMissing) as error:
        wasiverse.Session("toy")
    assert str(error.value).startswith(
        "program 'toy' needs toy-reactor.wasm, not found; install it with `wasiverse download toy`"
    )
    assert _open_count() == before


def test_a_session_file_that_does_not_match_its_pin_is_refused(toy: Path) -> None:
    (toy / "toy-reactor.wasm").write_bytes(bytes(wasmtime.wat2wasm(TOY_COMMAND_WAT)))
    with pytest.raises(wasiverse.ArtifactsMissing, match="failed SHA-256 verification"):
        wasiverse.Session("toy")


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ({"import_path": ["/lib"]}, "import_path= is for the Python program alone, not 'toy'"),
        ({"results": True}, "results= is for the Python program alone, not 'toy'"),
        (
            {"local_imports": True},
            "local_imports= is for the Python program alone: "
            "other programs reach the files beside them by their own rules",
        ),
    ],
)
def test_what_only_python_has_is_refused_for_another_program(
    toy: Path, options: dict[str, Any], message: str
) -> None:
    before = _open_count()
    with pytest.raises(ValueError) as error:
        wasiverse.Session("toy", grants=[wasiverse.Grant(str(toy), "/lib")], **options)
    assert str(error.value) == message
    assert _open_count() == before


def test_a_python_set_and_a_snapshot_are_refused_for_another_program(toy: Path) -> None:
    before = _open_count()
    arts = wasiverse.Artifacts(toy / "a", toy / "b", toy / "c", toy / "MANIFEST")
    with pytest.raises(ValueError) as set_error:
        wasiverse.Session("toy", artifacts=arts)
    assert str(set_error.value) == "artifacts= names a Python set: it is for 'python', not 'toy'"
    image = object.__new__(wasiverse.Snapshot)
    with pytest.raises(ValueError) as snap_error:
        wasiverse.Session("toy", snapshot=image)
    assert str(snap_error.value) == (
        "'toy' has no snapshots, so a session of it cannot start from one; "
        "programs with snapshots: python"
    )
    assert _open_count() == before


def test_a_run_of_another_program_refuses_a_snapshot_before_anything_starts(toy: Path) -> None:
    before = wasiverse.stats()
    image = object.__new__(wasiverse.Snapshot)
    with pytest.raises(ValueError) as error:
        wasiverse.run("toy", [], snapshot=image)
    assert str(error.value) == (
        "'toy' has no snapshots, so a run of it cannot start from one; "
        "programs with snapshots: python"
    )
    after = wasiverse.stats()
    assert (after["loaded"], after["snapshots_restored"]) == (
        before["loaded"],
        before["snapshots_restored"],
    )


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ({"import_path": ["/lib"]}, "import_path= is for the Python program alone, not 'toy'"),
        ({"results": True}, "results= is for the Python program alone, not 'toy'"),
        ({"snapshot": False}, "snapshot=False is for the Python program alone, not 'toy'"),
    ],
)
def test_a_run_refuses_what_only_python_has_for_another_program(
    toy: Path, options: dict[str, Any], message: str
) -> None:
    before = wasiverse.stats()
    with pytest.raises(ValueError) as error:
        wasiverse.run("toy", [], grants=[wasiverse.Grant(str(toy), "/lib")], **options)
    assert str(error.value) == message
    arts = wasiverse.Artifacts(toy / "a", toy / "b", toy / "c", toy / "MANIFEST")
    with pytest.raises(ValueError) as set_error:
        wasiverse.run("toy", [], artifacts=arts)
    assert str(set_error.value) == "artifacts= names a Python set: it is for 'python', not 'toy'"
    assert wasiverse.stats()["loaded"] == before["loaded"]


def test_a_session_refuses_the_plain_python_binary_for_another_program(toy: Path) -> None:
    with pytest.raises(ValueError) as error:
        wasiverse.Session("toy", snapshot=False)
    assert str(error.value) == "snapshot=False is for the Python program alone, not 'toy'"


def test_a_program_with_snapshots_forks_from_its_checkpoint(
    toy_with_snapshots: Path, tmp_path: Path
) -> None:
    with wasiverse.Session("toy") as base:
        base.run("one;")
        image = base.checkpoint()
        base.run("base;")
    assert (image.origin.program, image.origin.kind) == ("toy", "checkpoint")
    with (
        wasiverse.Session("toy", snapshot=image) as a,
        wasiverse.Session("toy", snapshot=image) as b,
    ):
        assert a.run("two;").stdout == b"one;two;"
        assert b.run("three;").stdout == b"one;three;"
    saved = tmp_path / "toy.wpsnap"
    image.save(saved)
    loaded = wasiverse.Snapshot.load(saved)
    loaded.check()
    assert loaded.origin == image.origin
    with wasiverse.Session("toy-alias", snapshot=loaded) as c:
        assert c.run("four;").stdout == b"one;four;"
    out = wasiverse.run("toy", [], snapshot=loaded)
    assert (out.exit_code, out.stdout) == (0, b"one;")


def test_one_programs_image_is_refused_by_name_for_another(toy_beside_python: Path) -> None:
    with wasiverse.Session("toy") as toy_session:
        toy_session.run("one;")
        toy_image = toy_session.checkpoint()
    with wasiverse.Session("python") as py_session:
        py_session.run("x = 1")
        python_image = py_session.checkpoint()
    assert python_image.origin.program == "python"
    made_by_toy = "this snapshot was made by 'toy', so 'python' cannot start from it"
    made_by_python = "this snapshot was made by 'python', so 'toy' cannot start from it"
    with pytest.raises(wasiverse.SnapshotMismatch, match=made_by_toy):
        wasiverse.Session("python", snapshot=toy_image)
    with pytest.raises(wasiverse.SnapshotMismatch, match=made_by_toy):
        wasiverse.run("python", ["-c", "pass"], snapshot=toy_image)
    with pytest.raises(wasiverse.SnapshotMismatch, match=made_by_python):
        wasiverse.Session("toy", snapshot=python_image)
    with pytest.raises(wasiverse.SnapshotMismatch, match=made_by_python):
        wasiverse.run("toy", [], snapshot=python_image)


def test_a_python_image_saved_before_images_named_their_program_still_starts(
    artifacts_ready: Path, tmp_path: Path
) -> None:
    with wasiverse.Session("python") as s:
        s.run("x = 41")
        image = s.checkpoint()
    saved = tmp_path / "old.wpsnap"
    image.save(saved)
    magic, header, rest = saved.read_bytes().split(b"\n", 2)
    fields = json.loads(header)
    del fields["origin"]["program"]
    saved.write_bytes(magic + b"\n" + json.dumps(fields).encode() + b"\n" + rest)
    old = wasiverse.Snapshot.load(saved)
    assert old.origin.program == "python"
    with wasiverse.Session("python", snapshot=old) as fork:
        assert fork.run("print(x + 1)").stdout == b"42\n"


def test_a_checkpoint_is_refused_for_a_program_without_snapshots(toy: Path) -> None:
    with wasiverse.Session("toy") as s:
        s.run("one;")
        with pytest.raises(ValueError) as error:
            s.checkpoint()
        assert str(error.value) == (
            "'toy' has no snapshots, so its session cannot be checkpointed; "
            "programs with snapshots: python"
        )
        assert s.run("two;").stdout == b"one;two;"


def test_every_program_with_sessions_names_the_file_a_session_opens() -> None:
    manifest = tomllib.loads((REPO_ROOT / "manifests" / "artifacts.toml").read_text("utf-8"))
    with_sessions = [p for p in manifest["programs"] if p.get("supports_sessions")]
    assert with_sessions
    for p in with_sessions:
        roles = {f["role"] for f in p.get("files", [])}
        if p["name"] == "python":
            assert {"snapshot", "plain", "stdlib"} <= roles
        else:
            assert "reactor" in roles, p["name"]
    # A snapshot is a session's checkpoint, its header names the program and its files, so any
    # program that says it has snapshots has sessions too.
    for p in manifest["programs"]:
        if p.get("supports_snapshots"):
            assert p.get("supports_sessions"), p["name"]
