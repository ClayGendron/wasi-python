"""The frames a Python program sees below its own: as many as the published runtime shows.

A program that reads its stack (`traceback.extract_stack()`, `inspect.stack()`, a logger's
`stacklevel`) sees the runtime's start-up frames too. The working-directory step and the host's
flags add none: a `-c` program sees 2 frames, 4 under the import-path prelude, and a session's
turn 3, on both binaries, with the host's flags given or not.
"""

from __future__ import annotations

from pathlib import Path

import pytest
import wasiverse
from wasiverse import Grant, Mount

from tests_wasiverse._fixtures import (
    _wasiverse_test_env,
    artifacts_ready,
    python_from_this_tree,
)
from tests_wasiverse._stored_modules import SyncProvider

__all__ = ["_wasiverse_test_env", "artifacts_ready", "python_from_this_tree"]

DEPTH = "import traceback; print(len(traceback.extract_stack()))"
BINARIES = pytest.mark.parametrize("snapshot", [True, False], ids=["snapshot", "plain"])


@BINARIES
def test_a_program_sees_the_published_number_of_frames(
    python_from_this_tree: Path, tmp_path: Path, snapshot: bool
) -> None:
    lib = [Grant(str(tmp_path), "/lib", writable=False)]
    mounts = [Mount(SyncProvider({"/work/x": b""}), "/")]
    for kw, want in (
        ({}, b"2\n"),
        ({"cwd": "/work", "mounts": mounts, "local_imports": True}, b"2\n"),
        ({"grants": lib, "import_path": ["/lib"]}, b"4\n"),
        ({"grants": lib, "import_path": ["/lib"], "cwd": "/work", "mounts": mounts}, b"4\n"),
    ):
        done = wasiverse.run("python", ["-c", DEPTH], snapshot=snapshot, **kw)
        assert (done.exit_code, done.stdout) == (0, want), (kw, done.stderr)
    for kw in ({}, {"grants": lib, "import_path": ["/lib"], "cwd": "/work", "mounts": mounts}):
        with wasiverse.open_session("python", snapshot=snapshot, **kw) as s:
            assert s.run(DEPTH).stdout == b"3\n", kw
