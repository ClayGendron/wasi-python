"""Helpers for the checks of how wasiverse installs and first runs: a loopback server that serves
the guests this tree built under the release's paths and counts every request, and the command
built from this tree."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import threading
import tomllib
from collections.abc import Iterator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from tests_wasiverse._fixtures import GUESTS_DIR, REPO_ROOT

MANIFEST = REPO_ROOT / "crates" / "wasiverse-manifest" / "artifacts.toml"
EXE = ".exe" if sys.platform == "win32" else ""

# Variables a run of the command or the library reads: each check starts without them, so the
# machine's own store or mirror never leaks in. The compiled-module cache stays: it is the tests'
# warmed one.
AMBIENT = (
    "WASIVERSE_ARTIFACTS",
    "WASI_PYTHON_ARTIFACTS",
    "WASIVERSE_BASE_URL",
    "WASIVERSE_NO_DOWNLOAD",
)


def release_tag() -> str:
    return str(tomllib.loads(MANIFEST.read_text(encoding="utf-8"))["release_tag"])


def program_files(name: str) -> list[dict[str, object]]:
    """The pinned files of one catalogue program."""
    for prog in tomllib.loads(MANIFEST.read_text(encoding="utf-8"))["programs"]:
        if prog["name"] == name:
            return list(prog["files"])
    raise KeyError(name)


class GuestServer:
    """Serves `<tag>/<asset>` from a folder of built guests and counts every request."""

    def __init__(self, folder: Path = GUESTS_DIR) -> None:
        self.folder = folder
        self.hits = 0
        self.paths: list[str] = []
        lock = threading.Lock()
        outer = self
        tag = release_tag()

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self) -> None:  # noqa: N802 - the name http.server calls
                with lock:
                    outer.hits += 1
                    outer.paths.append(self.path)
                prefix = f"/{tag}/"
                name = self.path[len(prefix) :] if self.path.startswith(prefix) else ""
                path = outer.folder / name
                if not name or "/" in name or not path.is_file():
                    self.send_response(404)
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
                body = path.read_bytes()
                self.send_response(200)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, format: str, *args: object) -> None:  # noqa: A002
                return

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)

    def __enter__(self) -> GuestServer:
        self.thread.start()
        return self

    def __exit__(self, *exc: object) -> None:
        self.httpd.shutdown()
        self.httpd.server_close()


def dead_url() -> str:
    """A loopback address nothing listens on."""
    import socket

    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    return f"http://127.0.0.1:{port}"


def clean_env(**extra: str) -> dict[str, str]:
    env = {k: v for k, v in os.environ.items() if k not in AMBIENT}
    env.update(extra)
    return env


def built_command() -> Path:
    """Build the command from this tree (a no-op when it is fresh) and return its path."""
    subprocess.run(
        ["cargo", "build", "-q", "-p", "wasiverse"],
        cwd=REPO_ROOT,
        check=True,
        env={**os.environ, "CARGO_BUILD_JOBS": "2"},
    )
    return REPO_ROOT / "target" / "debug" / f"wasiverse{EXE}"


def format_bytes(n: int) -> str:
    """The size as the command prints it."""
    if n >= 1 << 20:
        return f"{n / (1 << 20):.1f} MiB"
    if n >= 1 << 10:
        return f"{n / (1 << 10):.1f} KiB"
    return f"{n} B"


def wire_bytes(name: str) -> int:
    """The bytes a first download of one program reads off the wire."""
    return sum(
        int(f.get("compressed_size_bytes", f["size_bytes"]))  # type: ignore[call-overload]
        for f in program_files(name)
        if f["role"] != "cwasm"
    )


def tool(name: str) -> str | None:
    return shutil.which(name)


@contextmanager
def serving(folder: Path = GUESTS_DIR) -> Iterator[GuestServer]:
    with GuestServer(folder) as server:
        yield server


def stocked_store(cmd: Path, store: Path) -> Path:
    """A store holding jq, installed from this tree's built guests without a request."""
    done = subprocess.run(
        [str(cmd), "download", "--dir", str(store), "--from", str(GUESTS_DIR), "jq"],
        env=clean_env(WASIVERSE_BASE_URL=dead_url()),
        capture_output=True,
        stdin=subprocess.DEVNULL,
    )
    assert done.returncode == 0, done.stderr
    return store


def version_line(cmd: Path) -> bytes:
    """What the built binary itself prints for `--version`."""
    return subprocess.run(
        [str(cmd), "--version"], capture_output=True, check=True, stdin=subprocess.DEVNULL
    ).stdout


def _descendants(pid: int) -> list[int]:
    """Every process below `pid`, read from /proc's children lists."""
    found: list[int] = []
    queue = [pid]
    while queue:
        parent = queue.pop()
        for task in Path(f"/proc/{parent}/task").glob("*"):
            try:
                text = (task / "children").read_text()
            except OSError:
                continue
            for child in text.split():
                found.append(int(child))
                queue.append(int(child))
    return found


def _command_process(pid: int) -> int | None:
    """The process running the native command: `pid` itself, or one below it."""
    for candidate in [pid, *_descendants(pid)]:
        try:
            exe = os.readlink(f"/proc/{candidate}/exe")
        except OSError:
            continue
        if Path(exe).name in ("wasiverse", "wasiverse.exe"):
            return candidate
    return None


def check_the_commands(
    prefix: list[str],
    env: dict[str, str],
    expected_version: bytes,
    cwd: Path | None = None,
    signal: bool = True,
) -> None:
    """The commands every install route must pass, run through `prefix` (the binary, a shim, or
    `python -m wasiverse`) against a store that already holds jq. `signal` adds the SIGTERM check
    on the same prefix; a launcher that stands between the caller and the shim (npx) leaves it
    out, and the shim is checked by `check_the_signal` alone."""

    def run(*args: str, stdin: bytes | None = None) -> subprocess.CompletedProcess[bytes]:
        return subprocess.run(
            [*prefix, *args],
            env=env,
            cwd=cwd,
            input=stdin,
            stdin=subprocess.DEVNULL if stdin is None else None,
            capture_output=True,
        )

    done = run("--version")
    assert (done.returncode, done.stdout, done.stderr) == (0, expected_version, b"")
    done = run("run", "jq", "-n", "[1,2]|add")
    assert (done.returncode, done.stdout, done.stderr) == (0, b"3\n", b"")
    done = run("run", "jq", ".a", stdin=b'{"a":1}')
    assert (done.returncode, done.stdout, done.stderr) == (0, b"1\n", b"")
    done = run("run", "jq", "-j", "-n", '"x"')
    assert (done.returncode, done.stdout, done.stderr) == (0, b"x", b"")

    # Input is closed unless piped: with nothing on standard input, or with it closed, the guest
    # sees an empty input and ends.
    done = run("run", "jq", ".")
    assert (done.returncode, done.stdout, done.stderr) == (0, b"", b"")
    closed = subprocess.run(
        ["sh", "-c", 'exec "$@" <&-', "sh", *prefix, "run", "jq", "."],
        env=env,
        cwd=cwd,
        capture_output=True,
    )
    assert (closed.returncode, closed.stdout, closed.stderr) == (0, b"", b"")

    _check_a_slow_pipe(prefix, env, cwd)
    if signal:
        check_the_signal(prefix, env, cwd)


def _check_a_slow_pipe(prefix: list[str], env: dict[str, str], cwd: Path | None) -> None:
    """1 MiB written in small pieces and read back in small pieces arrives whole."""
    payload = bytes((i * 7 + 3) % 26 + ord("a") for i in range(1 << 20))
    proc = subprocess.Popen(
        [*prefix, "run", "jq", "-j", "-R", "-s", "."],
        env=env,
        cwd=cwd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    assert proc.stdin and proc.stdout and proc.stderr

    def feed() -> None:
        assert proc.stdin
        for start in range(0, len(payload), 1 << 14):
            proc.stdin.write(payload[start : start + (1 << 14)])
            proc.stdin.flush()
            threading.Event().wait(0.001)
        proc.stdin.close()

    writer = threading.Thread(target=feed)
    writer.start()
    got = bytearray()
    while chunk := proc.stdout.read(4096):
        got += chunk
    writer.join()
    err = proc.stderr.read()
    assert (proc.wait(), err) == (0, b"")
    assert bytes(got) == payload


def check_the_signal(prefix: list[str], env: dict[str, str], cwd: Path | None = None) -> None:
    """The command killed by SIGTERM ends whatever started it by SIGTERM."""
    import signal

    proc = subprocess.Popen(
        [*prefix, "run", "jq", "."],
        env=env,
        cwd=cwd,
        stdin=subprocess.PIPE,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    target = None
    for _ in range(2000):
        target = _command_process(proc.pid)
        if target is not None:
            break
        threading.Event().wait(0.005)
    assert target is not None, "the native command never started"
    os.kill(target, signal.SIGTERM)
    assert proc.wait() == -signal.SIGTERM
    assert proc.stdin
    proc.stdin.close()


SUBCOMMANDS = ("run", "download", "catalog", "manual", "packages", "compile", "verify")


def check_the_help(
    prefix: list[str], reference: list[str], env: dict[str, str], cwd: Path | None = None
) -> None:
    """`--help` and each subcommand's `--help` through `prefix` give the bytes the binary
    `reference` gives, on standard output with status 0; bare `wasiverse` exits 2 with its help on
    standard error."""

    def run(argv: list[str]) -> tuple[int, bytes, bytes]:
        done = subprocess.run(argv, env=env, cwd=cwd, capture_output=True, stdin=subprocess.DEVNULL)
        return done.returncode, done.stdout, done.stderr

    for args in (["--help"], *([sub, "--help"] for sub in SUBCOMMANDS)):
        want = run([*reference, *args])
        assert want[0] == 0 and want[1] and not want[2], args
        assert run([*prefix, *args]) == want, args
    bare = run(prefix)
    assert bare[0] == 2 and bare[1] == b""
    assert bare[2] == run([*reference, "--help"])[1]
