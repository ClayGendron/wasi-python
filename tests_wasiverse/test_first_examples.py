"""The command's output for the first example of each catalogue program's manual: exit status,
standard output and standard error, byte for byte as recorded in `expected/first_examples.json`.
The record was taken from the command before its run path moved into the library, so a change to
how the command prepares or drives a run that alters a byte fails here."""

from __future__ import annotations

import subprocess
from pathlib import Path

import pytest

from tests_wasiverse import first_examples as fe
from tests_wasiverse._fixtures import _skip_or_fail, built_guests_required
from tests_wasiverse._install import built_command

PROGRAMS = [str(p["name"]) for p in fe.programs()]


def test_every_catalogue_program_has_a_recorded_first_example() -> None:
    recorded = fe.expected()
    assert sorted(recorded) == sorted(PROGRAMS)
    for name in PROGRAMS:
        assert recorded[name]["argv"] == list(fe.first_example(name).argv), name


@pytest.mark.parametrize("program", PROGRAMS)
def test_the_commands_first_example_output_is_the_recorded_one(
    program: str, tmp_path: Path
) -> None:
    missing = fe.missing_files(program)
    if missing:
        reason = f"the {program} guest is not staged: {', '.join(missing)} absent"
        if program == "python":
            _skip_or_fail(reason)
        elif built_guests_required():
            pytest.fail(reason, pytrace=False)
        pytest.skip(reason)
    cmd = built_command()
    store = tmp_path / "store"
    fe.stage(cmd, store, program)
    ex = fe.first_example(program)
    done = subprocess.run(
        fe.command_argv(cmd, store, ex),
        env=fe.command_env(),
        capture_output=True,
        stdin=subprocess.DEVNULL,
    )
    got = fe.as_record(ex, done.returncode, done.stdout, done.stderr)
    assert got == fe.expected()[program]
