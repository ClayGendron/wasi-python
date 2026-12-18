"""Run unmodified legacy `tests/checks/` tests directly against the `wasiverse` engine.

Injects a `wasi_python` compatibility shim backed by `wasiverse` and routes `harness.guest.run`
through `wasiverse`'s Rust `SandboxEngine` (without editing a single byte in `src/` or `tests/`).

Usage:
    uv run --no-sync python tests_wasiverse/run_legacy_parity.py --fast
    uv run --no-sync python tests_wasiverse/run_legacy_parity.py --upstream
    uv run --no-sync python tests_wasiverse/run_legacy_parity.py tests/checks/test_v1_4_results.py
"""

from __future__ import annotations

import itertools
import os
import shutil
import sys
import types
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
TESTS_DIR = REPO_ROOT / "tests"

# Curated cross-section of real unmodified legacy `tests/checks/` node IDs spanning sealed
# isolation, hostile-guest containment, data stack, matplotlib, zip directory reader, end-of-call
# teardown, embedding, results, sessions, checkpointing, and starting-image snapshots.
FAST_LEGACY_NODES: tuple[str, ...] = (
    "tests/checks/test_v1_2_portable_and_sealed.py::test_guest_runs_here[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_read_only_grant_refuses_every_write[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_nothing_is_writable_by_default[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_call_that_raises_writes_nothing_back",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_provider_fault_never_escapes[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_write_half_fault_never_escapes[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_writable_place_never_serves_the_import_path[snapshot]",
    "tests/checks/test_v1_2_hostile_guest.py::test_a_drive_prefixed_name_stays_in_its_folder[read-only-no-mount]",
    "tests/checks/test_v1_3_data_stack.py::test_numpy_and_pandas_are_builtin_at_manifest_versions[snapshot]",
    "tests/checks/test_v1_3_matplotlib.py::test_matplotlib_finds_its_data_through_the_runner",
    "tests/checks/test_v1_3_the_zips_directory.py::test_the_zip_reader_is_ours_from_the_first_import[snapshot]",
    "tests/checks/test_v1_3_the_zips_directory.py::test_resources_read_as_zipfile_reads_them[snapshot]",
    "tests/checks/test_v1_3_upstream_suites.py::test_every_compiled_family_has_its_smoke_cover",
    "tests/checks/test_v1_3_upstream_suites.py::test_upstream_files_are_well_formed",
    "tests/checks/test_v1_4_the_end_of_a_call.py::test_a_failed_new_in_teardown_ends_as_native[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_door_without_a_host_says_so[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_door_round_trips_bytes_through_a_host[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_run_returns_the_exit_code[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_run_reads_argv_and_environment_each_call[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_main_starts_as_native[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_uncaught_errors_print_as_native[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_runner_runs_a_program_in_one_call",
    "tests/checks/test_v1_4_embedding.py::test_runner_binds_a_host",
    "tests/checks/test_v1_4_embedding.py::test_runner_stops_a_runaway_guest_by_fuel",
    "tests/checks/test_v1_4_embedding.py::test_runner_caps_memory",
    "tests/checks/test_v1_4_embedding.py::test_a_writable_mount_serves_writes[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_a_mount_at_the_root[snapshot]",
    "tests/checks/test_v1_4_embedding.py::test_a_write_halfs_raised_oserror_is_a_refusal",
    "tests/checks/test_v1_4_embedding.py::test_the_request_byte_budget_holds",
    "tests/checks/test_v1_4_embedding.py::test_cancelling_run_async_cancels_an_async_tool",
    "tests/checks/test_v1_4_embedding.py::test_cancelling_an_async_call_during_a_tool_call",
    "tests/checks/test_v1_4_results.py::test_a_c_programs_last_expression_is_its_value",
    "tests/checks/test_v1_4_results.py::test_a_display_falls_between_two_prints",
    "tests/checks/test_v1_4_results.py::test_figures_are_sent_at_show_and_at_the_end_of_a_cell",
    "tests/checks/test_v1_4_results.py::test_without_results_stdout_is_todays",
    "tests/checks/test_v1_4_sessions.py::test_state_crosses_turns",
    "tests/checks/test_v1_4_sessions.py::test_the_last_expression_is_echoed",
    "tests/checks/test_v1_4_sessions.py::test_an_exception_or_an_exit_keeps_the_session",
    "tests/checks/test_v1_4_sessions.py::test_os_exit_and_a_trap_end_the_session",
    "tests/checks/test_v1_4_sessions.py::test_sessions_share_nothing",
    "tests/checks/test_v1_4_sessions.py::test_per_turn_limits_are_per_turn",
    "tests/checks/test_v1_4_sessions.py::test_close_runs_python_shutdown",
    "tests/checks/test_v1_4_sessions.py::test_mounts_and_grants_across_turns",
    "tests/checks/test_v1_4_checkpoint.py::test_names_a_frame_and_a_model_carry_to_every_start",
    "tests/checks/test_v1_4_checkpoint.py::test_an_open_file_is_refused_and_the_session_goes_on",
    "tests/checks/test_v1_4_starting_image.py::test_a_snapshot_saved_and_loaded_runs",
    "tests/checks/test_v1_4_starting_image.py::test_a_session_starts_from_a_snapshot",
)

_RUN_IDS = itertools.count()

# wasi_python's `run`, `run_async`, `packages` and `Session` mean Python and take no program's
# name; wasiverse's take the program's name first. The legacy checks call the first form, so the
# shim turns it into the second.
_LEGACY_RUN_SOURCE = """
import wasiverse as _wasiverse
from wasiverse._artifacts import artifact_dir, artifacts
from wasiverse._types import Artifacts

ArtifactsMissing = _wasiverse.NotInstalled
HandleMount = _wasiverse.Mount


def _legacy(fn, args, kwargs):
    # wasi_python's calls name the Python set's files, its plain binary and a cache folder, which
    # wasiverse's public calls no longer take, so they go to the layer below.
    from wasiverse import _run
    from wasiverse._wasiverse import _bound

    legacy = {k: kwargs.pop(k) for k in ("snapshot", "artifacts", "cache_dir") if k in kwargs}
    params = _run.call_params(_bound(fn, ("python", *args), kwargs))
    snapshot = legacy.pop("snapshot", None)
    params["snapshot"] = True if snapshot is None else snapshot
    params.update(legacy)
    return params


def run(argv, **kwargs):
    from wasiverse import _runner

    return _runner._run_sync_impl(_legacy(_wasiverse.run, (argv,), kwargs))


async def run_async(argv, **kwargs):
    from wasiverse import _runner

    params = _legacy(_wasiverse.run_async, (argv,), kwargs)
    executor = params.pop("executor")
    return await _runner._run_async_impl(params, executor)


def packages(artifacts=None):
    return _wasiverse.packages("python")


def make_snapshot(code, **kwargs):
    return _wasiverse.make_snapshot("python", code, **kwargs)


def make_package_snapshot(packages=None, **kwargs):
    wanted = True if packages is None else packages
    return _wasiverse.make_snapshot("python", packages=wanted, **kwargs)


class Session(_wasiverse.Session):
    def __init__(self, **kwargs):
        self._init_from_params(_legacy(_wasiverse.open_session, (), kwargs))

    def checkpoint(self):
        return self.snapshot()
"""
_SHA_CACHE: dict[tuple[str, int, int], str] = {}


def install_wasi_python_shim() -> None:
    """Bind `wasi_python` and submodules in `sys.modules` directly onto `wasiverse`."""
    import wasiverse
    import wasiverse._process as wv_process
    import wasiverse._tool_host as wv_tool_host
    import wasiverse.cli as wv_cli
    import wasiverse.tools as wv_tools

    shim = types.ModuleType("wasi_python")
    shim.__doc__ = "Compatibility shim routing legacy `wasi_python` calls onto `wasiverse`."
    shim.__path__ = []
    shim.__all__ = list(wasiverse.__all__)
    for name in wasiverse.__all__:
        setattr(shim, name, getattr(wasiverse, name))
    exec(compile(_LEGACY_RUN_SOURCE, "<wasi_python shim>", "exec"), shim.__dict__)
    shim.tools = wv_tools  # type: ignore[attr-defined]
    shim.cli = wv_cli  # type: ignore[attr-defined]
    shim.runner = shim  # type: ignore[attr-defined]
    shim._process = wv_process  # type: ignore[attr-defined]
    shim._tool_host = wv_tool_host  # type: ignore[attr-defined]
    sys.modules["wasi_python"] = shim
    sys.modules["wasi_python.tools"] = wv_tools
    sys.modules["wasi_python.cli"] = wv_cli
    sys.modules["wasi_python.runner"] = shim
    sys.modules["wasi_python._process"] = wv_process
    sys.modules["wasi_python._tool_host"] = wv_tool_host


def _write_subprocess_shim_package(parent: Path) -> Path:
    """Materialize a temporary `wasi_python` shim package delegating to `wasiverse`."""
    pkg = parent / "wasi_python"
    pkg.mkdir(parents=True, exist_ok=True)
    (pkg / "__init__.py").write_text(
        "from wasiverse import *  # noqa: F403\n"
        "from wasiverse import __all__ as __all__\n"
        "from wasiverse import _process as _process\n"
        "from wasiverse import _tool_host as _tool_host\n"
        "from wasiverse import cli as cli\n"
        "from wasiverse import tools as tools\n"
        "import sys as _sys\n"
        "runner = _sys.modules[__name__]\n" + _LEGACY_RUN_SOURCE,
        encoding="utf-8",
    )
    (pkg / "tools.py").write_text(
        "from wasiverse.tools import *  # noqa: F403\n"
        "from wasiverse.tools import __all__ as __all__\n",
        encoding="utf-8",
    )
    (pkg / "cli.py").write_text(
        "from wasiverse.cli import *  # noqa: F403\nfrom wasiverse.cli import main as main\n",
        encoding="utf-8",
    )
    (pkg / "runner.py").write_text(
        "from wasiverse import *  # noqa: F403\nfrom wasiverse import __all__ as __all__\n"
        + _LEGACY_RUN_SOURCE,
        encoding="utf-8",
    )
    (pkg / "_process.py").write_text(
        "from wasiverse._process import *  # noqa: F403\n",
        encoding="utf-8",
    )
    (pkg / "_tool_host.py").write_text(
        "from wasiverse._tool_host import *  # noqa: F403\n",
        encoding="utf-8",
    )
    (pkg / "__main__.py").write_text(
        "from wasiverse.cli import main\nraise SystemExit(main())\n",
        encoding="utf-8",
    )
    return parent


def install_guest_driver_shim() -> None:
    """Route `harness.guest.run` through public `wasiverse.run` / `wasiverse` Rust engine."""
    if str(TESTS_DIR) not in sys.path:
        sys.path.insert(0, str(TESTS_DIR))
    import threading

    import wasiverse
    from wasiverse import _artifacts, _run, _runner
    from wasiverse._process import process
    from wasiverse._wasiverse import _bound

    from harness import guest as legacy_guest
    from harness import litter

    peak_mem_tls = threading.local()
    orig_build_completed = _runner._build_completed

    def _recording_build_completed(
        out: dict[str, Any],
        *,
        dispatcher: Any,
        router: Any,
        image_sha256: str | None,
    ) -> Any:
        peak_mem_tls.last = int(out.get("peak_memory_bytes") or 0)
        return orig_build_completed(
            out, dispatcher=dispatcher, router=router, image_sha256=image_sha256
        )

    _runner._build_completed = _recording_build_completed  # type: ignore[assignment]

    def _can_use_public_python_run(
        wasm_path: Path,
        stdlib: Path | None,
        root_writable: bool,
        image: bytes | None,
        preopens: list[tuple[str, Path, bool]] | None,
    ) -> tuple[bool, bool, Any | None]:
        if image is not None or not root_writable or stdlib is None:
            return False, False, None
        for guest_path, _, _ in preopens or ():
            if guest_path == "/usr/local/lib" or guest_path.startswith("/usr/local/lib/"):
                return False, False, None
        try:
            found = _artifacts.artifacts()
        except wasiverse.NotInstalled:
            return False, False, None
        if stdlib.resolve() != found.stdlib_zip.resolve():
            return False, False, None
        if wasm_path == found.snapshot.resolve():
            return True, True, found
        if wasm_path == found.plain.resolve():
            return True, False, found
        return False, False, None

    def _watched(
        root: Path,
        root_writable: bool,
        preopens: list[tuple[str, Path, bool]] | None,
        preopens_first: bool,
    ) -> list[tuple[str, str, bool]]:
        # The folders a run is given, as (host folder, guest path, writable): a file a desktop
        # process drops into one changes what the guest lists and its fuel, so the run is
        # refused and named instead of measured.
        top = (str(root), "/", root_writable)
        extra = [(str(host_dir), guest_path, w) for guest_path, host_dir, w in preopens or ()]
        return [*extra, top] if preopens_first else [top, *extra]

    def _wasiverse_guest_run(
        wasm: Path,
        argv: list[str],
        *,
        workdir: Path,
        python_version: str | None = None,
        stdlib: Path | None = None,
        files: Mapping[str, bytes | str] | None = None,
        env: Mapping[str, str] | None = None,
        host: Callable[[bytes], bytes] | None = None,
        fuel: int = legacy_guest.DEFAULT_FUEL,
        preopens: list[tuple[str, Path, bool]] | None = None,
        preopens_first: bool = False,
        mpl_data: bool = False,
        own: Any = None,
        measured: bool = True,
        host_roots: Sequence[Path] = (),
        clock_step_ns: int = legacy_guest.CLOCK_STEP_NS,
        root_writable: bool = True,
        image: bytes | None = None,
        memory_limit: int | None = None,
    ) -> Any:
        del own, measured, host_roots
        base = workdir / f"wv-run-{next(_RUN_IDS)}"
        root = base / "root"
        root.mkdir(parents=True, exist_ok=True)
        for guest_path, content in (files or {}).items():
            dest = root / guest_path.lstrip("/")
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(content.encode() if isinstance(content, str) else content)

        det = wasiverse.DeterminismConfig(
            seed=b"\x00" * 32,
            realtime_start_ns=legacy_guest.REALTIME_START_NS,
            monotonic_start_ns=0,
            tick_per_call_ns=clock_step_ns,
            sort_readdir=True,
            normalize_filestat=True,
        )
        wasm_path = Path(wasm).resolve()
        mem_cap = memory_limit if memory_limit is not None else 1024 * 1024 * 1024

        use_pub, use_snap, found_art = _can_use_public_python_run(
            wasm_path, stdlib, root_writable, image, preopens
        )
        if use_pub and found_art is not None:
            had_tmp = (root / "tmp").exists()
            pub_grants = [
                wasiverse.Grant(str(host_dir), guest_path, writable=writable)
                for guest_path, host_dir, writable in (preopens or ())
            ]
            peak_mem_tls.last = 0
            watch = litter.Watch(_watched(root, True, preopens, preopens_first))
            # The legacy suite names the Python set's files and its plain binary, which the
            # public call no longer takes, so the call goes to the layer below it.
            params = _run.call_params(
                _bound(
                    wasiverse.run,
                    ("python", argv),
                    {
                        "root": str(root),
                        "grants": pub_grants,
                        "env": dict(sorted((env or {}).items())),
                        "host": host,
                        "fuel": fuel,
                        "deadline_s": None,
                        "memory_bytes": mem_cap,
                        "output_bytes": None,
                        "max_file_calls": None,
                        "max_host_request_bytes": 16 * 1024 * 1024,
                        "max_open_files": 4096,
                        "determinism": det,
                    },
                )
            )
            params["snapshot"], params["artifacts"] = use_snap, found_art
            completed = _runner._run_sync_impl(params)
            if not had_tmp and (root / "tmp").is_dir():
                try:
                    (root / "tmp").rmdir()
                except OSError:
                    pass
            exit_code = completed.exit_code
            if completed.trapped == "out of fuel":
                exit_code = None
            result = legacy_guest.Result(
                exit_code=exit_code,
                stdout=completed.stdout,
                stderr=completed.stderr,
                trapped=completed.trapped,
                fuel=int(completed.fuel_used or 0),
                root=root,
                trap_cause=completed.trapped,
                memory_size=int(getattr(peak_mem_tls, "last", 0)),
            )
            watch.after()
            return result

        grants: list[wasiverse.Grant] = []
        runtime_dirs: list[tuple[str, str, bool]] = []
        if stdlib is not None:
            if python_version is None:
                raise ValueError("a stdlib needs the python version that names it")
            (root / "usr" / "local" / "lib").mkdir(parents=True, exist_ok=True)
            lib_dir = base / "lib"
            lib_dir.mkdir(parents=True, exist_ok=True)
            dest_name = legacy_guest.stdlib_name(python_version, stdlib)
            if stdlib.is_dir():
                shutil.copytree(stdlib, lib_dir / dest_name)
            else:
                try:
                    os.link(stdlib, lib_dir / dest_name)
                except OSError:
                    shutil.copyfile(stdlib, lib_dir / dest_name)
            grants.append(wasiverse.Grant(str(lib_dir), "/usr/local/lib", writable=False))
            runtime_dirs.append((str(lib_dir), "/usr/local/lib", False))
            if mpl_data and stdlib.is_file():
                mpl_dir = legacy_guest.mpl_data_dir(stdlib, workdir)
                mpl_guest = f"/usr/local/lib/{dest_name}/matplotlib/mpl-data"
                grants.append(wasiverse.Grant(str(mpl_dir), mpl_guest, writable=False))
                runtime_dirs.append((str(mpl_dir), mpl_guest, False))

        for guest_path, host_dir, writable in preopens or ():
            grants.append(wasiverse.Grant(str(host_dir), guest_path, writable=writable))

        # Low-level fallback for raw linear-memory `image` bytes, read-only root, or custom stdlib.
        import hashlib

        st = wasm_path.stat()
        sha_key = (str(wasm_path), st.st_size, st.st_mtime_ns)
        expected_sha = _SHA_CACHE.get(sha_key)
        if expected_sha is None:
            h = hashlib.sha256()
            with wasm_path.open("rb") as fh:
                for chunk in iter(lambda: fh.read(1 << 20), b""):
                    h.update(chunk)
            expected_sha = h.hexdigest()
            _SHA_CACHE[sha_key] = expected_sha
        proc_state = process()
        eng = proc_state.run_engine(
            cache_dir=None,
            disable_cache=False,
            canonicalize_nans=False,
            memory_bytes=mem_cap,
        )
        pre = proc_state.load_pre_module(
            eng, str(wasm_path), expected_sha256=expected_sha, allow_host_door=True
        )
        native_snap = None
        if image is not None:
            native_snap = proc_state.load_native().NativeSnapshot.from_raw_bytes(bytes(image))
        target = _runner._RunTarget(
            engine=eng,
            pre=pre,
            guest_args=[legacy_guest.ARGV0, *argv],
            entrypoint="reactor",
            stdlib_zip=None,
            ver_tag=None,
            native_snap=native_snap,
            image_sha=None,
            artifact_dirs=_artifacts.best_effort_artifact_dirs(),
            inject_python_env=False,
        )
        checked_grants = _runner._check_grants(grants, reserve_stdlib=False)
        fs_layout = _runner._prepare_filesystem_layout(
            root=str(root) if root_writable else False,
            grants=checked_grants,
            mounts=(),
            python_stdlib_zip=None,
            python_version_tag=None,
            memory_bytes=mem_cap,
            inject_home=False,
        )
        if not root_writable:
            native_grants, inline_mounts, dispatcher, guest_home, private_root = fs_layout
            native_grants = [
                (str(root), "/", False),
                *native_grants,
            ]
            fs_layout = (native_grants, inline_mounts, dispatcher, guest_home, private_root)
        limits = _runner._CheckedLimits(
            fuel=fuel,
            deadline_s=None,
            memory_bytes=mem_cap,
            output_bytes=None,
            file_calls=None,
            tool_calls=None,
            host_request_bytes=16 * 1024 * 1024,
            tool_request_bytes=16 * 1024 * 1024,
            open_files=4096,
        )
        watch = litter.Watch(
            [*runtime_dirs, *_watched(root, root_writable, preopens, preopens_first)]
        )
        ctx = _runner._start_prepared_run(
            target=target,
            fs_layout=fs_layout,
            checked_env=dict(sorted((env or {}).items())),
            checked_stdin=b"",
            checked_on_output=None,
            checked_keep="head",
            host=host,
            tools=None,
            gate=None,
            results_mode=None,
            limits=limits,
            determinism=det,
            cancel=None,
            loop=None,
        )
        machine = ctx["machine"]
        try:
            done = _runner._drive_step_machine_sync(
                machine,
                dispatcher=ctx["dispatcher"],
                router=ctx["router"],
                relay=ctx["relay"],
                cancel=ctx["cancel"],
                deadline_s=ctx["deadline_s"],
            )
            out = done["output"]
        finally:
            machine.close()
            ctx["router"].close()
            if ctx["private_root"] is not None:
                ctx["private_root"].cleanup()

        trapped = out.get("trapped")
        exit_code = out.get("exit_code")
        if trapped == "out of fuel":
            exit_code = None
        result = legacy_guest.Result(
            exit_code=exit_code,
            stdout=bytes(out.get("stdout", b"")),
            stderr=bytes(out.get("stderr", b"")),
            trapped=trapped,
            fuel=int(out.get("fuel_used") or 0),
            root=root,
            trap_cause=trapped,
            memory_size=int(out.get("peak_memory_bytes") or 0),
        )
        watch.after()
        return result

    legacy_guest.run = _wasiverse_guest_run  # type: ignore[assignment]


UPSTREAM_RELEASE_FILES: tuple[str, ...] = (
    "tests/checks/test_v1_3_upstream_suites.py",
    "tests/checks/test_v1_3_data_stack.py",
    "tests/checks/test_v1_3_default_profile.py",
    "tests/checks/test_v1_3_drawing.py",
    "tests/checks/test_v1_3_lxml.py",
    "tests/checks/test_v1_3_matplotlib.py",
    "tests/checks/test_v1_3_regex.py",
    "tests/checks/test_v1_3_rust.py",
    "tests/checks/test_v1_3_scipy.py",
    "tests/checks/test_v1_3_the_zips_directory.py",
)

UPSTREAM_META_NODES: tuple[str, ...] = (
    "tests/checks/test_v1_3_upstream_suites.py::test_every_compiled_family_has_its_smoke_cover",
    "tests/checks/test_v1_3_upstream_suites.py::test_upstream_files_are_well_formed",
)

LEGACY_V12_V14_SHARD_FILES: dict[str, tuple[str, ...]] = {
    "legacy-v14-core": (
        "tests/checks/test_v1_2_portable_and_sealed.py",
        "tests/checks/test_v1_4_results.py",
        "tests/checks/test_v1_4_checkpoint.py",
        "tests/checks/test_v1_4_starting_image.py",
        "tests/checks/test_v1_4_sessions.py",
    ),
    "legacy-v14-teardown": ("tests/checks/test_v1_4_the_end_of_a_call.py",),
    "legacy-v14-embedding": ("tests/checks/test_v1_4_embedding.py",),
    "legacy-v12-hostile": ("tests/checks/test_v1_2_hostile_guest.py",),
}


def legacy_excluded_matchers() -> tuple[frozenset[str], tuple[str, ...]]:
    """Return exact node IDs and prefixes marked legacy_runner_internal in parity_map.toml."""
    import tomllib

    doc = tomllib.loads((Path(__file__).resolve().parent / "parity_map.toml").read_text("utf-8"))
    nodes: set[str] = set()
    prefixes: list[str] = []
    for entry in doc["mappings"]:
        if entry["category"] != "legacy_runner_internal":
            continue
        if "node" in entry:
            nodes.add(str(entry["node"]))
        elif "prefix" in entry:
            prefixes.append(str(entry["prefix"]))
    return frozenset(nodes), tuple(prefixes)


def legacy_shard_nodes(shard_name: str) -> list[str]:
    """Return all runnable unmodified legacy node IDs for a `legacy-*` Stage-2 shard."""
    import json

    files = LEGACY_V12_V14_SHARD_FILES[shard_name]
    accepted_path = REPO_ROOT.joinpath("context", "progress", "accepted.json")
    accepted = sorted(json.loads(accepted_path.read_text(encoding="utf-8"))["checks"])
    ex_nodes, ex_prefixes = legacy_excluded_matchers()
    out: list[str] = []
    for key in accepted:
        if not any(key.startswith(f"{f}::") for f in files):
            continue
        if key in ex_nodes or any(key.startswith(p) for p in ex_prefixes):
            continue
        out.append(key)
    return out


def list_upstream_shards() -> list[str]:
    """Return every Stage-2 shard: upstream-meta, legacy v1.2/v1.4, upstream groups, and v1.3."""
    import tomllib

    shards_path = TESTS_DIR / "release_shards.toml"
    doc = tomllib.loads(shards_path.read_text(encoding="utf-8"))
    shards: dict[str, dict[str, Any]] = doc["shard"]
    selected: list[str] = ["upstream-meta", *LEGACY_V12_V14_SHARD_FILES]
    for name, cfg in shards.items():
        systems = set(cfg.get("systems") or ())
        if "groups" in cfg and (systems & {"linux", "release"}):
            selected.append(name)
        elif "linux" in systems and any("test_v1_3_" in f for f in (cfg.get("files") or ())):
            selected.append(name)
    return selected


_ALLOWED_CI_SKIPS: frozenset[tuple[str, str, str]] = frozenset(
    {
        (
            "tests.checks.test_v1_3_data_stack",
            "test_goldens_reproduce_under_the_pinned_oracle",
            "needs: oracle",
        ),
    }
)


def _check_junit_xml_fail_closed(xml_path: Path) -> int | None:
    """Parse JUnit XML counts and return exit code 1 if any disallowed skip/fail or 0 pass ran."""
    import xml.etree.ElementTree as ET

    if not xml_path.is_file():
        print(f"FAIL-CLOSED: missing JUnit XML report at {xml_path}", file=sys.stderr)
        return 1
    root = ET.fromstring(xml_path.read_text(encoding="utf-8"))
    suites = [root] if root.tag == "testsuite" else list(root.findall("testsuite"))
    total = sum(int(s.attrib.get("tests", "0")) for s in suites)
    failures = sum(int(s.attrib.get("failures", "0")) for s in suites)
    errors = sum(int(s.attrib.get("errors", "0")) for s in suites)
    xfailed = 0
    allowed_skips = 0
    disallowed_skips: list[tuple[str, str, str]] = []
    for tc in root.iter("testcase"):
        sk = tc.find("skipped")
        if sk is None:
            continue
        skip_type = sk.attrib.get("type", "")
        msg = (sk.attrib.get("message") or (sk.text or "")).strip()
        if skip_type == "pytest.xfail":
            # Verified against tests/known_gaps.toml by the legacy judge plugin; an unapproved
            # xfail or wrong failure reason already turns into a failure in pytest.
            xfailed += 1
            continue
        cls = tc.attrib.get("classname", "")
        name = tc.attrib.get("name", "")
        if (cls, name, msg) in _ALLOWED_CI_SKIPS:
            allowed_skips += 1
            continue
        disallowed_skips.append((cls, name, msg))
    passed = total - failures - errors - xfailed - allowed_skips - len(disallowed_skips)
    if disallowed_skips or failures > 0 or errors > 0 or passed <= 0:
        for cls, name, msg in disallowed_skips[:10]:
            print(f"FAIL-CLOSED SKIPPED: {cls}::{name}: {msg}", file=sys.stderr)
        print(
            f"FAIL-CLOSED: total={total} passed={passed} xfailed={xfailed} "
            f"allowed_skips={allowed_skips} disallowed_skips={len(disallowed_skips)} "
            f"failures={failures} errors={errors}",
            file=sys.stderr,
        )
        return 1
    return None


def run_pytest_on_wasiverse(pytest_args: list[str], *, fail_on_skip: bool = False) -> int:
    """Install in-process and subprocess shims and execute pytest on the requested legacy nodes."""
    import tempfile

    import pytest
    from wasiverse._process import process

    os.environ.setdefault("WASIVERSE_ARTIFACTS", str(REPO_ROOT / "build" / "artifacts"))
    if "WASI_PYTHON_ARTIFACTS" not in os.environ:
        try:
            from wasiverse import _artifacts

            resolved_py_dir = _artifacts.artifact_dir()
            os.environ["WASI_PYTHON_ARTIFACTS"] = str(resolved_py_dir)
        except Exception:
            os.environ["WASI_PYTHON_ARTIFACTS"] = str(REPO_ROOT / "build" / "artifacts")
    if "WASIVERSE_CACHE" not in os.environ:
        default_cache = (
            process()
            .run_engine(cache_dir=None, disable_cache=False, canonicalize_nans=False)
            .cache_dir()
        )
        if default_cache:
            os.environ["WASIVERSE_CACHE"] = default_cache
    install_wasi_python_shim()
    install_guest_driver_shim()

    prev_pythonpath = os.environ.get("PYTHONPATH")
    with tempfile.TemporaryDirectory(prefix="wasiverse-shim-") as shim_td:
        shim_root = _write_subprocess_shim_package(Path(shim_td))
        os.environ["PYTHONPATH"] = (
            f"{shim_root}{os.pathsep}{prev_pythonpath}" if prev_pythonpath else str(shim_root)
        )
        try:
            check_xml = fail_on_skip and "--collect-only" not in pytest_args
            if not check_xml:
                full_args = ["-o", "addopts=", "-p", "no:faulthandler", "--no-header", *pytest_args]
                return int(pytest.main(full_args))
            junit_path = Path(shim_td) / "results.xml"
            full_args = [
                "-o",
                "addopts=",
                "-p",
                "no:faulthandler",
                "--no-header",
                f"--junitxml={junit_path}",
                *pytest_args,
            ]
            rc = int(pytest.main(full_args))
            gate_rc = _check_junit_xml_fail_closed(junit_path)
            if gate_rc is not None:
                return gate_rc if rc == 0 else rc
            return rc
        finally:
            if prev_pythonpath is None:
                os.environ.pop("PYTHONPATH", None)
            else:
                os.environ["PYTHONPATH"] = prev_pythonpath


def main(argv: list[str] | None = None) -> int:
    import json

    raw = list(sys.argv[1:] if argv is None else argv)
    if any(tok in ("-h", "--help") for tok in raw):
        print(
            "Usage: run_legacy_parity.py [--fast | --upstream | --upstream-shard NAME | "
            "--list-upstream-shards] [--fail-on-skip] [pytest_args...]"
        )
        return 0
    if "--list-upstream-shards" in raw:
        print(json.dumps(list_upstream_shards()))
        return 0
    fast = False
    upstream = False
    upstream_shard: str | None = None
    fail_on_skip = False
    rest: list[str] = []
    idx = 0
    while idx < len(raw):
        tok = raw[idx]
        if tok == "--fast":
            fast = True
        elif tok == "--upstream":
            upstream = True
        elif tok == "--fail-on-skip":
            fail_on_skip = True
        elif tok == "--upstream-shard":
            idx += 1
            if idx >= len(raw):
                print("error: --upstream-shard requires a shard name", file=sys.stderr)
                return 2
            upstream_shard = raw[idx]
        elif tok.startswith("--upstream-shard="):
            upstream_shard = tok.split("=", 1)[1]
        else:
            rest.append(tok)
        idx += 1
    modes = int(fast) + int(upstream) + int(upstream_shard is not None)
    if modes > 1:
        print(
            "error: pass only one of --fast, --upstream, or --upstream-shard",
            file=sys.stderr,
        )
        return 2
    targets: list[str] = []
    if fast:
        targets.extend(FAST_LEGACY_NODES)
    elif upstream_shard == "upstream-meta":
        fail_on_skip = True
        targets.extend(UPSTREAM_META_NODES)
    elif upstream_shard in LEGACY_V12_V14_SHARD_FILES:
        fail_on_skip = True
        targets.extend(legacy_shard_nodes(upstream_shard))
    elif upstream_shard is not None:
        fail_on_skip = True
        targets.append(f"--shard={upstream_shard}")
        targets.extend(UPSTREAM_RELEASE_FILES)
    elif upstream:
        fail_on_skip = True
        if "--tier" not in rest:
            targets.extend(["--tier", "release"])
        targets.extend(UPSTREAM_RELEASE_FILES)
    targets.extend(rest)
    if not targets:
        print(
            "error: pass --fast, --upstream, --upstream-shard NAME, or explicit pytest targets",
            file=sys.stderr,
        )
        return 2
    return run_pytest_on_wasiverse(targets, fail_on_skip=fail_on_skip)


if __name__ == "__main__":
    raise SystemExit(main())
