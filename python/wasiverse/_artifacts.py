"""The catalogue of programs, the cache folder a call names, and what the catalogue answers.

The front door finds a program's files in its store, checks them against their pins and runs
them, and answers every question of the catalogue: a name it holds, a program's manual, and
whether a program takes an option. Python reads the catalogue only to hand one of its own, when
one stands in, to the front door.
"""

from __future__ import annotations

import json
import os
import tomllib
from collections.abc import Mapping
from pathlib import Path
from typing import Any, NamedTuple

from wasiverse._process import process, translate_native_error
from wasiverse._types import Program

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
    programs: list[dict[str, object]]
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
    head = {k: v for k, v in raw.items() if k != "programs"}
    return _Catalog(default_tag, index, programs, head)


def _catalog() -> _Catalog:
    """Return the compiled-in catalogue, parsed once in a process and held on the process object."""
    cat: _Catalog = process().catalog(_parse_catalog)
    return cat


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


def catalog() -> tuple[Program, ...]:
    """Every catalogue program, by tier and then name, as the command line lists them.

    `installed` is true when the store holds the files a run of the program reads. Finding them
    takes no network, opens and hashes no file, and compiles nothing; a run still checks them
    against their pins.
    """
    return _catalog_of(None)


def _catalog_of(p: Mapping[str, Any] | None) -> tuple[Program, ...]:
    from wasiverse import _run

    door = _run.front_door(p)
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
    return _manual({"name": name, "store": None, "cache_dir": None})


def _manual(p: Mapping[str, Any]) -> str:
    from wasiverse import _run

    name = p["name"]
    if not isinstance(name, str):
        raise TypeError(f"name must be a str, not {type(name).__name__}")
    door = _run.front_door(p)
    try:
        text: str = door.manual(name)
    except BaseException as exc:
        raise translate_native_error(exc) from None
    return text
