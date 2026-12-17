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
