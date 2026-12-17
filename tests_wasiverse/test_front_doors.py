"""The first program is the same in every library: a program downloaded by the command, Python,
Node or Rust is found by the other three with no request; a library's run of a program not
downloaded fails naming `wasiverse download` and makes no request; and the Node package's types
check the README's example where TypeScript is installed. Every request is counted on a loopback
server."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest

from tests_wasiverse._fixtures import REPO_ROOT, TEST_CACHE_DIR, require_built_guest
from tests_wasiverse._install import (
    built_command,
    built_example,
    clean_env,
    current_install,  # noqa: F401 - a fixture, requested by name
    release_tag,
    serving,
)

JQ_FILES = ("jq.wasm.zst", "jq-notices.zip")
NODE_PKG = REPO_ROOT / "crates" / "wasiverse-node"
SURFACES = ("command", "python", "node", "rust")
JQ_ARGS = ["-n", "[1,2]|add"]

Run = Callable[[list[str], dict[str, str], Path], subprocess.CompletedProcess[bytes]]


def _env(store: Path, base_url: str) -> dict[str, str]:
    return clean_env(
        WASIVERSE_BASE_URL=base_url,
        WASIVERSE_ARTIFACTS=str(store),
        WASIVERSE_CACHE=str(TEST_CACHE_DIR),
    )


def _run(argv: list[str], env: dict[str, str], cwd: Path) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(argv, env=env, cwd=cwd, capture_output=True, stdin=subprocess.DEVNULL)


def _node() -> str:
    node = shutil.which("node")
    if node is None:
        pytest.skip("node is not on PATH")
    if not (NODE_PKG / "wasiverse.node").is_file():
        pytest.skip("the addon is not built: crates/wasiverse-node/wasiverse.node is absent")
    return node


def _node_script(tmp_path: Path, body: str) -> Path:
    script = tmp_path / f"script-{len(list(tmp_path.glob('script-*')))}.mjs"
    entry = json.dumps(str(NODE_PKG / "index.mjs"))
    script.write_text(f"import * as api from {entry};\n{body}\n", encoding="utf-8")
    return script


def _download(surface: str, env: dict[str, str], tmp_path: Path) -> None:
    """Download jq through one surface."""
    if surface == "command":
        done = _run([str(built_command()), "download", "jq"], env, tmp_path)
    elif surface == "python":
        code = "import wasiverse; wasiverse.download('jq')"
        done = _run([sys.executable, "-c", code], env, tmp_path)
    elif surface == "node":
        script = _node_script(tmp_path, 'await api.download(["jq"]);')
        done = _run([_node(), str(script)], env, tmp_path)
    else:
        done = _run([str(built_example("first_program"))], env, tmp_path)
    assert done.returncode == 0, (surface, done.stderr.decode())


def _run_jq(
    surface: str, env: dict[str, str], tmp_path: Path
) -> subprocess.CompletedProcess[bytes]:
    """Run `jq -n '[1,2]|add'` through one surface, which may not download."""
    if surface == "command":
        return _run([str(built_command()), "run", "jq", *JQ_ARGS], env, tmp_path)
    if surface == "python":
        code = (
            "import sys, wasiverse\n"
            f"done = wasiverse.run({JQ_ARGS!r}, program='jq')\n"
            "sys.stdout.buffer.write(done.stdout)\n"
            "sys.stderr.buffer.write(done.stderr)\n"
            "raise SystemExit(done.exit_code)\n"
        )
        return _run([sys.executable, "-c", code], env, tmp_path)
    if surface == "node":
        body = (
            f"const done = api.run('jq', {json.dumps(JQ_ARGS)});\n"
            "process.stdout.write(done.stdout);\nprocess.exitCode = done.exitCode;"
        )
        return _run([_node(), str(_node_script(tmp_path, body))], env, tmp_path)
    return _run([str(built_example("run_program")), "jq", *JQ_ARGS], env, tmp_path)


@pytest.mark.usefixtures("current_install")
@pytest.mark.parametrize("downloader", SURFACES)
def test_a_program_one_surface_downloads_is_found_by_the_others_with_no_request(
    downloader: str, tmp_path: Path
) -> None:
    require_built_guest("jq", JQ_FILES)
    store = tmp_path / "store"
    with serving() as server:
        env = _env(store, server.url)
        _download(downloader, env, tmp_path)
        assert server.hits == 2
        assert (store / release_tag() / "jq" / "jq.wasm").is_file()
        for runner in SURFACES:
            done = _run_jq(runner, env, tmp_path)
            assert (runner, done.returncode, done.stdout) == (runner, 0, b"3\n"), done.stderr
        assert server.hits == 2


def test_a_rust_run_of_a_program_not_downloaded_fails_naming_the_download(
    tmp_path: Path,
) -> None:
    exe = built_example("run_program")
    with serving() as server:
        env = _env(tmp_path / "store", server.url)
        done = _run([str(exe), "jq", *JQ_ARGS], env, tmp_path)
        assert done.returncode == 3, done.stderr.decode()
        assert b"wasiverse download jq" in done.stderr
        assert done.stdout == b""
        assert server.hits == 0
    assert not (tmp_path / "store").exists()


def test_a_node_run_of_a_program_not_downloaded_throws_not_installed(tmp_path: Path) -> None:
    body = (
        "for (const call of [() => api.run('jq', ['-n', '1']), () => api.runAsync('jq', [])]) {\n"
        "  try { await call(); console.log('ran'); }\n"
        "  catch (e) { console.log(JSON.stringify([e.code, e.message])); }\n"
        "}"
    )
    script = _node_script(tmp_path, body)
    with serving() as server:
        done = _run([_node(), str(script)], _env(tmp_path / "store", server.url), tmp_path)
        assert done.returncode == 0, done.stderr.decode()
        for line in done.stdout.decode().splitlines():
            code, message = json.loads(line)
            assert code == "ERR_WASIVERSE_NOT_INSTALLED"
            assert "wasiverse download jq" in message
        assert len(done.stdout.decode().splitlines()) == 2
        assert server.hits == 0


def _typescript() -> tuple[str, Path]:
    """TypeScript's `tsc` and the folder holding Node's types, from `$WASIVERSE_TSC` or the path."""
    tsc = os.environ.get("WASIVERSE_TSC") or shutil.which("tsc")
    if tsc is None:
        pytest.skip(
            "TypeScript is not installed: the type check needs a pinned typescript and "
            "@types/node (tsc on PATH or $WASIVERSE_TSC)"
        )
    types = Path(tsc).resolve().parents[2] / "@types"
    if not (types / "node").is_dir():
        pytest.skip(f"@types/node is not installed beside TypeScript ({types / 'node'} absent)")
    return tsc, types


def test_the_node_readmes_example_type_checks_against_the_packages_types(tmp_path: Path) -> None:
    tsc, types = _typescript()
    readme = (NODE_PKG / "README.md").read_text(encoding="utf-8")
    code = readme.split("```js\n", 1)[1].split("```", 1)[0]
    (tmp_path / "node_modules").mkdir()
    (tmp_path / "node_modules" / "wasiverse").symlink_to(NODE_PKG, target_is_directory=True)
    (tmp_path / "example.mts").write_text(code, encoding="utf-8")
    config = {
        "compilerOptions": {
            "module": "nodenext",
            "moduleResolution": "nodenext",
            "target": "es2022",
            "strict": True,
            "noEmit": True,
            "typeRoots": [str(types)],
            "types": ["node"],
        },
        "files": ["example.mts"],
    }
    (tmp_path / "tsconfig.json").write_text(json.dumps(config), encoding="utf-8")
    done = _run(
        [tsc, "--noEmit", "-p", str(tmp_path / "tsconfig.json")], os.environ.copy(), tmp_path
    )
    assert done.returncode == 0, done.stdout.decode() + done.stderr.decode()
