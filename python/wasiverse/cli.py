"""The `wasiverse-py` Python CLI (`run` and `packages`).

Adapted from `wasi_python.cli` and named `wasiverse-py` so the standalone Rust CLI owns the
`wasiverse` command name cleanly.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import sys
from collections.abc import Sequence
from typing import Any

from wasiverse import _download, _packages
from wasiverse._types import Grant, OutputChunk

USAGE = "wasiverse-py run [OPTIONS] [--] ARG..."
PACKAGES_USAGE = "wasiverse-py packages [--json]"
DOWNLOAD_USAGE = (
    "wasiverse-py download [--programs CSV | --all] [--dir PATH] [--cache-dir PATH] [--json]"
)
COMMANDS = f"usage: {USAGE}\n       {PACKAGES_USAGE}\n       {DOWNLOAD_USAGE}"
VALUED = {
    "--program",
    "--env",
    "--stdin",
    "--deadline-s",
    "--memory-bytes",
    "--output-bytes",
    "--output-keep",
    "--fuel",
    "--max-open-files",
    "--grant",
    "--grant-writable",
    "--root",
    "--import-path",
}


class _Once(argparse.Action):
    def __call__(
        self,
        parser: argparse.ArgumentParser,
        namespace: argparse.Namespace,
        values: str | Sequence[Any] | None,
        option_string: str | None = None,
    ) -> None:
        if hasattr(namespace, self.dest):
            parser.error(f"argument {option_string}: given twice")
        setattr(namespace, self.dest, values)


def _limit(kind: type) -> Any:
    def parse(text: str) -> Any:
        if text == "none":
            return None
        try:
            return kind(text)
        except ValueError:
            raise argparse.ArgumentTypeError(f"not {kind.__name__} or none: {text!r}") from None

    return parse


def _raise_nofile_soft_limit() -> None:
    try:
        import resource

        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        if soft < hard and hard != resource.RLIM_INFINITY:
            resource.setrlimit(resource.RLIMIT_NOFILE, (hard, hard))
    except Exception:
        pass


def _parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="wasiverse-py run",
        usage=USAGE,
        allow_abbrev=False,
        description="Run one sandboxed program and print its result as one JSON line.",
    )
    unset = argparse.SUPPRESS
    p.add_argument("--program", default="python", metavar="NAME", help="catalog program to run")
    p.add_argument("--env", action="append", default=[], metavar="KEY[=VALUE]")
    p.add_argument("--stdin", metavar="PATH")
    p.add_argument("--deadline-s", type=_limit(float), metavar="SECONDS", default=unset)
    p.add_argument("--memory-bytes", type=_limit(int), metavar="BYTES", default=unset)
    p.add_argument("--output-bytes", type=_limit(int), metavar="BYTES", default=unset)
    p.add_argument("--output-keep", choices=("head", "tail"), default=unset)
    p.add_argument("--stream", action="store_true")
    p.add_argument("--fuel", type=_limit(int), metavar="N", default=unset)
    p.add_argument("--max-open-files", type=_limit(int), metavar="N", default=unset)
    p.add_argument("--grant", dest="grants", action="append", default=[], type=lambda v: ("ro", v))
    p.add_argument("--grant-writable", dest="grants", action="append", type=lambda v: ("rw", v))
    p.add_argument("--import-path", dest="import_path", action="append", default=[])
    roots = p.add_mutually_exclusive_group()
    roots.add_argument("--root", action=_Once, default=unset, metavar="HOST")
    roots.add_argument("--private-root", action="store_true")
    roots.add_argument("--no-root", action="store_true")
    return p


def _packages_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="wasiverse-py packages",
        usage=PACKAGES_USAGE,
        allow_abbrev=False,
    )
    p.add_argument("--json", action="store_true")
    return p


def _write(obj: dict[str, Any]) -> None:
    line = json.dumps(obj, sort_keys=True, ensure_ascii=True) + "\n"
    sys.stdout.buffer.write(line.encode("utf-8"))
    sys.stdout.buffer.flush()


def _bytes_field(prefix: str, data: bytes) -> dict[str, str]:
    try:
        return {prefix: data.decode("utf-8")}
    except UnicodeDecodeError:
        return {f"{prefix}_base64": base64.b64encode(data).decode("ascii")}


def _split(args: list[str]) -> tuple[list[str], list[str]]:
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--":
            return args[:i], args[i + 1 :]
        if arg.startswith("-") and arg != "-":
            i += 2 if arg in VALUED else 1
            continue
        return args[:i], args[i:]
    return args, []


def _parse_grants(items: list[tuple[str, str]], parser: argparse.ArgumentParser) -> list[Grant]:
    out: list[Grant] = []
    for mode, value in items:
        guest, sep, host = value.partition("=")
        if not sep:
            opt = "--grant-writable" if mode == "rw" else "--grant"
            parser.error(f"{opt} needs GUEST=HOST")
        out.append(Grant(host, guest, writable=mode == "rw"))
    return out


def _parse_env(items: list[str], parser: argparse.ArgumentParser) -> dict[str, str] | None:
    if not items:
        return None
    env: dict[str, str] = {}
    for item in items:
        key, sep, value = item.partition("=")
        if not key:
            parser.error(f"--env: empty key in {item!r}")
        if sep:
            env[key] = value
        elif key in os.environ:
            env[key] = os.environ[key]
    return env


def _packages_main(args: list[str]) -> int:
    try:
        ns = _packages_parser().parse_args(args)
    except SystemExit as e:
        return int(e.code or 0)
    try:
        found = _packages.packages("python")
    except Exception as e:
        if ns.json:
            _write({"error": str(e), "kind": type(e).__name__})
        else:
            print(f"wasiverse-py packages: {e}", file=sys.stderr)
        return 1
    if ns.json:
        rows = [{"name": p.name, "version": p.version, "imports": list(p.imports)} for p in found]
        _write({"packages": rows})
    else:
        sys.stdout.buffer.write("".join(f"{p}\n" for p in found).encode("utf-8"))
        sys.stdout.buffer.flush()
    return 0


def _run_main(args: list[str]) -> int:
    from wasiverse import _runner

    opt_args, guest_argv = _split(args)
    parser = _parser()
    try:
        ns = parser.parse_args(opt_args)
        grants = _parse_grants(ns.grants, parser)
        env = _parse_env(ns.env, parser)
    except SystemExit as e:
        return int(e.code or 0)

    stdin_bytes: bytes | None = None
    if ns.stdin is not None:
        try:
            if ns.stdin == "-":
                stdin_bytes = sys.stdin.buffer.read()
            else:
                with open(ns.stdin, "rb") as f:
                    stdin_bytes = f.read()
        except OSError as e:
            _write({"error": str(e), "kind": type(e).__name__})
            return 1

    root: str | bool = False
    if hasattr(ns, "root"):
        root = ns.root
    elif ns.private_root:
        root = True

    kwargs: dict[str, Any] = {
        "root": root,
        "grants": grants,
        "import_path": ns.import_path,
        "env": env,
        "stdin": stdin_bytes,
    }
    # The command keeps its own flags; each is passed under the name the library takes.
    for attr, keyword in (
        ("deadline_s", "timeout_s"),
        ("memory_bytes", "max_memory_bytes"),
        ("output_bytes", "max_output_bytes"),
        ("output_keep", "output_keep"),
        ("fuel", "max_fuel"),
        ("max_open_files", "max_open_files"),
    ):
        if hasattr(ns, attr):
            kwargs[keyword] = getattr(ns, attr)
    if ns.stream:

        def _emit(chunk: OutputChunk) -> None:
            row: dict[str, Any] = {"stream": chunk.stream, **_bytes_field("data", chunk.data)}
            if chunk.truncated:
                row["cut"] = True
            _write(row)

        kwargs["on_output"] = _emit

    try:
        done = _runner.run(ns.program, guest_argv, **kwargs)
    except KeyboardInterrupt:
        return 130
    except Exception as e:
        _write({"error": str(e), "kind": type(e).__name__})
        return 1

    payload: dict[str, Any] = {
        "exit_code": done.exit_code,
        "fuel_used": done.fuel_used,
        # The command keeps its own words: a run past its time is "deadline" here.
        "trapped": "deadline" if done.stopped == "timeout" else done.stopped,
        "truncated": list(done.truncated),
        **_bytes_field("stdout", done.stdout),
        **_bytes_field("stderr", done.stderr),
    }
    _write(payload)
    return 0


def _download_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="wasiverse-py download",
        usage=DOWNLOAD_USAGE,
        allow_abbrev=False,
    )
    p.add_argument("--programs", default=None, metavar="CSV")
    p.add_argument("--all", action="store_true")
    p.add_argument("--dir", default=None, metavar="PATH")
    p.add_argument("--cache-dir", default=None, metavar="PATH")
    p.add_argument("--cpu-profile", choices=("portable", "native"), default="portable")
    p.add_argument("--base-url", default=None, metavar="URL")
    p.add_argument("--manifest", default=None, metavar="PATH")
    p.add_argument("--allow-unattested-test-manifest", action="store_true")
    p.add_argument("--json", action="store_true")
    return p


def _download_main(args: list[str]) -> int:
    try:
        ns = _download_parser().parse_args(args)
    except SystemExit as e:
        return int(e.code or 0)
    if ns.all and ns.programs:
        print("wasiverse-py download: specify --programs or --all, not both", file=sys.stderr)
        return 2
    target = "all" if ns.all else (ns.programs or "python")
    try:
        files = _download.fetch(
            {"programs": target, "from_dir": None, "store": ns.dir, "cache_dir": ns.cache_dir},
            cpu_profile=ns.cpu_profile,
            base_url=ns.base_url,
            manifest=ns.manifest,
            allow_unattested_test_manifest=ns.allow_unattested_test_manifest,
        )
    except Exception as e:
        if ns.json:
            _write({"error": str(e), "kind": type(e).__name__})
        else:
            print(f"wasiverse-py download: {e}", file=sys.stderr)
        return 1
    if ns.json:
        _write({"files": files})
    else:
        for row in files:
            print(f"{row['program']} ({row['role']}): {row['path']}")
    return 0


def main(argv: Sequence[str] | None = None) -> int:
    _raise_nofile_soft_limit()
    args = list(sys.argv[1:] if argv is None else argv)
    if not args or args[0] in ("-h", "--help"):
        print(COMMANDS)
        return 0 if args else 2
    cmd, rest = args[0], args[1:]
    if cmd == "run":
        return _run_main(rest)
    if cmd == "packages":
        return _packages_main(rest)
    if cmd == "download":
        return _download_main(rest)
    print(f"wasiverse-py: unknown command {cmd!r}\n{COMMANDS}", file=sys.stderr)
    return 2
