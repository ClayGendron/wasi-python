"""No retired name is left in wasiverse's own files, and no retired word in what a user reads.

The glossary renamed wasiverse's public words once, in every library at the same time, and kept
no alias. The names it retired are listed one per line in `glossary_retired_names.txt`, beside
this file. This check reads every file git tracks in the crates, the Python package, the
conformance cases and drivers, and the pages, and the Python package's public surface, and
counts each retired name found there as a whole word. A whole word means a letter, a digit, an
underscore or a hyphen does not touch it on either side, so `memory_bytes` is not found inside
`peak_memory_bytes`, nor `--fuel` inside `--fuel-used`.

A few files speak a retired name on purpose, each for the reason the allow-list gives.
"""

from __future__ import annotations

import ast
import re
import subprocess
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
RETIRED_FILE = Path(__file__).resolve().parent / "glossary_retired_names.txt"

# The folders whose tracked files are read whole, and single files read beside them.
FOLDERS = ("crates/", "python/", "conformance/", "docs/wasiverse/")
FILES = ("tests_wasiverse/public_api.txt",)

# Files that speak a retired name on purpose.
ALLOWED = {
    # The adapter gives wasi_python's unchanged checks their own names, which are the old ones.
    "tests_wasiverse/run_legacy_parity.py": "it translates wasi_python's names",
    # The parity map quotes wasi_python's checks, which keep their names.
    "tests_wasiverse/parity_map.toml": "it quotes wasi_python's checks",
    # The list of retired names holds every one of them.
    "tests_wasiverse/glossary_retired_names.txt": "it lists the retired names",
    # The older command keeps its own flags and its own JSON keys.
    "python/wasiverse/cli.py": "the older command keeps its own flags",
}


def retired_names() -> list[str]:
    """The retired names, in the order the file lists them."""
    names: list[str] = []
    for line in RETIRED_FILE.read_text(encoding="utf-8").splitlines():
        word = line.strip()
        if word and not word.startswith("#"):
            names.append(word)
    return names


def scanned_files() -> list[str]:
    """The tracked files the check reads, by their path from the repository's root."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", *FOLDERS, *FILES],
        cwd=REPO_ROOT,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8")
    return sorted(p for p in listed.split("\0") if p and p not in ALLOWED)


def whole_word(name: str) -> re.Pattern[str]:
    """`name` where no letter, digit, underscore or hyphen touches it."""
    return re.compile(rf"(?<![A-Za-z0-9_-]){re.escape(name)}(?![A-Za-z0-9_-])")


def test_the_retired_names_file_lists_each_name_once() -> None:
    names = retired_names()
    assert names, "the list of retired names is empty"
    assert len(names) == len(set(names)), sorted({n for n in names if names.count(n) > 1})


def test_the_allow_list_names_files_that_exist() -> None:
    missing = [p for p in ALLOWED if not (REPO_ROOT / p).is_file()]
    assert not missing, missing


def test_no_retired_name_is_left_in_wasiverses_own_files() -> None:
    patterns = [(name, whole_word(name)) for name in retired_names()]
    files = scanned_files()
    assert files, "git lists no file to read"
    found: list[str] = []
    for rel in files:
        path = REPO_ROOT / rel
        if not path.is_file():
            continue
        text = path.read_bytes().decode("utf-8", errors="replace")
        for name, pattern in patterns:
            count = len(pattern.findall(text))
            if count:
                found.append(f"{rel}: {name} x{count}")
    assert not found, "retired names are still in use:\n" + "\n".join(found)


# The second table: retired WORDS in the text a user reads. A word that also has a sense the
# glossary keeps is searched for in its retired sense alone; a word whose kept sense a pattern
# cannot tell apart is not in this table.
#
# Each row: the word as the report names it, its pattern, and the files, by path from the
# repository's root, that may say it, each with its reason.
RETIRED_WORDS: tuple[tuple[str, str, dict[str, str]], ...] = (
    ("catalogue", r"(?i)\bcatalogues?\b", {}),
    ("licence", r"(?i)\blicences?\b", {}),
    ("embedder", r"(?i)\bembedders?\b", {}),
    ("front door", r"(?i)\bfront doors?\b", {}),
    ("virtual mount", r"(?i)\bvirtual mounts?\b", {}),
    ("host door", r"(?i)\b(?:host|raw) doors?\b", {}),
    ("checkpoint", r"(?i)\bcheckpoints?\b", {}),
    ("prelude", r"(?i)\bpreludes?\b", {}),
    ("guest", r"(?i)(?<![\w`-])guests?(?![\w`-])", {}),
    # `budget_exceeded` and `ToolBudgetExceeded` are the tool protocol's own; the word alone is
    # a limit.
    ("budget", r"(?i)(?<![\w-])budgets?(?![\w-])", {}),
    ("deadline", r"(?<![\w-])deadlines?(?![\w-])", {}),
    (".wpsnap", r"\.wpsnap\b", {}),
    ("wasi_python", r"\bwasi_python\b", {}),
)

# The Rust crate whose public items' doc comments a user reads.
RUST_DOCS = "crates/wasiverse/src/"
NODE_TYPES = "crates/wasiverse-node/index.d.ts"
PAGES = "docs/wasiverse/"
PYTHON_PACKAGE = "python/wasiverse/"


def _python_docstrings(source: str) -> str:
    """Every docstring of a Python file, the module's, each class's and each function's."""
    tree = ast.parse(source)
    found = [ast.get_docstring(tree, clean=False) or ""]
    for node in ast.walk(tree):
        if isinstance(node, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            found.append(ast.get_docstring(node, clean=False) or "")
    return "\n".join(found)


def _rust_doc_comments(source: str) -> str:
    """Every `///` and `//!` line of a Rust file."""
    lines = (line.strip() for line in source.splitlines())
    return "\n".join(line for line in lines if line.startswith(("///", "//!")))


def _type_comments(source: str) -> str:
    """Every comment line of a TypeScript declaration file."""
    lines = (line.strip() for line in source.splitlines())
    return "\n".join(line for line in lines if line.startswith(("//", "/*", "*")))


def user_text() -> dict[str, str]:
    """The text a user reads, by file: the Python package's docstrings, the doc comments of the
    Rust crate, the comments of the Node types, and the pages."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--", PYTHON_PACKAGE, RUST_DOCS, NODE_TYPES, PAGES],
        cwd=REPO_ROOT,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8")
    texts: dict[str, str] = {}
    for rel in sorted(p for p in listed.split("\0") if p):
        path = REPO_ROOT / rel
        if not path.is_file():
            continue
        source = path.read_bytes().decode("utf-8", errors="replace")
        if rel.endswith(".py") and rel != "python/wasiverse/cli.py":
            texts[rel] = _python_docstrings(source)
        elif rel.endswith(".rs"):
            texts[rel] = _rust_doc_comments(source)
        elif rel == NODE_TYPES:
            texts[rel] = _type_comments(source)
        elif rel.startswith(PAGES) and rel.endswith(".md"):
            texts[rel] = source
    return texts


def test_each_retired_word_is_listed_once() -> None:
    words = [word for word, _, _ in RETIRED_WORDS]
    assert len(words) == len(set(words)), words
    for word, pattern, _ in RETIRED_WORDS:
        assert re.compile(pattern).search(word), f"{word}: the pattern does not find its own word"


def test_the_word_exceptions_name_files_that_exist() -> None:
    missing = [
        f"{word}: {rel}"
        for word, _, allowed in RETIRED_WORDS
        for rel in allowed
        if not (REPO_ROOT / rel).is_file()
    ]
    assert not missing, missing


def test_no_retired_word_is_left_in_what_a_user_reads() -> None:
    texts = user_text()
    assert texts, "git lists no file to read"
    found: list[str] = []
    for word, pattern, allowed in RETIRED_WORDS:
        compiled = re.compile(pattern)
        for rel, text in texts.items():
            if rel in allowed:
                continue
            count = len(compiled.findall(text))
            if count:
                found.append(f"{rel}: {word} x{count}")
    assert not found, "retired words are still in what a user reads:\n" + "\n".join(found)
