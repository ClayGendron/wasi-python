"""A run whose reader has gone prints nothing and exits 1.

    python3 -I release/check_broken_pipe.py <wasiverse binary>

Writes a small WASI module that prints `hello` and exits 7, and runs `<binary> run --wasm <it>`
twice. First with standard output a file: the line arrives and the status is 7, so the module is
sound. Then with standard output a pipe whose read end was closed before the command started, as
in `wasiverse run … | head -0` once `head` has gone: the command must print nothing on standard
error and exit 1, as Unix tools do on a broken pipe. On Windows a write to such a pipe fails with
its own error, which the command must treat the same way; this is where that is read. The pipe
is closed before the command starts, so the outcome does not depend on which process runs first.
Standard library only.
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path


def _leb(n: int) -> bytes:
    out = bytearray()
    while True:
        byte = n & 0x7F
        n >>= 7
        if n:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def _name(text: str) -> bytes:
    return _leb(len(text)) + text.encode()


def _section(kind: int, items: list[bytes]) -> bytes:
    body = _leb(len(items)) + b"".join(items)
    return bytes([kind]) + _leb(len(body)) + body


def hello_module(code: int) -> bytes:
    """A WASI command that writes `hello\\n` to fd 1 and exits with `code` (below 64)."""
    i32 = 0x7F
    types = [
        b"\x60" + _leb(4) + bytes([i32] * 4) + _leb(1) + bytes([i32]),  # fd_write
        b"\x60" + _leb(1) + bytes([i32]) + _leb(0),  # proc_exit
        b"\x60" + _leb(0) + _leb(0),  # _start
    ]
    wasi = "wasi_snapshot_preview1"
    imports = [
        _name(wasi) + _name("fd_write") + b"\x00" + _leb(0),
        _name(wasi) + _name("proc_exit") + b"\x00" + _leb(1),
    ]
    store = b"\x36\x02\x00"  # i32.store align=4 offset=0
    body = (
        b"\x41\x00\x41\x10" + store  # iovec base = 16
        + b"\x41\x04\x41\x06" + store  # iovec length = 6
        + b"\x41\x01\x41\x00\x41\x01\x41\x08\x10\x00\x1a"  # fd_write(1, 0, 1, 8); drop
        + b"\x41" + bytes([code]) + b"\x10\x01"  # proc_exit(code)
        + b"\x0b"
    )  # fmt: skip
    func = _leb(0) + body
    data = b"\x00\x41\x10\x0b" + _leb(6) + b"hello\n"
    return (
        b"\x00asm\x01\x00\x00\x00"
        + _section(1, types)
        + _section(2, imports)
        + _section(3, [_leb(2)])
        + _section(5, [b"\x00" + _leb(1)])
        + _section(7, [_name("memory") + b"\x02" + _leb(0), _name("_start") + b"\x00" + _leb(2)])
        + _section(10, [_leb(len(func)) + func])
        + _section(11, [data])
    )


def check(binary: Path) -> list[str]:
    """What is wrong with the command's answer to a file and to a pipe with no reader."""
    problems = []
    with tempfile.TemporaryDirectory(prefix="wasiverse-pipe-") as tmp:
        module = Path(tmp) / "hello.wasm"
        module.write_bytes(hello_module(7))
        command = [str(binary), "run", "--wasm", str(module)]
        out = Path(tmp) / "out.txt"
        with out.open("wb") as sink:
            ran = subprocess.run(
                command, stdout=sink, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL
            )
        got = out.read_bytes()
        if (ran.returncode, got) != (7, b"hello\n"):
            problems.append(
                f"to a file: exit {ran.returncode} and {got!r}, not exit 7 and b'hello\\n' "
                f"(stderr {ran.stderr!r})"
            )
        read_end, write_end = os.pipe()
        os.close(read_end)
        try:
            gone = subprocess.run(
                command, stdout=write_end, stderr=subprocess.PIPE, stdin=subprocess.DEVNULL
            )
        finally:
            os.close(write_end)
        if gone.returncode != 1 or gone.stderr:
            problems.append(
                f"to a pipe with no reader: exit {gone.returncode} and stderr {gone.stderr!r}, "
                "not exit 1 and nothing"
            )
    return problems


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    if len(args) != 1:
        print(__doc__.split("\n\n")[1].strip(), file=sys.stderr)
        return 2
    problems = check(Path(args[0]))
    for line in problems:
        print(f"FAIL: {line}")
    if problems:
        return 1
    print("ok: to a file the line arrives, exit 7; to a pipe with no reader, nothing, exit 1")
    return 0


if __name__ == "__main__":
    sys.exit(main())
