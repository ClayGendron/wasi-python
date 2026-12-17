"""Every catalogue program's first manual example, run by name through the command, Python, Node,
Bun and Rust against one store.

The store is made with no request: the guests this tree built are installed from their folder and
the Python set it staged is linked in place. A program whose files this tree has not built is
skipped, by name, and the summary says how many ran and how many were skipped; with none run it
begins `PROGRAMS SKIPPED` and never claims a pass. Each surface's exit code, stdout and stderr
must equal the command's byte for byte, and the command's must equal its recorded output.

Two variables turn a gap into a failure, and they say different things. Where
`WASIVERSE_REQUIRE_PROGRAM_CASES` is `1`, as in CI, Python's case must run on every surface: a
Python set that is not staged, or a surface that is absent, fails the run. Where
`WASIVERSE_REQUIRE_BUILT_GUESTS` is `1`, as in the release, every guest was just built here, so
a program whose files are missing fails at once instead of being skipped.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from tests_wasiverse._fixtures import REQUIRE_BUILT_GUESTS  # noqa: E402
from tests_wasiverse._install import built_command, built_example  # noqa: E402
from tests_wasiverse.first_examples import (  # noqa: E402
    command_argv,
    command_env,
    expected,
    first_example,
    missing_files,
    programs,
    stage,
)
from tests_wasiverse.manual_examples import FIXTURES_DIR, GUEST_FOLDER, Example  # noqa: E402

REQUIRE = "WASIVERSE_REQUIRE_PROGRAM_CASES"
SURFACES = ("python", "node", "bun", "command", "rust")
DRIVER = REPO_ROOT / "conformance" / "program_driver.mjs"
GRANT = f"{FIXTURES_DIR}:{GUEST_FOLDER}"

PYTHON_RUN = """
import sys, wasiverse
argv = sys.argv[2:]
grant = wasiverse.Grant(sys.argv[1], "{guest}")
done = wasiverse.run(argv[1:], program=argv[0], grants=[grant])
sys.stdout.buffer.write(done.stdout)
sys.stderr.buffer.write(done.stderr)
sys.stdout.flush()
raise SystemExit(125 if done.exit_code is None else done.exit_code)
"""

Outcome = tuple[int, bytes, bytes]
Surface = Callable[[Example], list[str]]


def _surfaces(command: Path, store: Path) -> dict[str, Surface]:
    """The command line that runs an example through each surface that is present here. The
    surfaces built in release come first, so a guest's compiled module is in the shared cache
    before the command and the Rust example, built for debugging, look for it."""
    surfaces: dict[str, Surface] = {
        "python": lambda ex: [
            sys.executable,
            "-c",
            PYTHON_RUN.format(guest=GUEST_FOLDER),
            str(FIXTURES_DIR),
            *ex.argv,
        ],
    }
    addon = REPO_ROOT / "crates" / "wasiverse-node" / "wasiverse.node"
    for runtime in ("node", "bun"):
        found = shutil.which(runtime)
        if found is None or not addon.is_file():
            print(f"skip {runtime}: {runtime} or the addon (wasiverse.node) is absent")
            continue
        surfaces[runtime] = lambda ex, rt=found: [rt, str(DRIVER), "--grant", GRANT, *ex.argv]
    surfaces["command"] = lambda ex: command_argv(command, store, ex)
    rust = built_example("run_program")
    surfaces["rust"] = lambda ex: [str(rust), "--grant", GRANT, *ex.argv]
    return surfaces


def summary(ran: list[str], skipped: list[str], surfaces: list[str]) -> str:
    """The last line: never a pass over nothing."""
    through = ", ".join(surfaces)
    if not ran:
        return f"PROGRAMS SKIPPED: no program ran; this tree has not built {', '.join(skipped)}."
    line = f"PROGRAMS PASS: {len(ran)} programs ({', '.join(ran)}), each through {through}"
    if skipped:
        return f"{line}; {len(skipped)} skipped ({', '.join(skipped)})."
    return f"{line}."


def required_missing(skipped: list[str], surfaces: list[str]) -> str | None:
    """Why a run that must run Python's case on every surface fails; `None` when it may go on."""
    if os.environ.get(REQUIRE) != "1":
        return None
    absent = [s for s in SURFACES if s not in surfaces]
    if "python" in skipped:
        return f"{REQUIRE}=1 and the Python set is not staged under build/artifacts"
    if absent:
        return f"{REQUIRE}=1 and these surfaces are absent: {', '.join(absent)}"
    return None


def _outcome(argv: list[str], env: dict[str, str], cwd: Path) -> Outcome:
    done = subprocess.run(argv, env=env, cwd=cwd, capture_output=True, stdin=subprocess.DEVNULL)
    return done.returncode, done.stdout, done.stderr


def run_program_cases() -> int:
    """Run every staged program's case on every surface; return the number of programs run."""
    recorded = expected()
    command = built_command()
    ran: list[str] = []
    skipped: list[str] = []
    with tempfile.TemporaryDirectory(prefix="wasiverse-programs-") as tmp:
        work = Path(tmp)
        store = work / "store"
        env = command_env()
        env["WASIVERSE_ARTIFACTS"] = str(store)
        surfaces = _surfaces(command, store)
        for prog in programs():
            name = str(prog["name"])
            missing = missing_files(name)
            if missing and os.environ.get(REQUIRE_BUILT_GUESTS) == "1":
                # The guests were just built here, so a missing one is a broken build.
                raise AssertionError(f"program {name}: {', '.join(missing)} is missing")
            if missing:
                print(f"skip {name}: this tree has not built {', '.join(missing)}")
                skipped.append(name)
                continue
            stage(command, store, name)
            ex = first_example(name)
            want = recorded[name]
            want_outcome = (
                want["exit_code"],
                str(want["stdout"]).encode(),
                str(want["stderr"]).encode(),
            )
            for surface, argv in surfaces.items():
                got = _outcome(argv(ex), env, work)
                if got != want_outcome:
                    raise AssertionError(
                        f"program {name} through {surface}: {got!r} != recorded {want_outcome!r}"
                    )
            ran.append(name)
        print(summary(ran, skipped, list(surfaces)))
        refusal = required_missing(skipped, list(surfaces))
        if refusal is not None:
            raise AssertionError(refusal)
    return len(ran)
