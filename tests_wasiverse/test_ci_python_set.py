"""The pull-request workflow tests a Python set built from its own tree.

One job computes the set's key, restores a set kept under it or builds one from the pins, checks
it against the checkout and hands it to the jobs that run the Python guest. No job downloads a
published set. The workflow is read as text, a job as its lines and a step as its keys, as the
release checks read theirs: the dev tools carry no YAML library.
"""

from __future__ import annotations

import hashlib
import importlib.util
import os
import re
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import pytest

from tests_wasiverse._fixtures import (
    PYTHON_START_RECIPES,
    REPO_ROOT,
    REQUIRE_TREE_SET,
    require_python_from_this_tree,
)

WORKFLOWS = REPO_ROOT / ".github" / "workflows"
CI = WORKFLOWS / "wasiverse-ci.yml"
RELEASE = WORKFLOWS / "release.yml"
SET_JOB = "python-set"
SET_PATH = "wasi-python-set"
CONSUMERS = ("rust-core", "python-binding")
MISS = "steps.restore.outputs.cache-hit != 'true'"


def _load_set_key() -> ModuleType:
    spec = importlib.util.spec_from_file_location("set_key", REPO_ROOT / "release" / "set_key.py")
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def _uncommented(text: str) -> str:
    """The text without whole-line comments and trailing ` # …` comments."""
    out = []
    for line in text.splitlines():
        if line.lstrip().startswith("#"):
            continue
        out.append(re.sub(r"\s+#\s.*$", "", line))
    return "\n".join(out) + "\n"


def _jobs(text: str) -> dict[str, list[str]]:
    """Each job's lines: a job starts at a two-space-indented `name:` line under `jobs:`."""
    jobs: dict[str, list[str]] = {}
    current: list[str] | None = None
    inside = False
    for line in _uncommented(text).splitlines():
        if line.startswith("jobs:"):
            inside = True
            continue
        if not inside:
            continue
        m = re.fullmatch(r"  ([A-Za-z0-9_-]+):\s*", line)
        if m:
            current = jobs.setdefault(m[1], [])
        elif line and not line.startswith(" "):
            inside, current = False, None
        elif current is not None:
            current.append(line)
    return jobs


def _field(lines: list[str], key: str) -> str | None:
    """A job's one-line key, as written."""
    for line in lines:
        m = re.fullmatch(rf"    {key}:\s*(.*?)\s*", line)
        if m:
            return m[1]
    return None


def _block(lines: list[str], key: str, indent: int) -> list[str]:
    """The lines nested under `key:` at `indent` spaces, stripped."""
    out: list[str] = []
    inside = False
    for line in lines:
        if re.fullmatch(rf"{' ' * indent}{key}:\s*", line):
            inside = True
            continue
        if inside:
            if line.startswith(" " * (indent + 2)) and line.strip():
                out.append(line.strip())
            elif line.strip():
                break
    return out


def _unquoted(value: str) -> str:
    quoted = len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'"
    return value[1:-1] if quoted else value


def _mapping(items: list[str]) -> dict[str, str]:
    """`key: value` lines as a dict, a quoted value unquoted."""
    out: dict[str, str] = {}
    for item in items:
        k, _, v = item.partition(":")
        out[k.strip()] = _unquoted(v.strip())
    return out


def _needs(lines: list[str]) -> set[str]:
    value = _field(lines, "needs")
    if value:
        return set(re.findall(r"[a-z0-9_-]+", value))
    return {item.lstrip("- ").strip() for item in _block(lines, "needs", 4)}


def _steps(lines: list[str]) -> list[dict]:
    """A job's steps, each as its keys: a plain value as its text, `with:` and `env:` as dicts,
    and a `run: |` script as its lines dedented."""
    raw: list[list[str]] = []
    inside = False
    for line in lines:
        if re.fullmatch(r"    steps:\s*", line):
            inside = True
            continue
        if not inside:
            continue
        if line.startswith("      - "):
            raw.append(["        " + line[len("      - ") :]])
        elif raw and (line.startswith("       ") or not line.strip()):
            raw[-1].append(line)
        elif line.strip():
            break
    return [_keys(step, 8) for step in raw]


def _keys(lines: list[str], indent: int) -> dict:
    """The `key: value` lines at `indent` spaces: a plain value as its text unquoted, a `|` block
    as its lines dedented, and `with:` or `env:` as a dict of the keys nested under it."""
    fields: dict = {}
    i = 0
    while i < len(lines):
        m = re.fullmatch(rf"{' ' * indent}([A-Za-z0-9_-]+):\s*(.*?)\s*", lines[i])
        i += 1
        if not m:
            continue
        key, value = m[1], m[2]
        nested = []
        while i < len(lines) and (lines[i].startswith(" " * (indent + 2)) or not lines[i].strip()):
            nested.append(lines[i])
            i += 1
        if key in ("with", "env") and not value:
            fields[key] = _keys(nested, indent + 2)
        elif value in ("|", "|-"):
            fields[key] = "\n".join(n[indent + 2 :] for n in nested).rstrip("\n") + "\n"
        else:
            fields[key] = _unquoted(value)
    return fields


def _ci() -> dict[str, list[str]]:
    return _jobs(CI.read_text(encoding="utf-8"))


def s_run(step: dict) -> str:
    return str(step.get("run", ""))


def _index(steps: list[dict], pred) -> int | None:
    return next((k for k, s in enumerate(steps) if pred(s)), None)


# No job downloads a published Python set.


def published_set_problems(text: str) -> list[str]:
    problems = []
    if re.search(r"github\.com/ClayGendron/wasi-python/releases", text, re.IGNORECASE):
        problems.append("names a release of this repository")
    if "urlretrieve" in text:
        problems.append("fetches with urlretrieve")
    if re.search(r"wasi-python-\d+\.\d+\.\d+-wasm32-wasip1", text):
        problems.append("names a published set's file")
    return problems


def test_no_job_downloads_a_published_python_set() -> None:
    assert published_set_problems(CI.read_text(encoding="utf-8")) == []


# The set job: the key, the restore, the build on a miss, the check on every path, the save, the
# upload.


def set_job_problems(jobs: dict[str, list[str]]) -> list[str]:
    lines = jobs.get(SET_JOB)
    if lines is None:
        return [f"no {SET_JOB} job"]
    steps = _steps(lines)
    problems = []
    key = _index(steps, lambda s: s.get("id") == "key")
    if key is None or s_run(steps[key]).strip() != (
        'uv run --no-project python -I release/set_key.py key >> "$GITHUB_OUTPUT"'
    ):
        problems.append("no step id: key that prints release/set_key.py's key")
    uv = _index(steps, lambda s: s.get("uses", "").startswith("astral-sh/setup-uv@"))
    if uv is None or steps[uv].get("with", {}).get("version") != "${{ env.UV_VERSION }}":
        problems.append("its uv is not the one UV_VERSION names")
    restore = _index(steps, lambda s: s.get("uses", "").startswith("actions/cache/restore@"))
    if restore is None or steps[restore].get("id") != "restore":
        problems.append("no step id: restore that restores from the cache")
    elif steps[restore].get("with") != {
        "path": SET_PATH,
        "key": "${{ steps.key.outputs.key }}",
    }:
        problems.append("the restore is not of the set under the key, alone")
    download = _index(steps, lambda s: s_run(s).strip() == "scripts/00_download.sh")
    build = _index(steps, lambda s: s_run(s).strip() == "scripts/build.sh")
    for name, at in (("scripts/00_download.sh", download), ("scripts/build.sh", build)):
        if at is None:
            problems.append(f"no step runs {name}")
        elif steps[at].get("if") != MISS:
            problems.append(f"{name} does not run on a miss alone")
    verify = _index(steps, lambda s: "release/set_key.py verify" in s_run(s))
    if verify is None:
        problems.append("no step runs release/set_key.py verify")
    else:
        if "if" in steps[verify]:
            problems.append("the verify step has an if:")
        if f'release/set_key.py verify {SET_PATH} --key "$KEY"' not in s_run(steps[verify]):
            problems.append(f"the verify step does not check {SET_PATH} with --key")
        if steps[verify].get("env") != {"KEY": "${{ steps.key.outputs.key }}"}:
            problems.append("the verify step's KEY is not the key step's")
    save = _index(steps, lambda s: s.get("uses", "").startswith("actions/cache/save@"))
    if save is None:
        problems.append("no step saves to the cache")
    else:
        if steps[save].get("if") != MISS:
            problems.append("the save does not run on a miss alone")
        if steps[save].get("with") != {"path": SET_PATH, "key": "${{ steps.key.outputs.key }}"}:
            problems.append("the save is not of the set under the key")
    upload = _index(steps, lambda s: s.get("uses", "").startswith("actions/upload-artifact@"))
    if upload is None:
        problems.append("no step uploads the set")
    else:
        if steps[upload].get("id") != "upload" or "if" in steps[upload]:
            problems.append("the upload is not id: upload on every path")
        w = steps[upload].get("with", {})
        if w.get("path") != f"{SET_PATH}/" or w.get("if-no-files-found") != "error":
            problems.append(f"the upload is not of {SET_PATH}/, failing when empty")
        if _mapping(_block(lines, "outputs", 4)).get("set-id") != (
            "${{ steps.upload.outputs.artifact-id }}"
        ):
            problems.append("the job does not hand on the upload's artifact id as set-id")
    order = [key, restore, download, build, verify, save, upload]
    if None not in order and order != sorted(order):
        problems.append("the steps are not key, restore, download, build, verify, save, upload")
    return problems


def test_one_job_keys_restores_builds_on_a_miss_verifies_saves_and_uploads_the_set() -> None:
    assert set_job_problems(_ci()) == []


# The jobs that run the Python guest take the set from that job.


def consumer_problems(jobs: dict[str, list[str]]) -> list[str]:
    problems = []
    for name in CONSUMERS:
        lines = jobs.get(name, [])
        if SET_JOB not in _needs(lines):
            problems.append(f"{name} does not need {SET_JOB}")
        steps = _steps(lines)
        fetch = _index(steps, lambda s: s.get("uses", "").startswith("actions/download-artifact@"))
        tests = [k for k, s in enumerate(steps) if "cargo test" in s_run(s) or "pytest" in s_run(s)]
        if fetch is None:
            problems.append(f"{name} downloads no artifact")
            continue
        if steps[fetch].get("with") != {
            "artifact-ids": f"${{{{ needs.{SET_JOB}.outputs.set-id }}}}",
            "path": "build/artifacts",
            "digest-mismatch": "error",
        }:
            problems.append(f"{name} does not place the set's artifact in build/artifacts")
        if not tests or fetch > min(tests):
            problems.append(f"{name} downloads the set after its first test step, or has none")
    return problems


def test_the_python_jobs_place_the_set_in_build_artifacts_before_they_test() -> None:
    assert consumer_problems(_ci()) == []


# The set job's environment is the build's.


def env_problems(ci: dict[str, list[str]], release_text: str, names: tuple[str, ...]) -> list[str]:
    release_env = _mapping(_block(_uncommented(release_text).splitlines(), "env", 0))
    job_env = _mapping(_block(ci.get(SET_JOB, []), "env", 4))
    problems = []
    if set(release_env) != set(names):
        problems.append(f"release.yml's env is {sorted(release_env)}, the key reads {names}")
    if job_env != release_env:
        problems.append(f"{SET_JOB}'s env {job_env} is not release.yml's {release_env}")
    return problems


def test_the_set_jobs_environment_is_release_ymls_name_for_name() -> None:
    names = tuple(_load_set_key().ENV)
    assert env_problems(_ci(), RELEASE.read_text(encoding="utf-8"), names) == []


def test_a_change_to_one_side_of_the_environment_is_seen() -> None:
    ci = _ci()
    names = tuple(_load_set_key().ENV)
    release = RELEASE.read_text(encoding="utf-8")
    changed = release.replace('UV_PYTHON: "3.14.2"', 'UV_PYTHON: "3.14.3"', 1)
    assert changed != release
    assert env_problems(ci, changed, names) != []


# The set job runs when a job that uses it runs, and the summary fails on its failure.


def condition_problems(jobs: dict[str, list[str]]) -> list[str]:
    problems = []
    lines = jobs.get(SET_JOB, [])
    cond = _field(lines, "if") or ""
    terms = [t.strip() for t in cond.split("||")]
    outputs = set()
    for term in terms:
        m = re.fullmatch(r"needs\.classify\.outputs\.([a-z_]+) == 'true'", term)
        if m is None:
            problems.append(f"{SET_JOB}'s if: has a term that is not a classify output: {term!r}")
        else:
            outputs.add(m[1])
    if outputs != {"rust_core", "python_binding", "full"}:
        problems.append(f"{SET_JOB} runs on {sorted(outputs)}")
    if _needs(lines) != {"classify"}:
        problems.append(f"{SET_JOB} needs another job than classify")
    summary = jobs.get("ci-summary", [])
    if SET_JOB not in _needs(summary):
        problems.append(f"ci-summary does not need {SET_JOB}")
    script = "\n".join(s_run(s) for s in _steps(summary))
    if 'bad = [r for r in results if r not in ("success", "skipped")]' not in script:
        problems.append("ci-summary does not fail on a job that neither passed nor was skipped")
    return problems


def test_the_set_job_runs_only_for_its_users_and_the_summary_reads_it() -> None:
    assert condition_problems(_ci()) == []


# Every action is pinned by commit; the set job reads the repository and nothing more.


def pin_problems(text: str, jobs: dict[str, list[str]]) -> list[str]:
    problems = []
    for line in _uncommented(text).splitlines():
        m = re.search(r"\buses:\s*(\S+)", line)
        if m and not m[1].startswith("./"):
            if not re.fullmatch(r"[\w.-]+/[\w./-]+@[0-9a-f]{40}", m[1]):
                problems.append(f"not pinned by commit: {m[1]}")
    if _block(jobs.get(SET_JOB, []), "permissions", 4) != ["contents: read"]:
        problems.append(f"{SET_JOB}'s permissions are not contents: read")
    return problems


def test_every_action_is_pinned_by_commit_and_the_set_job_only_reads() -> None:
    assert pin_problems(CI.read_text(encoding="utf-8"), _ci()) == []


# In CI a set from another tree is a failure, not a skip.


def test_the_python_job_turns_the_other_tree_skip_into_a_failure() -> None:
    env = _mapping(_block(_ci().get("python-binding", []), "env", 4))
    assert env.get(REQUIRE_TREE_SET) == "1"


def _manifest_with_one_changed_hash(folder: Path) -> Path:
    lines = [
        f"recipe {hashlib.sha256((REPO_ROOT / rel).read_bytes()).hexdigest()} {rel}"
        for rel in PYTHON_START_RECIPES
    ]
    lines[0] = f"recipe {'0' * 64} {PYTHON_START_RECIPES[0]}"
    manifest = folder / "MANIFEST"
    manifest.parent.mkdir(parents=True, exist_ok=True)
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return manifest


def test_the_skip_fails_when_ci_requires_the_trees_set(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    manifest = _manifest_with_one_changed_hash(tmp_path / "set")
    monkeypatch.setenv(REQUIRE_TREE_SET, "1")
    with pytest.raises(pytest.fail.Exception) as failed:
        require_python_from_this_tree(manifest)
    assert str(failed.value).startswith(
        f"the staged Python set was built from another {PYTHON_START_RECIPES[0]} than this tree's"
    )


def _run_the_skip(tmp_path: Path, manifest: Path, required: bool) -> subprocess.CompletedProcess:
    test = tmp_path / "test_the_skip.py"
    test.write_text(
        "from pathlib import Path\n"
        "from tests_wasiverse._fixtures import require_python_from_this_tree\n\n\n"
        "def test_on_the_staged_set():\n"
        f"    require_python_from_this_tree(Path({str(manifest)!r}))\n",
        encoding="utf-8",
    )
    env = {k: v for k, v in os.environ.items() if k != REQUIRE_TREE_SET}
    env["PYTHONPATH"] = str(REPO_ROOT)
    if required:
        env[REQUIRE_TREE_SET] = "1"
    return subprocess.run(
        [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", str(test)],
        cwd=tmp_path,
        env=env,
        capture_output=True,
        text=True,
    )


def test_a_pytest_run_fails_on_the_other_tree_skip_only_when_ci_requires_it(
    tmp_path: Path,
) -> None:
    manifest = _manifest_with_one_changed_hash(tmp_path / "set")
    required = _run_the_skip(tmp_path, manifest, required=True)
    assert required.returncode == 1, required.stdout
    assert "1 failed" in required.stdout
    assert f"another {PYTHON_START_RECIPES[0]}" in required.stdout
    local = _run_the_skip(tmp_path, manifest, required=False)
    assert local.returncode == 0, local.stdout
    assert "1 skipped" in local.stdout
