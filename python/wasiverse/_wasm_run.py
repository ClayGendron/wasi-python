"""A module of the caller's own (`run_wasm`, `run_wasm_async`) through the front door.

Both entries check every argument on the calling thread first. The synchronous entry then reads
the module and starts it at the front door on that thread, which checks its imports and compiles
it; the async entry does the same work on the executor, so the event loop serves other callers
meanwhile, and then drives the run on the loop.
"""

from __future__ import annotations

import asyncio
import concurrent.futures
import os
import threading
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal

from wasiverse import _door_tools, _drive, _run
from wasiverse._types import (
    _UNSET,
    Completed,
    DeterminismConfig,
    Grant,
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

if TYPE_CHECKING:
    from wasiverse.tools import Tool, ToolCall


@dataclass(frozen=True)
class _WasmCall:
    """The checked arguments of one `run_wasm` or `run_wasm_async` call."""

    argv: tuple[str, ...]
    entrypoint: str
    wasm: bytes | str
    allow_host_door: bool
    root: str | bool | None
    grants: tuple[Grant, ...]
    mounts: tuple[Mount, ...]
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
        limits=_check_limits(p),
        determinism=p["determinism"],
    )
    _claim_output_feed(call.on_output)
    return call


def _load_wasm_bytes(wasm: bytes | str) -> bytes:
    if isinstance(wasm, bytes):
        return wasm
    return Path(wasm).read_bytes()


def _start_wasm(door: Any, call: _WasmCall, opts: dict[str, Any]) -> Any:
    """Read the module and start it at the front door, which checks its imports and compiles
    it: the work that grows with the module."""
    return door.start_wasm(_load_wasm_bytes(call.wasm), list(call.argv) or ["guest.wasm"], opts)


def wasm_call(
    call: _WasmCall,
    p: Mapping[str, Any],
    *,
    tools: tuple[Tool, ...] | None = None,
    gate: Callable[[ToolCall], Any] | None = None,
    asynchronous: bool = False,
) -> _run.Call:
    """The checked call as the front door runs it. Tools are for a harness that serves them to
    a module of its own; the public entries take none."""
    door = _run.front_door(p, call.determinism, call.limits.memory_bytes)
    opts = _run.options(
        layout=_run.Layout(call.root, call.grants, call.mounts),
        env=call.env,
        cwd=call.cwd,
        stdin=call.stdin,
        host=call.host is not None,
        on_output=call.on_output,
        output_keep=call.output_keep,
        limits=call.limits,
        determinism=call.determinism,
        tools=tools,
    )
    opts["entrypoint"] = call.entrypoint
    opts["allow_host_door"] = call.allow_host_door
    served = None
    if tools is not None:
        served = _door_tools.DoorTools(
            tools,
            gate,
            cancel=p.get("cancel"),
            deadline_s=call.limits.deadline_s,
            loop=asyncio.get_running_loop() if asynchronous else None,
        )
    answers = _drive.Answers(
        dispatcher=_run.dispatcher(call.mounts, call.limits),
        host=call.host,
        on_output=call.on_output,
        tools=served,
    )
    feed = call.on_output if isinstance(call.on_output, OutputFeed) else None
    return _run.Call(start=lambda: _start_wasm(door, call, opts), answers=answers, feed=feed)


def _run_wasm_impl(p: Mapping[str, Any]) -> Completed:
    call = _check_wasm_call(p, asynchronous=False)
    return _run.run_sync(wasm_call(call, p), p["cancel"])


async def _run_wasm_async_impl(
    p: Mapping[str, Any], executor: concurrent.futures.Executor | None
) -> Completed:
    """Check on the loop, then read, compile and start the module on the executor, so the loop
    serves other callers meanwhile. A cancel during that work waits for it, then closes the run
    unstepped: no worker outlives the cancelled call."""
    call = _check_wasm_call(p, asynchronous=True)
    return await _run.run_async(wasm_call(call, p, asynchronous=True), executor)


def run_wasm(
    wasm: bytes | bytearray | memoryview | str | os.PathLike[str],
    argv: Iterable[str] = (),
    *,
    entrypoint: str = "command",
    root: str | os.PathLike[str] | bool | None = False,
    grants: Iterable[Grant] = (),
    mounts: Iterable[Mount] = (),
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
    mounts: Iterable[Mount] = (),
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
