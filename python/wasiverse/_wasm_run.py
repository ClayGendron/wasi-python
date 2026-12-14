"""Arbitrary untrusted WebAssembly execution (`wasiverse.run_wasm`) via the in-memory LRU cache."""

from __future__ import annotations

import os
import threading
from collections.abc import Callable, Iterable, Mapping
from pathlib import Path
from typing import Any, Literal

from wasiverse import _artifacts
from wasiverse._process import process, translate_native_error
from wasiverse._types import (
    _UNSET,
    Completed,
    DeterminismConfig,
    Grant,
    HandleMount,
    Mount,
    OutputChunk,
)


def _run_wasm_impl(p: Mapping[str, Any]) -> Completed:
    from wasiverse import _runner

    wasm = p["wasm"]
    wasm_bytes = (
        bytes(wasm)
        if isinstance(wasm, (bytes, bytearray, memoryview))
        else Path(os.fspath(wasm)).read_bytes()
    )
    checked_argv = _runner._check_argv(p["argv"])
    checked_root = _runner._check_root(p["root"])
    checked_grants = _runner._check_grants(p["grants"])
    checked_mounts = _runner._check_mounts(p["mounts"], checked_grants, checked_root)
    checked_env = _runner._check_env(p["env"])
    checked_stdin = _runner._check_stdin(p["stdin"])
    host = _runner._check_sync_host(p["host"])
    checked_on_output = _runner._check_on_output(p["on_output"], asynchronous=False)
    checked_keep = _runner._check_output_keep(p["output_keep"])
    cl = _runner._check_limits(p, _runner.defaults())
    det: DeterminismConfig | None = p["determinism"]
    canon_nans = det.canonicalize_nans if det is not None else False
    engine = process().run_engine(cache_dir=None, disable_cache=False, canonicalize_nans=canon_nans)
    try:
        pre = engine.prepare_arbitrary_wasm(wasm_bytes, host is not None)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    fs_layout = _runner._prepare_filesystem_layout(
        root=checked_root,
        grants=checked_grants,
        mounts=checked_mounts,
        python_stdlib_zip=None,
        python_version_tag=None,
        memory_bytes=cl.memory_bytes,
    )
    target = _runner._RunTarget(
        engine=engine,
        pre=pre,
        guest_args=list(checked_argv) or ["guest.wasm"],
        entrypoint=p["entrypoint"],
        stdlib_zip=None,
        ver_tag=None,
        native_snap=None,
        image_sha=None,
        artifact_dirs=_artifacts.best_effort_artifact_dirs(),
        inject_python_env=False,
    )
    ctx = _runner._start_prepared_run(
        target=target,
        fs_layout=fs_layout,
        checked_env=checked_env,
        checked_stdin=checked_stdin,
        checked_on_output=checked_on_output,
        checked_keep=checked_keep,
        host=host,
        tools=None,
        gate=None,
        results_mode=None,
        limits=cl,
        determinism=det,
        cancel=p["cancel"],
        loop=None,
    )
    machine = ctx["machine"]
    try:
        done = _runner._drive_step_machine_sync(
            machine,
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            relay=ctx["relay"],
            cancel=ctx["cancel"],
        )
        return _runner._build_completed(
            done["output"], dispatcher=ctx["dispatcher"], router=ctx["router"], image_sha256=None
        )
    finally:
        machine.close()
        ctx["router"].close()
        if ctx["private_root"] is not None:
            ctx["private_root"].cleanup()


def run_wasm(
    wasm: bytes | bytearray | memoryview | str | os.PathLike[str],
    argv: Iterable[str] = (),
    *,
    entrypoint: str = "command",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    env: Mapping[str, str] | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    cancel: threading.Event | None = None,
    max_file_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    on_output: Callable[[OutputChunk], object] | None = None,
    output_keep: Literal["head", "tail"] = "head",
    determinism: DeterminismConfig | None = None,
) -> Completed:
    """Compile and run an arbitrary untrusted `.wasm` module through the process-private in-memory
    LRU cache (never persisted to disk `.cwasm`), enforcing strict two-channel import validation."""
    return _run_wasm_impl(locals())
