"""Arbitrary untrusted WebAssembly execution (`run_wasm`, `run_wasm_async`) via the in-memory cache.

Both entries check every argument on the calling thread first. The synchronous entry then reads,
checks and compiles the module on that thread; the async entry does the same work on the executor,
so the event loop serves other callers meanwhile, and then drives the run on the loop.
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import os
import threading
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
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
    OutputFeed,
)
from wasiverse._validate import (
    _check_argv,
    _check_cwd,
    _check_entrypoint,
    _check_env,
    _check_grants,
    _check_limits,
    _check_mounts,
    _check_on_output,
    _check_output_keep,
    _check_root,
    _check_stdin,
    _check_sync_host,
    _check_sync_providers,
    _check_wasm_source,
    _CheckedLimits,
    _claim_output_feed,
)


@dataclass(frozen=True)
class _WasmCall:
    """The checked arguments of one `run_wasm` or `run_wasm_async` call."""

    argv: tuple[str, ...]
    entrypoint: str
    wasm: bytes | str
    allow_host_door: bool
    root: str | bool | None
    grants: tuple[Grant, ...]
    mounts: tuple[Mount | HandleMount, ...]
    env: dict[str, str]
    cwd: str | None
    stdin: bytes
    host: Callable[[bytes], bytes | bytearray | memoryview] | None
    on_output: Callable[[OutputChunk], object] | None
    output_keep: Literal["head", "tail"]
    limits: _CheckedLimits
    determinism: DeterminismConfig | None


def _check_wasm_call(p: Mapping[str, Any], *, asynchronous: bool) -> _WasmCall:
    """Check every argument on the calling thread, before anything is read, compiled or started.

    A synchronous call also refuses a provider method it could never await. Last, an `OutputFeed`
    is claimed, so a reused one is refused here too. Only two mistakes are left for the work that
    follows: a path that does not exist, and an entrypoint the module does not export.
    """
    from wasiverse import _runner

    argv = _check_argv(p["argv"])
    entrypoint = _check_entrypoint(p["entrypoint"])
    wasm = _check_wasm_source(p["wasm"])
    allow_host_door = p["allow_host_door"]
    if type(allow_host_door) is not bool:
        raise TypeError(f"allow_host_door must be a bool, not {type(allow_host_door).__name__}")
    root = _check_root(p["root"])
    grants = _check_grants(p["grants"], reserve_stdlib=False)
    mounts = _check_mounts(p["mounts"], grants, root, reserve_stdlib=False)
    if not asynchronous:
        _check_sync_providers(mounts, async_entry="run_wasm_async")
    env = _check_env(p["env"])
    cwd = _check_cwd(p["cwd"], env, grants, mounts, root, reserve_stdlib=False)
    call = _WasmCall(
        argv=argv,
        entrypoint=entrypoint,
        wasm=wasm,
        allow_host_door=allow_host_door,
        root=root,
        grants=grants,
        mounts=mounts,
        env=env,
        cwd=cwd,
        stdin=_check_stdin(p["stdin"]),
        host=_check_sync_host(p["host"]),
        on_output=_check_on_output(p["on_output"], asynchronous=asynchronous),
        output_keep=_check_output_keep(p["output_keep"]),
        limits=_check_limits(p, _runner.defaults()),
        determinism=p["determinism"],
    )
    _claim_output_feed(call.on_output)
    return call


def _load_wasm_bytes(wasm: bytes | str) -> bytes:
    if isinstance(wasm, bytes):
        return wasm
    return Path(wasm).read_bytes()


def _prepare_wasm_target(call: _WasmCall) -> Any:
    """Read the module, check its imports and compile it: the work that grows with the module."""
    from wasiverse import _runner

    wasm_bytes = _load_wasm_bytes(call.wasm)
    det = call.determinism
    engine = process().run_engine(
        cache_dir=None,
        disable_cache=False,
        canonicalize_nans=bool(det and det.canonicalize_nans),
        memory_bytes=call.limits.memory_bytes,
    )
    try:
        pre = engine.prepare_arbitrary_wasm(
            wasm_bytes, call.allow_host_door or (call.host is not None)
        )
    except BaseException as exc:
        raise translate_native_error(exc) from None
    return _runner._RunTarget(
        engine=engine,
        pre=pre,
        guest_args=list(call.argv) or ["guest.wasm"],
        entrypoint=call.entrypoint,
        stdlib_zip=None,
        ver_tag=None,
        native_snap=None,
        image_sha=None,
        artifact_dirs=_artifacts.best_effort_artifact_dirs(),
        inject_python_env=False,
    )


def _start_wasm_run(
    call: _WasmCall,
    target: Any,
    *,
    cancel: threading.Event | None,
    loop: asyncio.AbstractEventLoop | None,
) -> dict[str, Any]:
    from wasiverse import _runner

    fs_layout = _runner._prepare_filesystem_layout(
        root=call.root,
        grants=call.grants,
        mounts=call.mounts,
        python_stdlib_zip=None,
        python_version_tag=None,
        memory_bytes=call.limits.memory_bytes,
        inject_home=False,
    )
    return _runner._start_prepared_run(
        target=target,
        fs_layout=fs_layout,
        checked_env=call.env,
        checked_cwd=call.cwd,
        checked_stdin=call.stdin,
        checked_on_output=call.on_output,
        checked_keep=call.output_keep,
        host=call.host,
        tools=None,
        gate=None,
        results_mode=None,
        limits=call.limits,
        determinism=call.determinism,
        cancel=cancel,
        loop=loop,
    )


def _run_wasm_impl(p: Mapping[str, Any]) -> Completed:
    from wasiverse import _runner

    call = _check_wasm_call(p, asynchronous=False)
    target = _prepare_wasm_target(call)
    ctx = _start_wasm_run(call, target, cancel=p["cancel"], loop=None)
    machine = ctx["machine"]
    try:
        done = _runner._drive_step_machine_sync(
            machine,
            dispatcher=ctx["dispatcher"],
            router=ctx["router"],
            relay=ctx["relay"],
            cancel=ctx["cancel"],
            deadline_s=ctx["deadline_s"],
        )
        return _runner._build_completed(
            done["output"], dispatcher=ctx["dispatcher"], router=ctx["router"], image_sha256=None
        )
    finally:
        machine.close()
        ctx["router"].close()
        if ctx["private_root"] is not None:
            ctx["private_root"].cleanup()


async def _run_wasm_async_impl(
    p: Mapping[str, Any], executor: concurrent.futures.Executor | None
) -> Completed:
    from wasiverse import _runner

    loop = asyncio.get_running_loop()
    call = _check_wasm_call(p, asynchronous=True)
    pool = executor if executor is not None else process().get_executor()
    feed = call.on_output if isinstance(call.on_output, OutputFeed) else None
    with _runner._ending_feed_on_failure(feed):
        # The compile cannot be stopped, so a cancel waits for it (shielded, as a run's own slices
        # are), starts no machine and then raises: no worker outlives the cancelled call.
        work = loop.run_in_executor(pool, _prepare_wasm_target, call)
        try:
            target = await asyncio.shield(work)
        except asyncio.CancelledError:
            await _runner._drain_in_flight(work, None)
            raise
        ctx = _start_wasm_run(call, target, cancel=None, loop=loop)
    return await _runner._drive_async_and_clean_up(ctx, executor)


def run_wasm(
    wasm: bytes | bytearray | memoryview | str | os.PathLike[str],
    argv: Iterable[str] = (),
    *,
    entrypoint: str = "command",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    env: Mapping[str, str] | None = None,
    cwd: str | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    allow_host_door: bool = False,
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


async def run_wasm_async(
    wasm: bytes | bytearray | memoryview | str | os.PathLike[str],
    argv: Iterable[str] = (),
    *,
    entrypoint: str = "command",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount | HandleMount] = (),
    env: Mapping[str, str] | None = None,
    cwd: str | None = None,
    stdin: bytes | bytearray | memoryview | None = None,
    host: Callable[[bytes], bytes | bytearray | memoryview] | None = None,
    allow_host_door: bool = False,
    fuel: int | None = None,
    deadline_s: float | None = _UNSET,
    memory_bytes: int | None = _UNSET,
    output_bytes: int | None = _UNSET,
    executor: concurrent.futures.Executor | None = None,
    max_file_calls: int | None = _UNSET,
    max_host_request_bytes: int | None = _UNSET,
    max_open_files: int | None = _UNSET,
    on_output: Callable[[OutputChunk], object] | None = None,
    output_keep: Literal["head", "tail"] = "head",
    determinism: DeterminismConfig | None = None,
) -> Completed:
    """Run `run_wasm`'s module asynchronously: read and compile it on the executor, then drive it
    on the loop. Mount providers may be sync or async; cancelling the task ends the guest."""
    params = dict(locals())
    exec_arg = params.pop("executor")
    return await _run_wasm_async_impl(params, exec_arg)
