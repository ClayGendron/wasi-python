"""`python -m wasiverse`: run the `wasiverse` command this distribution downloaded beside it.

The command is the same binary the wheel puts on the path as `wasiverse`. It is found through the
distribution's own file list, which records where the installer put it whatever the install
scheme, so a virtual environment, a user install and a system install all find their own copy.
"""

from __future__ import annotations

import importlib.metadata
import os
import sys
from pathlib import Path

# The command's file name: `wasiverse`, or `wasiverse.exe` where executables carry the suffix.
_NAMES = ("wasiverse", "wasiverse.exe")


def command_path() -> Path | None:
    """The downloaded `wasiverse` command, or None when this install has none."""
    try:
        files = importlib.metadata.files("wasiverse") or []
    except importlib.metadata.PackageNotFoundError:
        return None
    for f in files:
        # The package's own files live under `wasiverse/`; the command sits in the scripts folder.
        if f.name in _NAMES and f.parts[0] != "wasiverse":
            path = Path(str(f.locate())).resolve()
            if path.is_file():
                return path
    return None


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    path = command_path()
    if path is None:
        print(
            "wasiverse: this install has no wasiverse command; reinstall the wasiverse wheel",
            file=sys.stderr,
        )
        return 1
    if path.suffix != ".exe":
        # The command takes this process's place: its streams, its signals and its exit status.
        os.execv(path, [str(path), *args])
    import signal
    import subprocess

    # An `.exe` runs where there is no exec that keeps the console: Ctrl-C reaches the child,
    # which decides; this process waits and ends with the child's status, not a traceback.
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    return subprocess.call([str(path), *args])


if __name__ == "__main__":
    sys.exit(main())
