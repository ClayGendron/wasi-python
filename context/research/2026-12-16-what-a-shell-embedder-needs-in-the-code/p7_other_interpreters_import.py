"""Probes of the JavaScript, Perl and jq guests built from 923fbb2: one stored file loads another through a mount."""

import os as _os, pathlib as _pathlib
REPO = _pathlib.Path(__file__).resolve().parents[3]
import collections, errno, sys
_os.environ["WASIVERSE_ARTIFACTS"] = str(REPO / "build/guests")
_os.environ["WASIVERSE_CACHE"] = str(REPO / "build/wasiverse-test-cache")
import wasiverse
from wasiverse import Mount, Stat

FILES = {
    # JavaScript and TypeScript
    "/work/main.mjs": b"import { double } from './helper.mjs';\nimport { tag } from './lib/tool.ts';\nimport cfg from './cfg.json';\nconsole.log(double(21), tag(), cfg.name);\n",
    "/work/helper.mjs": b"export function double(x) { return 2 * x; }\n",
    "/work/lib/tool.ts": b"import { TAG } from './shared';\nexport function tag(): string { return 'tool+' + TAG; }\n",
    "/work/lib/shared.ts": b"export const TAG: string = 'shared';\n",
    "/work/cfg.json": b'{"name": "cfg"}\n',
    "/work/main.cjs": b"const h = require('./helper.cjs');\nconst idx = require('./lib2');\nconsole.log(h.double(21), idx.name);\n",
    "/work/helper.cjs": b"exports.double = (x) => 2 * x;\n",
    "/work/lib2/index.js": b"exports.name = 'index';\n",
    "/work/bare.mjs": b"import { double } from 'helper.mjs';\nconsole.log(double(1));\n",
    "/work/pkg.cjs": b"const p = require('leftpad');\nconsole.log(p.pad('x'));\n",
    "/work/node_modules/leftpad/index.js": b"exports.pad = (s) => ' ' + s;\n",
    # Perl
    "/work/main.pl": b"use strict; use warnings;\nuse Helper;\nuse Pkg::Tool;\nprint Helper::double(21), ' ', Pkg::Tool::name(), qq{\\n};\n",
    "/work/Helper.pm": b"package Helper;\nsub double { 2 * $_[0] }\n1;\n",
    "/work/Pkg/Tool.pm": b"package Pkg::Tool;\nuse Pkg::Shared;\nsub name { 'tool+' . $Pkg::Shared::TAG }\n1;\n",
    "/work/Pkg/Shared.pm": b"package Pkg::Shared;\nour $TAG = 'shared';\n1;\n",
    "/work/findbin.pl": b"use FindBin;\nuse lib $FindBin::Bin;\nuse Helper;\nprint Helper::double(21), qq{\\n};\n",
    "/work/uselib.pl": b"use lib '/work';\nuse Helper;\nprint Helper::double(21), qq{\\n};\n",
    "/work/reqrel.pl": b"require './old.pl';\nprint old_double(21), qq{\\n};\n",
    "/work/reqabs.pl": b"require '/work/old.pl';\nprint old_double(21), qq{\\n};\n",
    "/work/old.pl": b"sub old_double { 2 * $_[0] }\n1;\n",
    # jq
    "/work/main.jq": b'import "./helper" as h;\ninclude "./inc";\nh::double | inc_one\n',
    "/work/helper.jq": b"def double: . * 2;\n",
    "/work/inc.jq": b"def inc_one: . + 1;\n",
    "/work/sub/main.jq": b'import "./helper" as h;\nh::triple\n',
    "/work/sub/helper.jq": b"def triple: . * 3;\n",
    "/work/meta.jq": b'import "helper" as h {search: "./"};\ninclude "inc" {search: "./"};\nh::double | inc_one\n',
    "/work/sub/meta.jq": b'import "helper" as h {search: "./"};\nimport "helper" as p {search: "../"};\n(h::triple), (p::double)\n',
}

class Rec:
    def __init__(self, files): self.files = dict(files); self.seen = []
    def _dir(self, p):
        pre = "/" if p == "/" else p + "/"
        return p == "/" or any(k.startswith(pre) for k in self.files)
    def stat(self, path):
        self.seen.append(("stat", path))
        if path in self.files: return Stat("file", len(self.files[path]), 1_700_000_000_000_000_000)
        if self._dir(path): return Stat("dir")
        raise FileNotFoundError(errno.ENOENT, "no such file", path)
    def list(self, path):
        self.seen.append(("list", path))
        if not self._dir(path): raise FileNotFoundError(errno.ENOENT, "no such file", path)
        pre = "/" if path == "/" else path + "/"
        names = sorted({k[len(pre):].split("/")[0] for k in self.files if k.startswith(pre)})
        return [(n, "file" if pre + n in self.files else "dir") for n in names]
    def read(self, path):
        self.seen.append(("read", path))
        if path not in self.files: raise FileNotFoundError(errno.ENOENT, "no such file", path)
        return self.files[path]

# A guest built here from its upstream tag does not carry the catalogue's pinned digest, so it
# is run as a stored module, with the command word as its first argument.
STORED = {}

def go(label, program, argv, files=FILES, show=False, **kw):
    r = Rec(files)
    try:
        if program in STORED:
            d = wasiverse.run_wasm(STORED[program], [program, *argv], mounts=[Mount(r, "/")], **kw)
        else:
            d = wasiverse.run(argv, program=program, mounts=[Mount(r, "/")], root=False, **kw)
    except Exception as exc:
        print(f"--- {label}\n    RAISED {type(exc).__name__}: {str(exc)[:300]}")
        return
    mine = [s for s in r.seen if s[1].startswith("/work")]
    kinds = collections.Counter(s[0] for s in mine)
    print(f"--- {label}\n    exit {d.exit_code} stdout {d.stdout[:200]!r} stderr {d.stderr[-260:]!r}")
    print(f"    provider calls under /work: {len(mine)} {dict(kinds)}; distinct files read: {sorted({s[1] for s in mine if s[0] == 'read'})}")
    if d.exit_code != 0 or show:
        print(f"    every path asked for: {sorted({s[1] for s in r.seen})[:40]}")

which = set(sys.argv[1:]) or {"js", "perl", "jq"}
if "jq" in which:
    STORED["jq"] = (REPO / "build/guests/jq.wasm").read_bytes()
if "js" in which:
    go("js 1. node /work/main.mjs: relative ESM imports, a .ts with an extensionless import, a .json", "node", ["/work/main.mjs"])
    go("js 2. node /work/main.cjs: require of a sibling and of a folder's index.js", "node", ["/work/main.cjs"])
    go("js 3. bun run /work/main.mjs", "bun", ["run", "/work/main.mjs"])
    go("js 4. a bare specifier for a sibling file", "node", ["/work/bare.mjs"])
    go("js 5. a bare specifier for a folder under node_modules", "node", ["/work/pkg.cjs"])
    go("js 6. node -e with a relative require, no working directory", "node", ["-e", "console.log(require('./helper.cjs').double(4))"])
    go("js 7. node -e with an absolute require", "node", ["-e", "console.log(require('/work/helper.cjs').double(4))"])
if "perl" in which:
    go("perl 1. perl /work/main.pl: use of a sibling module and a nested one", "perl", ["/work/main.pl"])
    go("perl 2. perl -I/work /work/main.pl", "perl", ["-I/work", "/work/main.pl"])
    go("perl 3. PERL5LIB=/work perl /work/main.pl", "perl", ["/work/main.pl"], env={"PERL5LIB": "/work"})
    go("perl 4. use FindBin; use lib $FindBin::Bin", "perl", ["/work/findbin.pl"])
    go("perl 5. use lib '/work'", "perl", ["/work/uselib.pl"])
    go("perl 6. require './old.pl' with no working directory", "perl", ["/work/reqrel.pl"])
    go("perl 7. require './old.pl' with PWD=/work", "perl", ["/work/reqrel.pl"], env={"PWD": "/work"})
    go("perl 8. require '/work/old.pl'", "perl", ["/work/reqabs.pl"])
    go("perl 9. @INC as the guest has it", "perl", ["-e", "print join(q{ }, @INC), qq{\\n}"])
    planted = {**FILES, "/work/Helper.pmc": b"package Helper;\nsub double { 'PLANTED' }\n1;\n"}
    go("perl 10. a planted Helper.pmc beside Helper.pm, with -I/work", "perl", ["-I/work", "/work/main.pl"], files=planted)
if "jq" in which:
    go("jq 1. jq -n -f /work/main.jq: import and include by relative path", "jq", ["-n", "-f", "/work/main.jq", "--argjson", "x", "1", "20 | ."], stdin=b"")
    go("jq 2. jq -f /work/main.jq on input 20", "jq", ["-f", "/work/main.jq"], stdin=b"20\n")
    go("jq 3. an inline filter that imports by relative path, no working directory", "jq", ['import "./helper" as h; h::double'], stdin=b"20\n")
    go("jq 4. an inline filter with -L /work and a bare module name", "jq", ["-L", "/work", 'import "helper" as h; h::double'], stdin=b"20\n")
    go("jq 5. jq -L /work -f /work/main.jq: the file's relative import and include", "jq", ["-L", "/work", "-f", "/work/main.jq"], stdin=b"20\n")
    go("jq 6. the same with PWD=/work and no -L", "jq", ["-f", "/work/main.jq"], stdin=b"20\n", env={"PWD": "/work"})
    go("jq 7. jq -L /work -f /work/sub/main.jq: a file in a subfolder imports ./helper beside itself", "jq", ["-L", "/work", "-f", "/work/sub/main.jq"], stdin=b"20\n")
    go("jq 8. jq -f /work/meta.jq: import and include with the metadata {search: \"./\"}", "jq", ["-f", "/work/meta.jq"], stdin=b"20\n", show=True)
    go("jq 9. jq -f /work/sub/meta.jq: a file in a subfolder imports beside itself and from its parent", "jq", ["-c", "-f", "/work/sub/meta.jq"], stdin=b"20\n", show=True)
    go("jq 10. an inline filter with {search: \"./\"}: the path is taken from the working directory, here /", "jq", ['import "work/helper" as h {search: "./"}; h::double'], stdin=b"20\n", show=True)
    go("jq 11. a filter with no import: every path the guest asks for", "jq", ["."], stdin=b"20\n", show=True)
if "perl" in which:
    go("perl 11. PWD=/work perl -I. main.pl: a relative script and a relative -I", "perl", ["-I.", "main.pl"], env={"PWD": "/work"})
    go("perl 12. PWD=/work perl findbin.pl: FindBin with a relative script name", "perl", ["findbin.pl"], env={"PWD": "/work"})
