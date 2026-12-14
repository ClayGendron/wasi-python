"""Rich results and matplotlib figure display capture (`Display` and `_ResultHost`).

Adapted from `wasi_python._results` to consume live `stdout_bytes_written` / `stderr_bytes_written`
counters directly from `wasiverse-core` step yields and tighten the door's pre-copy request cap
dynamically (`6 * room + 1024`) as displays consume room.
"""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import TYPE_CHECKING, Any

from wasiverse._types import Display

if TYPE_CHECKING:
    from wasiverse._tool_host import _ToolHost

MIME_TYPES = (
    "text/plain",
    "text/html",
    "text/markdown",
    "image/svg+xml",
    "application/json",
    "image/png",
)
BINARY = "image/png"
RECORDS = 1000
ESCAPE = 6
ENVELOPE = 1024
VALUES = 64
FLAG = "-Xhost-results"
FIGURES_FLAG = "-Xhost-results=figures"


def _check_results(results: Any, figures: Any, host: Any, argv: tuple[str, ...]) -> str | None:
    for name, flag in (("results", results), ("figures", figures)):
        if type(flag) is not bool:
            raise TypeError(f"{name} must be True or False; got {type(flag).__name__}")
    if figures and not results:
        raise TypeError("figures= without results= sends nothing: pass results=True too")
    if results and host is not None:
        raise TypeError(
            "results= needs the runner's door, and host= hands the door to your code: pass one"
        )
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in (FLAG, FIGURES_FLAG):
            raise ValueError(f"argv may not pass {a} before the program: pass results= instead")
        if a in ("-c", "-m") or a == "-" or not a.startswith("-"):
            break
        i += 2 if a == "-X" else 1
    if not results:
        return None
    return "figures" if figures else "results"


def _flag(mode: str | None) -> list[str]:
    if mode is None:
        return []
    return [FIGURES_FLAG if mode == "figures" else FLAG]


def _size(data: Mapping[str, str | bytes]) -> int:
    return sum(len(v) if isinstance(v, bytes) else len(v.encode("utf-8")) for v in data.values())


class _ResultHost:
    """Host-door router answering `display` frames and forwarding `list`/`call` to `_ToolHost`."""

    def __init__(
        self,
        tools: _ToolHost | None,
        room: int | None,
        on_cap_change: Callable[[int | None], None] | None = None,
    ) -> None:
        from wasiverse import _tool_host
        from wasiverse.tools import PROTOCOL

        self._wire, self._version = _tool_host, PROTOCOL
        self._tools, self._room = tools, room
        self._on_cap_change = on_cap_change
        self._records = 0
        self.value: Display | None = None
        self.displays: list[Display] = []
        self.cut = False
        self._stdout_at = 0
        self._stderr_at = 0

    def set_stream_offsets(self, stdout_at: int, stderr_at: int) -> None:
        self._stdout_at = stdout_at
        self._stderr_at = stderr_at

    def current_pre_copy_cap(self) -> int | None:
        spent = self._records >= RECORDS
        if self._room is None and not spent:
            return None
        bound = ENVELOPE if spent or self._room is None else ESCAPE * self._room + ENVELOPE
        cap = self._wire._TOOL_REQUEST_BYTES if self._tools is not None else 0
        return max(bound, cap)

    def _notify_cap(self) -> None:
        if self._on_cap_change is not None:
            self._on_cap_change(self.current_pre_copy_cap())

    def admit(self, length: int) -> bytes | None:
        spent = self._records >= RECORDS
        if self._room is None and not spent:
            return None
        bound = ENVELOPE if spent or self._room is None else ESCAPE * self._room + ENVELOPE
        cap = self._wire._TOOL_REQUEST_BYTES if self._tools is not None else 0
        if length <= max(bound, cap):
            return None
        self._records += 1
        self._notify_cap()
        if cap:
            most = max(bound, cap)
            return self._too_large(None, f"the frame is {length} bytes; at most {most}", False)
        self.cut = True
        if spent:
            return self._encoded({"id": None, "ok": True, "kept": False})
        return self._too_large(None, f"the frame is {length} bytes; a display has room for")

    def __call__(self, frame: bytes) -> bytes:
        try:
            return self._answer(bytes(frame))
        except Exception:
            message = "the host could not answer this frame (internal error)"
            return self._refused(None, message)

    async def call_async(self, frame: bytes, *, deadline_at: float | None = None) -> bytes:
        try:
            return await self._answer_async(bytes(frame), deadline_at=deadline_at)
        except Exception:
            message = "the host could not answer this frame (internal error)"
            return self._refused(None, message)

    def _parse_for_display(self, frame: bytes) -> tuple[str, dict[str, Any] | bytes]:
        wire = self._wire
        shape = wire._nesting(frame, VALUES)
        if shape.values <= VALUES and self._room and shape.text > _most_text(self._room):
            if self._tools is None or len(frame) > wire._TOOL_REQUEST_BYTES:
                self._records += 1
                self.cut = True
                self._notify_cap()
                said = f"the frame's strings hold at least {shape.text} bytes; there is room for"
                return ("reply", self._too_large(None, said))
        try:
            request = wire._parse(frame, VALUES, shape)
        except wire._Refused as e:
            if self._tools is not None:
                return ("delegate", frame)
            self._records += 1
            self._notify_cap()
            return ("reply", self._refused(None, str(e)))
        if request.get("op") != "display" and self._tools is not None:
            return ("delegate", frame)
        return ("display", request)

    def _answer(self, frame: bytes) -> bytes:
        tag, payload = self._parse_for_display(frame)
        if tag == "reply":
            assert isinstance(payload, bytes)
            return payload
        if tag == "delegate":
            assert self._tools is not None
            return self._tools(frame)
        assert isinstance(payload, dict)
        return self._handle_display_request(payload)

    async def _answer_async(self, frame: bytes, *, deadline_at: float | None) -> bytes:
        tag, payload = self._parse_for_display(frame)
        if tag == "reply":
            assert isinstance(payload, bytes)
            return payload
        if tag == "delegate":
            assert self._tools is not None
            return await self._tools.call_async(frame, deadline_at=deadline_at)
        assert isinstance(payload, dict)
        return self._handle_display_request(payload)

    def _handle_display_request(self, request: dict[str, Any]) -> bytes:
        wire = self._wire
        frame_id = request.get("id")
        if type(frame_id) is not int or not 0 <= frame_id <= 2**53 - 1:
            frame_id = None
        self._records += 1
        version = request.get("v")
        if type(version) is not int or version not in wire._PROTOCOLS:
            self._notify_cap()
            return self._refused(frame_id, "this host serves protocol version 1")
        op = request.get("op")
        if op in ("list", "call"):
            self._notify_cap()
            return self._refused(frame_id, "this run has no tools: the embedder passed none")
        if op != "display":
            self._notify_cap()
            return self._refused(frame_id, "unknown operation; this host serves display")
        refusal = _refusal(request)
        if refusal is not None:
            self._notify_cap()
            return self._refused(frame_id, refusal)
        return self._keep(frame_id, request)

    def _keep(self, frame_id: int | None, request: dict[str, Any]) -> bytes:
        data = request["data"]
        size = _size(data)
        if self._records > RECORDS or self._room == 0:
            self.cut = True
            self._notify_cap()
            return self._encoded({"id": frame_id, "ok": True, "kept": False})
        if self._room is not None and size > self._room:
            self.cut = True
            self._notify_cap()
            return self._too_large(frame_id, f"the display is {size} bytes; there is room for")
        if self._room is not None:
            self._room -= size
        self._notify_cap()
        truncated = tuple(dict.fromkeys(request.get("truncated", ())))
        record = Display(data, truncated, self._stdout_at, self._stderr_at)
        if truncated:
            self.cut = True
        if request["value"]:
            self.value = record
        else:
            self.displays.append(record)
        return self._encoded({"id": frame_id, "ok": True, "kept": True})

    def _encoded(self, answer: dict[str, Any]) -> bytes:
        encoded: bytes = self._wire._encode({"v": self._version, **answer})
        return encoded

    def _refused(self, frame_id: int | None, message: str) -> bytes:
        refused: bytes = self._wire._error(frame_id, "protocol", message)
        return refused

    def _too_large(self, frame_id: int | None, said: str, room_said: bool = True) -> bytes:
        room = self._room or 0
        error = {"kind": "too_large", "message": f"{said} {room}" if room_said else said}
        return self._encoded({"id": frame_id, "ok": False, "error": error, "room": room})


def _most_text(room: int) -> int:
    return (4 * room + 8) // 3 + ENVELOPE


def _refusal(request: dict[str, Any]) -> str | None:
    if type(request.get("value")) is not bool:
        return 'a display says with "value" true or false whether it is the value'
    data = request.get("data")
    if not isinstance(data, dict) or "text/plain" not in data:
        return 'a display\'s "data" is an object with "text/plain"'
    for mime, content in data.items():
        if mime not in MIME_TYPES:
            return f"a display may carry {', '.join(MIME_TYPES)}; not {mime[:64]!r}"
        want = bytes if mime == BINARY else str
        if type(content) is not want:
            kind = '{"$bytes": "<base64>"}' if want is bytes else "a string"
            return f"{mime} must be {kind}"
    truncated = request.get("truncated", [])
    if not isinstance(truncated, list) or any(t not in MIME_TYPES for t in truncated):
        return '"truncated" is a list of the six MIME types'
    return None
