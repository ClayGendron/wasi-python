"""Tests for raw host door, wasiverse.tools, on_output/OutputFeed, and results/figures."""

from __future__ import annotations

import asyncio
import threading
from pathlib import Path

import pytest
import wasiverse
from wasiverse.tools import PROTOCOL, ToolCall, ToolDenied, ToolError, stubs, tool

from tests_wasiverse._fixtures import _wasiverse_test_env, artifacts_ready

__all__ = ["_wasiverse_test_env", "artifacts_ready"]


def test_raw_host_door_and_pre_copy_cap(artifacts_ready: Path) -> None:
    seen: list[bytes] = []

    def _echo(req: bytes) -> bytes:
        seen.append(req)
        return req.upper()

    done = wasiverse.run(
        "python",
        [
            "-c",
            "import _host\n"
            "assert _host.call(b'hello') == b'HELLO'\n"
            "try:\n"
            "    _host.call(b'x' * 2048)\n"
            "    raise AssertionError('expected oversize failure')\n"
            "except OSError:\n"
            "    pass\n"
            "print('door-ok')\n",
        ],
        host=_echo,
        max_host_request_bytes=128,
    )
    assert done.exit_code == 0, done.stderr.decode("utf-8", "replace")
    assert done.stdout.strip() == b"door-ok"
    assert seen == [b"hello"]


def test_each_entry_limits_raw_host_requests_given_on_the_call(artifacts_ready: Path) -> None:
    """`max_host_request_bytes` given on the call, or on the session for its turns, refuses a
    longer request before the host sees it, whether it is an int or has `__index__`."""

    class Index:
        def __index__(self) -> int:
            return 3

    code = (
        "import _host\n"
        "try:\n    _host.call(b'abcd')\nexcept OSError:\n    print('refused')\n"
        "print(_host.call(b'abc').decode())"
    )
    seen: list[bytes] = []

    def echo(frame: bytes) -> bytes:
        seen.append(frame)
        return frame

    once = wasiverse.run("python", ["-c", code], host=echo, max_host_request_bytes=Index())  # type: ignore[arg-type]
    awaited = asyncio.run(
        wasiverse.run_async("python", ["-c", code], host=echo, max_host_request_bytes=3)
    )
    with wasiverse.open_session("python", host=echo, max_host_request_bytes=Index()) as session:  # type: ignore[arg-type]
        turn = session.run(code)
        next_turn = asyncio.run(session.run_async(code))
    for done in (once, awaited, turn, next_turn):
        assert (done.exit_code, done.stdout, done.trapped) == (0, b"refused\nabc\n", None), done
    assert seen == [b"abc"] * 4


def test_tools_protocol_gate_stubs_budget_and_async_tools(artifacts_ready: Path) -> None:
    assert PROTOCOL == 1

    @tool(read_only=True)
    def add(a: int, b: int = 1) -> int:
        """Add two integers."""
        if a < 0:
            raise ToolError("a must be non-negative")
        return a + b

    stub_text = stubs([add])
    assert "def add(" in stub_text

    def _gate(call: ToolCall) -> bool:
        if call.arguments.get("a") == 999:
            raise ToolDenied("999 is blocked")
        return True

    done = wasiverse.run(
        "python",
        [
            "-c",
            "from host import tools\n"
            "print('sum', tools.add(a=40, b=2))\n"
            "for kwargs, want in [({'a': -1}, 'tool_error'), ({'a': 999}, 'denied')]:\n"
            "    try:\n"
            "        tools.add(**kwargs)\n"
            "    except Exception as e:\n"
            "        print(want, type(e).__name__, str(e))\n",
        ],
        tools=[add],
        gate=_gate,
    )
    assert done.exit_code == 0, done.stderr.decode("utf-8", "replace")
    out_lines = done.stdout.decode("utf-8").splitlines()
    assert out_lines[0] == "sum 42"
    assert any("tool_error" in ln and "non-negative" in ln for ln in out_lines)
    assert any("denied" in ln and "999 is blocked" in ln for ln in out_lines)
    assert done.tools is not None
    assert done.tools.frames >= 4
    kinds = [o.outcome for o in done.tools.outcomes]
    assert "ok" in kinds and "tool_error" in kinds and "denied" in kinds

    # Async tool + async gate executed on caller's event loop under run_async.
    async def _run_async_tools() -> None:
        @tool
        async def greet_async(who: str) -> str:
            """Return an async greeting."""
            await asyncio.sleep(0)
            return f"hi {who}"

        async def _async_gate(call: ToolCall) -> bool:
            await asyncio.sleep(0)
            return call.arguments["who"] != "forbidden"

        res = await wasiverse.run_async(
            "python",
            ["-c", "from host import tools; print(tools.greet_async(who='wasiverse'))"],
            tools=[greet_async],
            gate=_async_gate,
        )
        assert res.exit_code == 0, res.stderr.decode("utf-8", "replace")
        assert res.stdout.strip() == b"hi wasiverse"
        assert res.tools is not None and res.tools.abandoned == 0

    asyncio.run(_run_async_tools())


def test_sync_tool_timeout_tracks_abandoned_in_stats(artifacts_ready: Path) -> None:
    from wasiverse._process import process

    fake_now = [100.0]
    release = threading.Event()
    entered = threading.Event()

    def _clock() -> float:
        if entered.is_set():
            fake_now[0] += 15.0
        return fake_now[0]

    process().clock = _clock

    @tool(timeout_s=10.0)
    def slow_tool() -> str:
        """Signal entry so injectable clock advances past timeout_s, then block until released."""
        entered.set()
        release.wait(5.0)
        return "late"

    try:
        done = wasiverse.run(
            "python",
            [
                "-c",
                "from host import tools\n"
                "try:\n"
                "    tools.slow_tool()\n"
                "except Exception as e:\n"
                "    print('caught', str(e))\n",
            ],
            tools=[slow_tool],
            deadline_s=None,
        )
        assert done.exit_code == 0, done.stderr.decode("utf-8", "replace")
        assert b"timed out" in done.stdout
        assert entered.is_set()
        assert done.tools is not None
        assert done.tools.abandoned == 1
        assert wasiverse.stats()["tool_threads_running"] >= 1
    finally:
        release.set()


def test_async_gate_with_sync_tool_runs_sync_tool_off_event_loop(artifacts_ready: Path) -> None:
    async def _run() -> None:
        loop_tid = threading.get_ident()
        seen_tids: list[int] = []

        @tool
        def sync_worker(val: int) -> int:
            """Record worker thread id and double val."""
            seen_tids.append(threading.get_ident())
            return val * 2

        async def _async_gate(call: ToolCall) -> bool:
            await asyncio.sleep(0)
            return call.arguments["val"] > 0

        res = await wasiverse.run_async(
            "python",
            ["-c", "from host import tools; print(tools.sync_worker(val=21))"],
            tools=[sync_worker],
            gate=_async_gate,
        )
        assert res.exit_code == 0, res.stderr.decode("utf-8", "replace")
        assert res.stdout.strip() == b"42"
        assert len(seen_tids) == 1
        assert seen_tids[0] != loop_tid

    asyncio.run(_run())


def test_on_output_streaming_cut_and_output_feed(artifacts_ready: Path) -> None:
    chunks: list[wasiverse.OutputChunk] = []
    done = wasiverse.run(
        "python",
        [
            "-c",
            "import sys\n"
            "sys.stdout.write('hello ')\n"
            "sys.stdout.flush()\n"
            "sys.stdout.write('A' * 100)\n",
        ],
        output_bytes=20,
        on_output=chunks.append,
    )
    assert done.exit_code == 0
    assert any(c.cut for c in chunks)
    delivered = b"".join(c.data for c in chunks if c.stream == "stdout")
    assert len(delivered) == 20
    assert delivered.startswith(b"hello ")

    # OutputFeed with run_async + reuse refusal.
    async def _feed_test() -> None:
        feed = wasiverse.OutputFeed()
        task = asyncio.create_task(
            wasiverse.run_async("python", ["-c", "print('line1'); print('line2')"], on_output=feed)
        )
        got = [chunk async for chunk in feed.follow(task)]
        res = await task
        assert res.exit_code == 0
        assert b"".join(c.data for c in got) == b"line1\nline2\n"
        with pytest.raises(TypeError, match="one call"):
            await wasiverse.run_async("python", ["-c", "print(1)"], on_output=feed)

    asyncio.run(_feed_test())


def test_results_and_figures_capture_with_live_stream_offsets(artifacts_ready: Path) -> None:
    done = wasiverse.run(
        "python",
        [
            "-c",
            "import sys\nprint('before')\ndisplay({'k': 1})\nprint('after')\n40 + 2\n",
        ],
        results=True,
    )
    assert done.exit_code == 0, done.stderr.decode("utf-8", "replace")
    assert done.value is not None
    assert done.value.data["text/plain"] == "42"
    assert len(done.displays) == 1
    assert done.displays[0].stdout_at == len(b"before\n")
    assert done.value.stdout_at == len(b"before\nafter\n")

    # Figures mode captures matplotlib plots as image/png bytes (matplotlib needs writable root).
    fig_done = wasiverse.run(
        "python",
        [
            "-c",
            "import matplotlib.pyplot as plt\n"
            "plt.figure(figsize=(2, 1))\n"
            "plt.plot([0, 1], [0, 1])\n",
        ],
        root=True,
        results=True,
        figures=True,
    )
    assert fig_done.exit_code == 0, fig_done.stderr.decode("utf-8", "replace")
    assert len(fig_done.displays) == 1
    png = fig_done.displays[0].data.get("image/png")
    assert isinstance(png, bytes) and png.startswith(b"\x89PNG\r\n\x1a\n")
