"""The caller's tools at the front door.

The front door reads each tool frame, checks it against the tool's schema and the call's
budgets, answers `list`, and keeps the record. Each call that passes is handed here: the gate
and the tool run as Python callables, on worker threads or the caller's event loop, within the
call's bounds, and the answer goes back as the tool's value or as how the call ended.
"""

from __future__ import annotations

import asyncio
import base64
import json
import threading
import time
from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING, Any

from wasiverse import _tool_schema
from wasiverse._tool_exec import _Done, _Interrupted

if TYPE_CHECKING:
    from wasiverse._tool_host import _ToolHost
    from wasiverse.tools import Tool, ToolCall, ToolRecord


def descriptors(tools: tuple[Tool, ...] | None) -> list[dict[str, Any]] | None:
    """The tools as the front door takes them: each one's name, description, schemas, time
    limit and hints."""
    if tools is None:
        return None
    return [
        {
            "name": t.name,
            "description": t.description,
            "input_schema": json.dumps(t._input_schema),
            "output_schema": None if t._output_schema is None else json.dumps(t._output_schema),
            "validates_input": t.validates_input,
            "timeout_s": t.timeout_s,
            "hints": [t.read_only, t.destructive, t.idempotent, t.open_world],
        }
        for t in tools
    ]


def record(raw: Mapping[str, Any] | None) -> ToolRecord | None:
    """The front door's record of the tool frames, as Python's `ToolRecord`."""
    from wasiverse.tools import ToolOutcome, ToolRecord

    if raw is None:
        return None
    outcomes = tuple(
        ToolOutcome(
            seq=o["seq"],
            op=o["op"],
            tool=o["tool"],
            outcome=o["outcome"],
            message=o["message"],
            request_bytes=o["request_bytes"],
            response_bytes=o["response_bytes"],
            fault=o["fault"],
            abandoned=o["abandoned"],
        )
        for o in raw["outcomes"]
    )
    return ToolRecord(
        frames=raw["frames"],
        outcomes=outcomes,
        unlisted=raw["unlisted"],
        abandoned=raw["abandoned"],
    )


class DoorTools:
    """Runs the calls of one run or turn: the gate, then the tool, each within its bounds."""

    def __init__(
        self,
        tools: tuple[Tool, ...],
        gate: Callable[[ToolCall], Any] | None,
        *,
        cancel: threading.Event | None,
        deadline_s: float | None,
        loop: asyncio.AbstractEventLoop | None,
        shared_bounded: Any = None,
        shared_tool_loop: Any = None,
    ) -> None:
        from wasiverse import _runner

        self._router = _runner._build_door_router(
            raw_host=None,
            tools=tools,
            gate=gate,
            results_mode=None,
            max_tool_calls=None,
            max_tool_request_bytes=None,
            max_host_request_bytes=None,
            output_bytes=None,
            cancel=cancel,
            deadline_s=deadline_s,
            loop=loop,
            shared_bounded=shared_bounded,
            shared_tool_loop=shared_tool_loop,
        )
        host = self._router.tool_host
        assert host is not None
        self._host: _ToolHost = host
        self._deadline_at = None if deadline_s is None else time.monotonic() + deadline_s

    def close(self) -> None:
        """Stop the call's tools waiting and end its tool loop. Never raises."""
        self._router.close()

    def cancel(self) -> None:
        """Answer the call's tool, and any after it, as cancelled. Never raises."""
        self._router.cancel_tools()

    def _work(self, event: Mapping[str, Any]) -> tuple[Any, Any]:
        """The call's work, or how it ends before its tool is found to run: a keyword that a
        bound function fixes is refused as an unknown argument."""
        from wasiverse._tool_host import _decoded, _Work

        host = self._host
        t = host._by_name[str(event["tool"])]
        args = _decoded(json.loads(event["arguments"]))
        for k in args:
            if k in t._fixed:
                message = (
                    f"{t.name}: {_tool_schema._where(None)}: unknown argument "
                    f"{_tool_schema._echo(k)}"
                )
                return t, _Done(b"", "invalid_arguments", message, None)
        host._size = int(event["request_bytes"])
        return t, _Work(host, int(event["seq"]), None, t, args)

    def answer_sync(self, run: Any, event: Mapping[str, Any]) -> None:
        """Run the call on this thread's bounds and answer it."""
        t, work = self._work(event)
        done = work if isinstance(work, _Done) else self._host._invoke(work)
        _answer(run, t, done)

    async def answer_async(self, run: Any, event: Mapping[str, Any]) -> None:
        """Run the call, an async gate or tool on the caller's loop, and answer it."""
        from wasiverse._tool_host import _is_async_fn

        t, work = self._work(event)
        host = self._host
        if isinstance(work, _Done):
            done: _Done | _Interrupted = work
        elif (host._gate is not None and _is_async_fn(host._gate)) or _is_async_fn(t.fn):
            done = await host._run_async_tool(
                work.seq, None, t, work._args, deadline_at=self._deadline_at
            )
        else:
            loop = asyncio.get_running_loop()
            done = await loop.run_in_executor(None, host._invoke, work)
        _answer(run, t, done)


def _answer(run: Any, t: Tool, done: _Done | _Interrupted) -> None:
    from wasiverse._tool_host import _bounded

    if isinstance(done, _Interrupted):
        what = "timed out" if done.kind == "timeout" else "was cancelled"
        message = _bounded(done.message or f"{t.name} {what}")
        run.answer_ended(done.kind, message, done.fault, done.abandoned)
    elif done.outcome == "ok":
        run.answer_tool(_with_bytes(json.loads(done.answer)["value"]))
    else:
        run.answer_ended(done.outcome, done.message or "", done.fault, False)


def _with_bytes(value: Any) -> Any:
    """The tool's value as the answer's JSON holds it, each `{"$bytes": ...}` made bytes again:
    Python's encoder refuses a dict of the caller's that would read so."""
    if isinstance(value, list):
        return [_with_bytes(v) for v in value]
    if isinstance(value, dict):
        if len(value) == 1 and isinstance(value.get("$bytes"), str):
            return base64.b64decode(value["$bytes"])
        return {k: _with_bytes(v) for k, v in value.items()}
    return value
