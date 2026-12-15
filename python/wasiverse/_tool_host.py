# Adapted from src/wasi_python/_tool_host.py for wasiverse.
"""The tool protocol's host side of a call.

It parses a frame, runs the tool under a budget and a deadline via `_tool_exec`, awaits what the
tool returns on the call's tool loop, and answers, keeping every frame in the record. It imports
the public module's types and the schema rules' validator, and is imported only when a call is
given tools, so `import wasiverse` never loads it.
"""

from __future__ import annotations

import asyncio
import binascii
import copy
import inspect
import json
import math
import re
import time
from collections.abc import Callable, Iterable
from typing import Any, NamedTuple

from wasiverse import _tool_schema
from wasiverse._tool_exec import (
    _DEADLINE_MARGIN_TICKS as _DEADLINE_MARGIN_TICKS,
)
from wasiverse._tool_exec import (
    _FAULT_CHARS as _FAULT_CHARS,
)
from wasiverse._tool_exec import (
    _LOOP_POLL_S as _LOOP_POLL_S,
)
from wasiverse._tool_exec import (
    _LOOP_THREAD as _LOOP_THREAD,
)
from wasiverse._tool_exec import (
    _MAX_ABANDONED as _MAX_ABANDONED,
)
from wasiverse._tool_exec import (
    _MAX_ABANDONED_IN_PROCESS as _MAX_ABANDONED_IN_PROCESS,
)
from wasiverse._tool_exec import (
    _TOOL_WAIT_CEILING as _TOOL_WAIT_CEILING,
)
from wasiverse._tool_exec import (
    _Bounded as _Bounded,
)
from wasiverse._tool_exec import (
    _cancel_post as _cancel_post,
)
from wasiverse._tool_exec import (
    _close_awaitable as _close_awaitable,
)
from wasiverse._tool_exec import (
    _described as _described,
)
from wasiverse._tool_exec import (
    _Done as _Done,
)
from wasiverse._tool_exec import (
    _fault as _fault,
)
from wasiverse._tool_exec import (
    _Interrupted as _Interrupted,
)
from wasiverse._tool_exec import (
    _NotStarted as _NotStarted,
)
from wasiverse._tool_exec import (
    _Ops as _Ops,
)
from wasiverse._tool_exec import (
    _Post as _Post,
)
from wasiverse._tool_exec import (
    _Slot as _Slot,
)
from wasiverse._tool_exec import (
    _ToolLoop as _ToolLoop,
)
from wasiverse._tool_schema import _ECHO_CHARS, _TOOL_NESTING, _Json, _Validator
from wasiverse.tools import (
    PROTOCOL,
    Tool,
    ToolCall,
    ToolDenied,
    ToolError,
    ToolOutcome,
    ToolRecord,
)

_PROTOCOLS = (1,)  # the versions this host serves
_TOOL_REQUEST_BYTES = 1 << 20  # a request frame's cap
_TOOL_RESPONSE_BYTES = 16 << 20  # an answer's cap: the default output cap per stream
_INT_CHARS = 64  # the longest integer literal a frame may hold
_MESSAGE_CHARS = 4096  # the longest message the guest is told
_RECORD_OUTCOMES = 1000  # the frames a record lists, whatever max_calls is
_MAX_ID = 2**53 - 1
_SURROGATE = re.compile("[\ud800-\udfff]")
# One token per match, never retried: an escape pair, a quote, a bracket or a comma (rule 3). It
# reads the frame's bytes, so a frame refused by its shape is never decoded: in UTF-8 no byte of
# a character past ASCII is one of these.
_TOKEN = re.compile(rb'\\.|["\[\]{},]', re.S)


# -------------------------------------------------------------------------------------------------
# Frames


class _Refused(Exception):
    """A frame that breaks the protocol's rules: a `protocol` answer."""


class _Shape(NamedTuple):
    """What one pass over a frame's bytes finds outside and inside its strings."""

    depth: int  # the deepest nesting of arrays and objects
    values: int  # the values outside strings, each array, object and comma opening one
    text: int  # the bytes inside strings, less what each escape adds: at most their UTF-8


def _nesting(frame: bytes, most: int | None = None) -> _Shape:
    """The frame's shape in one pass over its bytes, which stops once the nesting passes its
    bound or the values pass `most`: a regular expression that skips whole strings would be
    retried at every quote of an unterminated one, which is quadratic on a guest's megabyte. An
    escape is at least one byte once decoded: `\\uXXXX` six bytes, any other pair two."""
    depth = deepest = count = text = 0
    opened = -1  # where the string being read began, or -1 outside one
    for m in _TOKEN.finditer(frame):
        token = m.group()
        if opened >= 0:
            if token == b'"':
                text += m.start() - opened - 1
                opened = -1
            elif token[0] == 0x5C:  # an escape pair; a bracket or a comma is the string's own
                text -= 5 if token == b"\\u" else 1
        elif token == b'"':
            opened = m.start()
        elif token == b"]" or token == b"}":
            depth -= 1
        elif token == b"[" or token == b"{" or token == b",":  # an escape pair here is not JSON
            count += 1
            if most is not None and count > most:
                break
            if token != b",":
                depth += 1
                if depth > deepest:
                    deepest = depth
                    if deepest > _TOOL_NESTING:
                        break
    return _Shape(deepest, count, text)


def _no_constant(name: str) -> Any:
    raise _Refused(f"the frame holds {name}, which JSON does not allow")


def _finite(text: str) -> float:
    value = float(text)
    if not math.isfinite(value):
        raise _Refused(f"the number {_tool_schema._echo(text)} is out of range")
    return value


def _bounded_int(text: str) -> int:
    if len(text) > _INT_CHARS:
        raise _Refused(f"an integer of {len(text)} characters; at most {_INT_CHARS}")
    return int(text)


def _unique_keys(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    out = dict(pairs)
    if len(out) != len(pairs):
        seen: set[str] = set()
        for k, _ in pairs:
            if k in seen:
                raise _Refused(f"the frame repeats the key {_tool_schema._echo(k)}")
            seen.add(k)
    return out


def _parse(frame: bytes, most: int | None = None, shape: _Shape | None = None) -> _Json:
    """The frame's parse rules, then the `$bytes` objects decoded. With `most`, a frame that
    holds more values than that outside its strings is refused before it is decoded, so the
    parse costs about the frame's length whatever it holds. `shape` is the frame's, when the
    caller has read it already."""
    depth, count, _ = _nesting(frame, most) if shape is None else shape
    if depth > _TOOL_NESTING:
        raise _Refused(f"the frame nests deeper than {_TOOL_NESTING} levels")
    if most is not None and count > most:
        raise _Refused(f"the frame holds more than {most} values outside its strings")
    try:
        text = frame.decode("utf-8")
    except UnicodeDecodeError:
        raise _Refused("the frame is not UTF-8") from None
    try:
        value = json.loads(
            text,
            parse_constant=_no_constant,
            parse_float=_finite,
            parse_int=_bounded_int,
            object_pairs_hook=_unique_keys,
        )
    except _Refused:
        raise
    except (ValueError, RecursionError) as e:
        first = (str(e).splitlines() or [""])[0][:200]
        raise _Refused(f"the frame is not JSON ({first})") from None
    value = _decoded(value)
    if not isinstance(value, dict):
        raise _Refused("the frame is not a JSON object")
    return value


def _decoded(value: Any) -> Any:
    """Strings checked for lone surrogates, and each `{"$bytes": "<base64>"}` made bytes."""
    if isinstance(value, str):
        if _SURROGATE.search(value):
            raise _Refused(f"a string holds a lone surrogate: {_tool_schema._echo(value)}")
        return value
    if isinstance(value, list):
        return [_decoded(v) for v in value]
    if isinstance(value, dict):
        for k in value:
            if _SURROGATE.search(k):
                raise _Refused(f"a key holds a lone surrogate: {_tool_schema._echo(k)}")
        if "$bytes" in value:
            data = value["$bytes"]
            if len(value) != 1 or not isinstance(data, str):
                raise _Refused('a "$bytes" object must have that one key, holding a string')
            try:
                return binascii.a2b_base64(data.encode("ascii"), strict_mode=True)
            except (binascii.Error, UnicodeEncodeError):
                raise _Refused('a "$bytes" value is not strict base64') from None
        return {k: _decoded(v) for k, v in value.items()}
    return value


def _encode(answer: _Json) -> bytes:
    return json.dumps(answer, ensure_ascii=True, allow_nan=False, separators=(",", ":")).encode(
        "ascii"
    )


def _bounded(message: str) -> str:
    return message[:_MESSAGE_CHARS]


def _message_of(e: BaseException) -> str:
    """A ToolError's own text, bounded, as a plain str; raises whatever its __str__ raises."""
    text = str(e)
    return _bounded(text if type(text) is str else str.__str__(text))


class _Work:
    """The gate, then the tool, then the result's encoding, as one callable: what `invoke`
    runs. It touches no state of the frame host, so it may run, or finish late, elsewhere."""

    def __init__(
        self,
        host: _ToolHost,
        seq: int,
        frame_id: Any,
        tool: Tool,
        args: _Json,
        *,
        skip_gate: bool = False,
    ) -> None:
        self.tool, self.seq, self.frame_id = tool, seq, frame_id
        self._gate = None if skip_gate else host._gate
        self._args, self._size = args, host._size
        self._loop = host._loop

    def __call__(self, proceed: Callable[[], bool] | None = None, ops: _Ops | None = None) -> _Done:
        """`proceed`, from the bound, is asked once the gate has allowed and before the tool
        starts: False when the call was already answered, so the tool never runs.
        `ops`, from the bound too, lets an awaitable the gate or the tool returns start only at
        its wrapper's first step, under the bound's lock."""
        t = self.tool
        args = self._args
        skipped = f"{t.name} was not run: its call had ended"
        if self._gate is not None:
            call = ToolCall(self.seq, t, copy.deepcopy(args), self._size)
            refused = f"{t.name} was refused"
            try:
                verdict = self._gate(call)
                if inspect.isawaitable(verdict):
                    verdict = self._loop.run(verdict, ops)
            except _NotStarted:
                return self.failed("cancelled", skipped)
            except ToolError as e:
                try:
                    return self.failed("denied", _message_of(e))
                except BaseException as inner:
                    return self.failed("denied", refused, _fault(inner))
            except BaseException as e:  # a broken gate fails closed
                if self._cancelling(e, ops):
                    return self.failed("cancelled", f"{t.name} was cancelled")
                return self.failed("denied", refused, _fault(e))
            if verdict is False:
                return self.failed("denied", refused)
            if verdict is not None and verdict is not True:
                why = f"TypeError: the gate returned {type(verdict).__name__}, not None or a bool"
                return self.failed("denied", refused, why[:_FAULT_CHARS])
        if proceed is not None and not proceed():
            return self.failed("cancelled", skipped)
        internal = f"{t.name} failed (internal error)"
        try:
            value = t.fn(**args)
            if inspect.isawaitable(value):
                value = self._loop.run(value, ops)
        except _NotStarted:
            return self.failed("cancelled", skipped)
        except ToolError as e:
            how = "denied" if isinstance(e, ToolDenied) else "tool_error"
            try:
                return self.failed(how, _message_of(e))
            except BaseException as inner:
                return self.failed(how, internal, _fault(inner))
        except BaseException as e:
            if self._cancelling(e, ops):
                return self.failed("cancelled", f"{t.name} was cancelled")
            return self.failed("tool_error", internal, _fault(e))
        try:
            body = _tool_schema._to_json(value, 0)
            encoded = _encode({"v": PROTOCOL, "id": self.frame_id, "ok": True, "value": body})
        except BaseException as e:
            return self.failed("tool_error", internal, _fault(e))
        if len(encoded) > _TOOL_RESPONSE_BYTES:
            return self.failed(
                "too_large",
                f"the result of {t.name} is {len(encoded)} bytes encoded, over the "
                f"{_TOOL_RESPONSE_BYTES}-byte (16 MiB) cap",
            )
        return _Done(encoded, "ok", None, None)

    @staticmethod
    def _cancelling(e: BaseException, ops: _Ops | None) -> bool:
        """A `CancelledError` the runner did not ask for, met while the run is being cancelled:
        answered `cancelled`, as the bound would answer a slice later."""
        if not isinstance(e, asyncio.CancelledError) or ops is None:
            return False
        try:
            return ops.ending() == "cancelled"
        except BaseException:
            return False

    def failed(self, kind: str, message: str, fault: str | None = None) -> _Done:
        return _Done(_error(self.frame_id, kind, message), kind, message, fault)


def _error(frame_id: Any, kind: str, message: str) -> bytes:
    error = {"kind": kind, "message": _bounded(message)}
    return _encode({"v": PROTOCOL, "id": frame_id, "ok": False, "error": error})


def _inline(work: _Work) -> _Done | _Interrupted:
    return work()


class _ToolHost:
    """The frame host: answers one call's protocol frames and keeps its counters and record.

    `admit(length)` is called with a frame's length before its bytes are read (the door
    does); `__call__(frame)` answers the frame. A raw `host=` calls only `__call__`, which then
    admits the frame itself, so every frame is counted exactly once. Nothing a frame, a gate or
    a tool does raises out of either."""

    def __init__(
        self,
        tools: Iterable[Tool],
        *,
        gate: Callable[[ToolCall], Any] | None = None,
        max_calls: int | None = 1000,
        invoke: Callable[[_Work], _Done | _Interrupted] = _inline,
        tool_loop: _ToolLoop | None = None,
        max_bytes: int | None = None,
        on_cap_change: Callable[[int | None], None] | None = None,
    ) -> None:
        self._tools = tuple(tools)
        for t in self._tools:
            if not isinstance(t, Tool):
                raise TypeError(f"a frame host serves Tools; got {type(t).__name__}")
        self._by_name = {t.name: t for t in self._tools}
        if len(self._by_name) != len(self._tools):
            raise ValueError("two tools share a name")
        self._descriptors = [t.descriptor() for t in self._tools]
        self._gate, self._max_calls, self._invoke = gate, max_calls, invoke
        self._loop = tool_loop if tool_loop is not None else _ToolLoop()
        self._frames = 0
        self._abandoned = 0  # calls answered while their tool ran on, listed or not
        self._outcomes: list[ToolOutcome] = []
        self._pending: tuple[int, int] | None = None  # (seq, length) admitted, not yet read
        self._size = 0
        # The bytes of the frames admitted, whatever their answer, against max_bytes
        # (None: no limit; the runner passes the call's own); and the tool list, encoded once.
        self._max_bytes = max_bytes
        self._admitted = 0
        self._on_cap_change = on_cap_change
        self._tools_json: bytes | None = None

    def current_pre_copy_cap(self) -> int:
        if self._max_calls is not None and self._frames >= self._max_calls:
            return 0
        if self._max_bytes is not None:
            return min(_TOOL_REQUEST_BYTES, max(0, self._max_bytes - self._admitted))
        return _TOOL_REQUEST_BYTES

    def close(self) -> None:
        """End the call's tool loop without waiting. Never raises."""
        self._loop.close()

    @property
    def record(self) -> ToolRecord:
        return ToolRecord(
            frames=self._frames,
            outcomes=tuple(self._outcomes),
            unlisted=self._frames - len(self._outcomes),
            abandoned=self._abandoned,
        )

    def _note(self, outcome: ToolOutcome) -> None:
        if outcome.abandoned:
            self._abandoned += 1
        if len(self._outcomes) < _RECORD_OUTCOMES:
            self._outcomes.append(outcome)

    def admit(self, length: int) -> bytes | None:
        """Count a frame from its length alone: an answer for one past `max_calls`, over the
        cap, or past `max_bytes`, else None; then the length counts against
        `max_bytes` and is kept for `__call__` to check."""
        self._frames += 1
        seq = self._frames
        self._pending = None
        answer = None
        if self._max_calls is not None and seq > self._max_calls:
            kind = "budget_exceeded"
            message = f"this run allows {self._max_calls} tool frames; this was frame {seq}"
        elif length > _TOOL_REQUEST_BYTES:
            kind = "too_large"
            message = f"the frame is {length} bytes; at most {_TOOL_REQUEST_BYTES} (1 MiB)"
        elif self._max_bytes is not None and self._admitted + length > self._max_bytes:
            kind = "budget_exceeded"
            message = (
                f"this run allows {self._max_bytes} bytes of tool requests; "
                f"{self._admitted} are used, and this frame is {length}"
            )
        else:
            self._admitted += length
            self._pending = (seq, length)
            if self._on_cap_change is not None:
                self._on_cap_change(self.current_pre_copy_cap())
            return None
        if self._on_cap_change is not None:
            self._on_cap_change(self.current_pre_copy_cap())
        answer = _error(None, kind, message)
        self._note(ToolOutcome(seq, None, None, kind, message, length, len(answer)))
        return answer

    def __call__(self, frame: bytes) -> bytes:
        if not isinstance(frame, (bytes, bytearray, memoryview)):
            frame = b""  # a runner bug: answered as an empty frame, never raised
        frame = bytes(frame)
        if self._pending is None:
            early = self.admit(len(frame))
            if early is not None:
                return early
        assert self._pending is not None
        seq, admitted = self._pending
        self._pending = None
        self._size = len(frame)
        if admitted != len(frame):
            message = f"the door admitted {admitted} bytes but passed {len(frame)}"
            answer = _error(None, "protocol", message)
            fault = f"RuntimeError: {message}"
            self._note(
                ToolOutcome(seq, None, None, "protocol", message, len(frame), len(answer), fault)
            )
            return answer
        try:
            return self._answer(seq, frame)
        except Exception as e:  # a bug here must not reach the guest's door as a fault
            message = "the host could not answer this frame (internal error)"
            answer = _error(None, "protocol", message)
            self._note(
                ToolOutcome(
                    seq, None, None, "protocol", message, len(frame), len(answer), _fault(e)
                )
            )
            return answer

    def _list_answer(self, frame_id: int | None) -> bytes:
        """`_encode` of the list answer, byte for byte, with the descriptors encoded once, at the
        first `list` frame, and the id spliced in: a guest that lists
        again and again no longer makes the host encode the list again."""
        return b"".join((*self._list_head(frame_id), self._tools_array(), b"}"))

    def _tools_array(self) -> bytes:
        """The descriptors array as `_encode` writes it, encoded at the first need and kept."""
        if self._tools_json is None:
            whole = _encode({"tools": self._descriptors})
            self._tools_json = whole[len(b'{"tools":') : -1]
        return self._tools_json

    @staticmethod
    def _list_head(frame_id: int | None) -> tuple[bytes, ...]:
        """The list answer's parts before its array: one source for its bytes and its length."""
        shown = b"null" if frame_id is None else str(frame_id).encode("ascii")
        version = str(PROTOCOL).encode("ascii")
        return (b'{"v":', version, b',"id":', shown, b',"ok":true,"tools":')

    def _list_length(self, frame_id: int | None) -> int:
        """The exact length of `_list_answer(frame_id)`, from its parts, without building it, so
        a list over the answer cap is refused before it is copied."""
        head = sum(len(part) for part in self._list_head(frame_id))
        return head + len(self._tools_array()) + len(b"}")

    def _answer(self, seq: int, frame: bytes) -> bytes:
        """The envelope of a frame: it parses, its id and version, its operation and, for a
        call, the tool it names; the call itself is `_call_answer`'s. `failed` notes an outcome
        with the operation and the name this frame has reached, read when it is called, so both
        are bound here before the call is handed on."""
        size = len(frame)
        op = name = None

        def failed(kind: str, message: str, frame_id: Any = None) -> bytes:
            answer = _error(frame_id, kind, message)
            self._note(ToolOutcome(seq, op, name, kind, _bounded(message), size, len(answer), None))
            return answer

        try:
            request = _parse(frame)
        except _Refused as e:
            return failed("protocol", str(e))
        frame_id = request.get("id")
        if type(frame_id) is not int or not 0 <= frame_id <= _MAX_ID:
            frame_id = None
        version = request.get("v")
        if type(version) is not int or version not in _PROTOCOLS:
            served = ", ".join(str(v) for v in _PROTOCOLS)
            return failed(
                "protocol",
                f"this host serves protocol version {served}; the frame asks for "
                f"{_tool_schema._echo(version) if 'v' in request else 'none'}",
                frame_id,
            )
        raw_op = request.get("op")
        if raw_op == "list":
            op = "list"
            if self._list_length(frame_id) > _TOOL_RESPONSE_BYTES:  # refused before it is built
                return failed("too_large", "the tool list is over the 16 MiB cap", frame_id)
            answer = self._list_answer(frame_id)
            self._note(ToolOutcome(seq, op, None, "ok", None, size, len(answer)))
            return answer
        if raw_op != "call":
            reserved = " (batch is reserved for a later version)" if raw_op == "batch" else ""
            return failed(
                "protocol",
                f"unknown operation {_tool_schema._echo(raw_op)}; "
                f"this host serves list and call{reserved}",
                frame_id,
            )
        op = "call"
        raw_name = request.get("tool")
        if not isinstance(raw_name, str):
            return failed("protocol", "a call names its tool with a string", frame_id)
        name = raw_name[:_ECHO_CHARS]
        t = self._by_name.get(raw_name)
        if t is None:
            offered = ", ".join(self._by_name) or "none"
            return failed(
                "unknown_tool",
                f"no tool named {_tool_schema._echo(raw_name)}; this run offers: {offered}",
                frame_id,
            )
        return self._call_answer(seq, t, name, request, frame_id, size, failed)

    def _call_answer(
        self,
        seq: int,
        t: Tool,
        name: str,
        request: _Json,
        frame_id: int | None,
        size: int,
        failed: Callable[..., bytes],
    ) -> bytes:
        """A call's answer once its tool is found: the arguments checked against its schema
        and its bound keywords, then the work invoked and its outcome noted, once."""
        op = "call"
        args = request.get("args", {})
        if not isinstance(args, dict):
            return failed(
                "invalid_arguments", f"{t.name}: the arguments must be an object", frame_id
            )
        error = _Validator(t._input_schema, keysets=t._keysets).check(args)
        if error is not None:
            return failed("invalid_arguments", f"{t.name}: {error}", frame_id)
        for k in args:
            if k in t._fixed:  # an open schema let a bound keyword through: refused as unknown
                message = (
                    f"{t.name}: {_tool_schema._where(None)}: unknown argument "
                    f"{_tool_schema._echo(k)}"
                )
                return failed("invalid_arguments", message, frame_id)
        work = _Work(self, seq, frame_id, t, args)
        done = self._invoke(work)
        if isinstance(done, _Interrupted):
            what = "timed out" if done.kind == "timeout" else "was cancelled"
            message = _bounded(done.message or f"{t.name} {what}")
            answer = _error(frame_id, done.kind, message)
            self._note(
                ToolOutcome(
                    seq, op, name, done.kind, message, size, len(answer), done.fault, done.abandoned
                )
            )
            return answer
        self._note(
            ToolOutcome(
                seq, op, name, done.outcome, done.message, size, len(done.answer), done.fault
            )
        )
        return done.answer

    async def call_async(self, frame: bytes, *, deadline_at: float | None = None) -> bytes:
        """Async-native entry point: awaits `async def` gates and tools directly on the caller's
        event loop (holding zero worker threads), delegating sync callables to `self._invoke`."""
        if not isinstance(frame, (bytes, bytearray, memoryview)):
            frame = b""
        frame = bytes(frame)
        if self._pending is None:
            early = self.admit(len(frame))
            if early is not None:
                return early
        assert self._pending is not None
        seq, admitted = self._pending
        self._pending = None
        self._size = len(frame)
        if admitted != len(frame):
            message = f"the door admitted {admitted} bytes but passed {len(frame)}"
            answer = _error(None, "protocol", message)
            fault = f"RuntimeError: {message}"
            self._note(
                ToolOutcome(seq, None, None, "protocol", message, len(frame), len(answer), fault)
            )
            return answer
        try:
            return await self._answer_async(seq, frame, deadline_at=deadline_at)
        except Exception as e:
            message = "the host could not answer this frame (internal error)"
            answer = _error(None, "protocol", message)
            self._note(
                ToolOutcome(
                    seq, None, None, "protocol", message, len(frame), len(answer), _fault(e)
                )
            )
            return answer

    async def _answer_async(self, seq: int, frame: bytes, *, deadline_at: float | None) -> bytes:
        size = len(frame)
        op = name = None

        def failed(kind: str, message: str, frame_id: Any = None) -> bytes:
            answer = _error(frame_id, kind, message)
            self._note(ToolOutcome(seq, op, name, kind, _bounded(message), size, len(answer), None))
            return answer

        try:
            request = _parse(frame)
        except _Refused as e:
            return failed("protocol", str(e))
        frame_id = request.get("id")
        if type(frame_id) is not int or not 0 <= frame_id <= _MAX_ID:
            frame_id = None
        version = request.get("v")
        if type(version) is not int or version not in _PROTOCOLS:
            served = ", ".join(str(v) for v in _PROTOCOLS)
            return failed(
                "protocol",
                f"this host serves protocol version {served}; the frame asks for "
                f"{_tool_schema._echo(version) if 'v' in request else 'none'}",
                frame_id,
            )
        raw_op = request.get("op")
        if raw_op == "list":
            op = "list"
            if self._list_length(frame_id) > _TOOL_RESPONSE_BYTES:
                return failed("too_large", "the tool list is over the 16 MiB cap", frame_id)
            answer = self._list_answer(frame_id)
            self._note(ToolOutcome(seq, op, None, "ok", None, size, len(answer)))
            return answer
        if raw_op != "call":
            reserved = " (batch is reserved for a later version)" if raw_op == "batch" else ""
            return failed(
                "protocol",
                f"unknown operation {_tool_schema._echo(raw_op)}; "
                f"this host serves list and call{reserved}",
                frame_id,
            )
        op = "call"
        raw_name = request.get("tool")
        if not isinstance(raw_name, str):
            return failed("protocol", "a call names its tool with a string", frame_id)
        name = raw_name[:_ECHO_CHARS]
        t = self._by_name.get(raw_name)
        if t is None:
            offered = ", ".join(self._by_name) or "none"
            return failed(
                "unknown_tool",
                f"no tool named {_tool_schema._echo(raw_name)}; this run offers: {offered}",
                frame_id,
            )
        args = request.get("args", {})
        if not isinstance(args, dict):
            return failed(
                "invalid_arguments", f"{t.name}: the arguments must be an object", frame_id
            )
        error = _Validator(t._input_schema, keysets=t._keysets).check(args)
        if error is not None:
            return failed("invalid_arguments", f"{t.name}: {error}", frame_id)
        for k in args:
            if k in t._fixed:
                message = (
                    f"{t.name}: {_tool_schema._where(None)}: unknown argument "
                    f"{_tool_schema._echo(k)}"
                )
                return failed("invalid_arguments", message, frame_id)
        gate_is_async = self._gate is not None and _is_async_fn(self._gate)
        tool_is_async = _is_async_fn(t.fn)
        if not gate_is_async and not tool_is_async:
            work = _Work(self, seq, frame_id, t, args)
            done = await asyncio.get_running_loop().run_in_executor(None, self._invoke, work)
            return self._record_invoke_result(seq, op, name, t, frame_id, size, done)
        done = await self._run_async_tool(seq, frame_id, t, args, deadline_at=deadline_at)
        return self._record_invoke_result(seq, op, name, t, frame_id, size, done)

    def _record_invoke_result(
        self,
        seq: int,
        op: str,
        name: str,
        t: Tool,
        frame_id: int | None,
        size: int,
        done: _Done | _Interrupted,
    ) -> bytes:
        if isinstance(done, _Interrupted):
            what = "timed out" if done.kind == "timeout" else "was cancelled"
            message = _bounded(done.message or f"{t.name} {what}")
            answer = _error(frame_id, done.kind, message)
            self._note(
                ToolOutcome(
                    seq, op, name, done.kind, message, size, len(answer), done.fault, done.abandoned
                )
            )
            return answer
        self._note(
            ToolOutcome(
                seq, op, name, done.outcome, done.message, size, len(done.answer), done.fault
            )
        )
        return done.answer

    async def _run_async_gate(
        self,
        seq: int,
        frame_id: int | None,
        t: Tool,
        args: _Json,
        *,
        timeout: float | None,
        at_deadline: bool = False,
    ) -> _Done | _Interrupted | None:
        assert self._gate is not None
        call = ToolCall(seq, t, copy.deepcopy(args), self._size)
        refused = f"{t.name} was refused"

        async def _eval() -> _Done | None:
            try:
                assert self._gate is not None
                verdict = self._gate(call)
                if inspect.isawaitable(verdict):
                    verdict = await verdict
            except ToolError as e:
                return _Done(
                    _error(frame_id, "denied", _message_of(e)), "denied", _message_of(e), None
                )
            except Exception as e:
                return _Done(_error(frame_id, "denied", refused), "denied", refused, _fault(e))
            if verdict is False:
                return _Done(_error(frame_id, "denied", refused), "denied", refused, None)
            if verdict is not None and verdict is not True:
                why = f"TypeError: the gate returned {type(verdict).__name__}, not None or a bool"
                return _Done(
                    _error(frame_id, "denied", refused), "denied", refused, why[:_FAULT_CHARS]
                )
            return None

        try:
            if timeout is not None:
                return await asyncio.wait_for(_eval(), timeout=timeout)
            return await _eval()
        except TimeoutError:
            suffix = " at the run's deadline" if at_deadline else ""
            return _Interrupted("timeout", False, f"{t.name} timed out{suffix}")

    async def _invoke_async_fn(
        self,
        frame_id: int | None,
        t: Tool,
        args: _Json,
        *,
        timeout: float | None,
        at_deadline: bool = False,
    ) -> _Done | _Interrupted:
        internal = f"{t.name} failed (internal error)"

        async def _eval() -> _Done:
            try:
                value = t.fn(**args)
                if inspect.isawaitable(value):
                    value = await value
            except ToolError as e:
                how = "denied" if isinstance(e, ToolDenied) else "tool_error"
                msg = _message_of(e)
                return _Done(_error(frame_id, how, msg), how, msg, None)
            except Exception as e:
                return _Done(
                    _error(frame_id, "tool_error", internal), "tool_error", internal, _fault(e)
                )
            try:
                body = _tool_schema._to_json(value, 0)
                encoded = _encode({"v": PROTOCOL, "id": frame_id, "ok": True, "value": body})
            except Exception as e:
                return _Done(
                    _error(frame_id, "tool_error", internal), "tool_error", internal, _fault(e)
                )
            if len(encoded) > _TOOL_RESPONSE_BYTES:
                msg = (
                    f"the result of {t.name} is {len(encoded)} bytes encoded, over the "
                    f"{_TOOL_RESPONSE_BYTES}-byte (16 MiB) cap"
                )
                return _Done(_error(frame_id, "too_large", msg), "too_large", msg, None)
            return _Done(encoded, "ok", None, None)

        try:
            if timeout is not None:
                return await asyncio.wait_for(_eval(), timeout=timeout)
            return await _eval()
        except TimeoutError:
            suffix = " at the run's deadline" if at_deadline else ""
            return _Interrupted("timeout", False, f"{t.name} timed out{suffix}")

    async def _run_async_tool(
        self,
        seq: int,
        frame_id: int | None,
        t: Tool,
        args: _Json,
        *,
        deadline_at: float | None,
    ) -> _Done | _Interrupted:
        timeout = t.timeout_s
        at_deadline = False
        if deadline_at is not None:
            rem = max(0.0, deadline_at - time.monotonic())
            if timeout is None or rem <= timeout:
                timeout = rem
                at_deadline = True
        if self._gate is not None:
            gate_result = await self._run_async_gate(
                seq, frame_id, t, args, timeout=timeout, at_deadline=at_deadline
            )
            if gate_result is not None:
                return gate_result
        if not _is_async_fn(t.fn):
            work = _Work(self, seq, frame_id, t, args, skip_gate=True)
            return await asyncio.get_running_loop().run_in_executor(None, self._invoke, work)
        timeout = t.timeout_s
        at_deadline = False
        if deadline_at is not None:
            rem = max(0.0, deadline_at - time.monotonic())
            if timeout is None or rem <= timeout:
                timeout = rem
                at_deadline = True
        return await self._invoke_async_fn(
            frame_id, t, args, timeout=timeout, at_deadline=at_deadline
        )


def _is_async_fn(fn: Any) -> bool:
    if inspect.iscoroutinefunction(fn):
        return True
    return inspect.iscoroutinefunction(type(fn).__call__)
