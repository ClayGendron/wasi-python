"""The catalogue of programs, the cache folder a call names, and what the catalogue answers.

The front door finds a program's files in its store, checks them against their pins and runs
them; Python only reads the catalogue, to refuse a wrong name or option before any work, and
hands a catalogue of its own, when one stands in, to the front door.
"""

from __future__ import annotations

import json
import os
import tomllib
from collections.abc import Mapping
from pathlib import Path
from typing import Any, NamedTuple

from wasiverse._process import process
from wasiverse._types import NotSupported, Program, UnknownProgram

_WASIVERSE_CACHE_ENV = "WASIVERSE_CACHE"
_LEGACY_CACHE_ENV = "WASI_PYTHON_CACHE"


def resolve_cache_dir(cache_dir: str | os.PathLike[str] | None | bool) -> tuple[str | None, bool]:
    """Resolve `cache_dir=` into `(explicit_dir, disable_cache)` honoring env fallbacks."""
    if cache_dir is False:
        return None, True
    if cache_dir is True:
        raise TypeError("cache_dir must be a path, None, or False; not True")
    if cache_dir is not None:
        return str(Path(os.fspath(cache_dir)).resolve()), False
    env = os.environ.get(_WASIVERSE_CACHE_ENV) or os.environ.get(_LEGACY_CACHE_ENV)
    if env:
        return str(Path(env).resolve()), False
    return None, False


class _Catalog(NamedTuple):
    default_tag: str
    by_name: dict[str, dict[str, object]]
    canonical_names: list[str]
    programs: list[dict[str, object]]
    names: list[str]
    head: dict[str, object]


def _parse_catalog() -> _Catalog:
    raw = tomllib.loads(process().load_native().native_catalog_manifest_toml())
    default_tag = str(raw.get("release_tag", ""))
    index: dict[str, dict[str, object]] = {}
    programs: list[dict[str, object]] = []
    items = raw.get("programs", [])
    for item in items if isinstance(items, list) else []:
        if not isinstance(item, dict):
            continue
        name = item.get("name")
        if not isinstance(name, str) or not name:
            continue
        programs.append(item)
        index[name] = item
        aliases = item.get("aliases", [])
        if isinstance(aliases, list):
            for alias in aliases:
                if isinstance(alias, str) and alias:
                    index[alias] = item
    canonical = sorted(str(p["name"]) for p in programs)
    head = {k: v for k, v in raw.items() if k != "programs"}
    return _Catalog(default_tag, index, canonical, programs, sorted(index), head)


def _catalog() -> _Catalog:
    """Return the compiled-in catalogue, parsed once in a process and held on the process object."""
    cat: _Catalog = process().catalog(_parse_catalog)
    return cat


def _unknown_program(program: str) -> UnknownProgram:
    known = ", ".join(_catalog().canonical_names)
    return UnknownProgram(f"unknown program {program!r}; the catalogue holds {known}")


def canonical_program_name(program: str) -> str:
    """Resolve a catalog program name or alias to its canonical manifest name."""
    entry = _catalog().by_name.get(program)
    if entry is None:
        raise _unknown_program(program)
    return str(entry["name"])


def _files_of(entry: dict[str, object]) -> list[dict[str, object]]:
    items = entry.get("files", [])
    return [i for i in items if isinstance(i, dict)] if isinstance(items, list) else []


def catalogue_override() -> str | None:
    """The catalogue in force as JSON, when it is not the one built in, else None. The store
    reads each file at its own path under the store folder, as it reads the built-in one's."""
    cat = _catalog()
    if cat is process().catalog(_parse_catalog):
        return None
    programs = [
        {
            **entry,
            "files": [
                {"asset_name": Path(str(item.get("local_path", ""))).name, "size_bytes": 0, **item}
                for item in _files_of(entry)
            ],
        }
        for entry in cat.programs
    ]
    return json.dumps({**cat.head, "programs": programs}, sort_keys=True, default=str)


def programs_with(flag: str) -> list[str]:
    """The canonical names of the catalogue programs whose manifest entry sets `flag` true."""
    return sorted(str(p["name"]) for p in _catalog().programs if p.get(flag) is True)


def has_snapshots(program: str) -> bool:
    """Whether the catalogue entry of `program`, a name or an alias, says it has snapshots."""
    entry = _catalog().by_name.get(program)
    return entry is not None and entry.get("supports_snapshots") is True


def session_program(program: str) -> dict[str, object]:
    """The catalogue entry of a program a session may open, by name or alias. An unknown name, and
    a program whose manifest entry says it has no sessions, are refused by name."""
    entry = _catalog().by_name.get(program)
    if entry is None:
        raise _unknown_program(program)
    if entry.get("supports_sessions") is not True:
        with_sessions = ", ".join(programs_with("supports_sessions"))
        raise NotSupported(f"{program!r} has no sessions; programs with sessions: {with_sessions}")
    return entry


def catalog() -> tuple[Program, ...]:
    """Every catalogue program, by tier and then name, as the command line lists them.

    `installed` is true when the store holds the files a run of the program reads. Finding them
    takes no network, opens and hashes no file, and compiles nothing; a run still checks them
    against their pins.
    """
    return _catalog_of(None)


def _catalog_of(p: Mapping[str, Any] | None) -> tuple[Program, ...]:
    from wasiverse import _run

    door = _run.front_door(p, None, None)
    return tuple(
        Program(
            name=str(p["name"]),
            aliases=tuple(str(a) for a in p["aliases"]),
            version=str(p["version"]),
            licence=str(p["licence"]),
            description=str(p["description"]),
            installed=bool(p["installed"]),
            sessions=bool(p["sessions"]),
            snapshots=bool(p["snapshots"]),
            tools=bool(p["tools"]),
            packages=bool(p["packages"]),
        )
        for p in door.catalog()
    )


def manual(name: str) -> str:
    """Return the manual of any name the catalogue answers to, whether or not it is installed.

    Raises `UnknownProgram` listing every name, programs and aliases alike, for an unknown name.
    """
    if not isinstance(name, str):
        raise TypeError(f"name must be a str, not {type(name).__name__}")
    cat = _catalog()
    manuals = (cat.by_name.get(name) or {}).get("manuals")
    file = manuals.get(name) if isinstance(manuals, dict) else None
    text: str | None = None
    if isinstance(file, str):
        text = process().load_native().native_manual_text(file)
    if text is None:
        raise UnknownProgram(f"unknown name {name!r}; known names: {', '.join(cat.names)}")
    return text
