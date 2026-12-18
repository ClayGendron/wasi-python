# Node and Bun

The `wasiverse` package runs the catalogue's programs from Node and Bun. This page goes from installing it to tools and sessions, then lists every name the package offers. The general pages explain the ideas. This one shows the JavaScript for them.

## Install

```sh
npm install wasiverse
```

The package needs Node 22 or later, or Bun 1.2 or later. npm installs one platform package beside it, which holds the native addon and the `wasiverse` command for your machine. No install script runs. On a platform with no package, loading the addon throws an error whose code is `ERR_WASIVERSE_UNSUPPORTED_PLATFORM` and whose message lists the supported platforms.

The package works the same in Node and in Bun, and it carries its own TypeScript types.

## Download, Then Run

A program is downloaded once and kept in the store, the folder where wasiverse keeps programs. `download` fetches programs, checks every file against the SHA-256 its release pins, and makes no request for a file already checked. `run` and `runAsync` never download.

```js
import { download, runAsync } from "wasiverse";

await download(["jq"]);
const done = await runAsync("jq", ["-n", "[1,2]|add"]);
process.stdout.write(done.stdout);
```

```text
3
```

`runAsync` takes the program's name, its arguments, and an options object. It runs the program off the JavaScript thread and resolves to a `Completed`, the result of a finished run, with `exitCode`, `stdout`, `stderr`, `trapped`, and `fuelUsed`. `run` is the same call, blocking.

A program that is not downloaded throws an error whose code is `ERR_WASIVERSE_NOT_INSTALLED`. Its message names the command that fetches it.

A program reads standard input from `stdin` and its environment from `env`.

```js
// give the program lines on standard input
const code = "import sys\nfor line in sys.stdin:\n    print(line.strip().upper())";
const done = await runAsync("python", ["-c", code], { stdin: "east\nwest\n" });
process.stdout.write(done.stdout);
```

```text
EAST
WEST
```

`onStdout` and `onStderr` receive each piece of output as a `Buffer` while the program runs. `signal` takes an `AbortSignal`. A run it stops reports `trapped` as `"cancelled"`.

## Grants and Limits

`grants` gives a program folders from your machine. Each grant names the folder on your machine, `hostPath`, and where the program sees it, `sandboxPath`. It is read-only unless `writable` is `true`.

```js
// data is read-only, out is writable
const grants = [
  { hostPath: "data", sandboxPath: "/data" },
  { hostPath: "out", sandboxPath: "/out", writable: true },
];
const done = await runAsync("python", ["-c", "print(open('/data/sales.csv').read())"], {
  grants,
});
```

Every limit is an option of the call.

```js
// ten seconds, five billion instructions, and 256 MiB
const limits = { deadlineMs: 10_000, fuelLimit: 5_000_000_000, memoryBytes: 256 << 20 };
const done = await runAsync("python", ["-c", "print(sum(range(10)))"], limits);
```

`cwd` names the folder the program starts in. [The Sandbox](sandbox.md) shows what a program sees at each limit.

## Tools

A tool is a function of your application that code in the program can call by name. `tool` describes one, with its name, a description, the JSON Schema of its arguments, and the function. Pass tools in `tools`, and a `gate` function to see each call first.

```js
import { runAsync, tool } from "wasiverse";

const INVOICES = [
  { region: "EMEA", amount: 1200, overdue: true },
  { region: "EMEA", amount: 800, overdue: false },
  { region: "EMEA", amount: 300, overdue: true },
];

// the program sees the name, the description, and the schema
const listInvoices = tool({
  name: "list_invoices",
  description: "List the invoices of a region.",
  inputSchema: {
    type: "object",
    properties: { region: { type: "string", description: "The region's name." } },
    required: ["region"],
  },
  fn: ({ region }) => INVOICES.filter((row) => row.region === region),
});

const code = `
from host import tools

overdue = [row for row in tools.list_invoices("EMEA") if row["overdue"]]
print(len(overdue), "overdue,", sum(row["amount"] for row in overdue), "owed")
`;

const done = await runAsync("python", ["-c", code], { tools: [listInvoices] });
process.stdout.write(done.stdout);
```

```text
2 overdue, 1500 owed
```

wasiverse checks every call's arguments against the schema before your function runs. The result's `tools` records every call. [Tools](tools.md) covers the gate, the record, and the pattern of one program that calls several tools.

Code in each of the three programs with tools calls them in its own language.

| Program | The call |
|---|---|
| `python` | `from host import tools`, then `tools.list_invoices("EMEA")` |
| `js` | `const { tools } = require("wasiverse:host")`, then `tools.list_invoices({ region: "EMEA" })` |
| `perl` | `use Host::Tools;`, then `Host::Tools->list_invoices(region => "EMEA")` |

## Sessions and Snapshots

`openSession` opens a session, one interpreter kept alive across turns. `session.run(code)` runs a turn, and `await session.runAsync(code)` runs one without blocking. `session.snapshot()` saves the session's memory, and `openSession(program, { snapshot })` starts a new session from it. Call `session.close()` when you are done.

```js
import { openSession } from "wasiverse";

// load once, then start each session from the snapshot
const base = openSession("js");
base.run("let total = 40");
const snapshot = base.snapshot();
base.close();

const session = openSession("js", { snapshot });
process.stdout.write(session.run("total + 2").stdout);
session.close();
```

```text
42
```

In a JavaScript session, a turn is a global script that may use top-level `await`. `let`, `const`, `class`, and `function` declarations carry to later turns, and the last expression's value prints as `console.log` prints it. A static `import` is refused. Write `const fs = await import("node:fs")` instead. Open the session as `bun` to run TypeScript turns.

A session ends when you close it, after `idleMs` with no turn (15 minutes by default), or after `lifetimeMs` (no limit by default). `null` turns off either limit. A turn on an ended session throws an error whose code is `ERR_WASIVERSE_SESSION_ENDED`. [Sessions and Snapshots](sessions.md) shows the pattern of one session per conversation.

## A Store of Your Own

The functions above use the default store, `$WASIVERSE_ARTIFACTS` or your platform's folder for it. `Wasiverse` holds a store of your choosing, and offers every function above as a method.

```js
import { Wasiverse } from "wasiverse";

// keep this application's programs in its own folder
const wv = new Wasiverse({ store: "/srv/agent/programs" });
await wv.download(["python"]);
const done = await wv.runAsync("python", ["-c", "print('hello')"]);
```

## Errors

Every error the package throws has a `code`. `ERROR_CODES` holds them by name.

| Code | When |
|---|---|
| `ERR_WASIVERSE_UNKNOWN_PROGRAM` | No program in the catalogue has the name |
| `ERR_WASIVERSE_NOT_INSTALLED` | The program is in the catalogue and not in the store |
| `ERR_WASIVERSE_NOT_SUPPORTED` | The program has no sessions, snapshots, tools, or package listing |
| `ERR_WASIVERSE_SESSION_ENDED` | A turn on a session that is closed, idle too long, or past its lifetime |
| `ERR_WASIVERSE_SNAPSHOT_MISMATCH` | A snapshot given to another program, or to a program whose files changed |
| `ERR_WASIVERSE_INVALID_GRANT` | A grant, a mount, or a working folder that is refused |

A wrong argument throws a `TypeError`. A program that fails is not an error of the call. Its exit code, output, and `trapped` are in the `Completed`.

## Reference

### Functions

| Function | What it does |
|---|---|
| `download(programs)` | Downloads programs, a list of names, and checks each file |
| `run(program, args, options)` | Runs a program and returns a `Completed` |
| `runAsync(program, args, options)` | The same, off the JavaScript thread, as a promise |
| `runWasm`, `runWasmAsync` | Run a WebAssembly module of your own, from its bytes |
| `openSession(program, options)` | Opens a session |
| `makeSnapshot(program, code, options)` | Runs code in a new session and returns its `Snapshot` |
| `tool(spec)` | Makes a tool from a name, a description, an input schema, and a function |
| `packages(program)` | Lists a program's packages. Only `python` has a listing |
| `catalog()` | Lists every program |
| `manual(name)` | Returns a program's manual, or `null` for an unknown name |
| `stats()` | Returns the process's counters |

### Options of a Run

| Option | What it does | Default |
|---|---|---|
| `stdin` | What the program reads on standard input, a `Buffer` or a string | none |
| `env` | The program's environment | empty |
| `grants` | Folders of your machine | none |
| `mounts` | Folders served from memory or by your code | none |
| `cwd` | The folder the program starts in | `/` |
| `deadlineMs` | Time limit, in milliseconds | 60,000 |
| `fuelLimit` | Compute limit, in instructions | none |
| `memoryBytes` | Memory limit | 1 GiB |
| `outputBytes` | Bytes kept of each output stream | 16 MiB |
| `outputKeep` | Keep the `"head"` or the `"tail"` of long output | `"head"` |
| `maxFileCalls` | File-call limit | 10,000 |
| `maxOpenFiles` | Limit on files open at once | 1,024 |
| `tools` | Tools the program may call | none |
| `gate` | Your function that sees each tool call first | none |
| `onStdout`, `onStderr` | Receive each piece of output as it is written | none |
| `signal` | An `AbortSignal` that stops the run | none |
| `snapshot` | A `Snapshot` to start from | none |
| `determinism` | Seeds random bytes and fixes clocks for repeatable runs | none |

`openSession` takes the same options, apart from `stdin` and the output callbacks, and three of its own, `idleMs`, `lifetimeMs`, and `shutdownMs`. The last is the time the program's own shutdown may take at a close. A turn, `session.run(code, options)`, takes `stdin`, `deadlineMs`, `fuelLimit`, `outputBytes`, `outputKeep`, `onStdout`, `onStderr`, and `signal`. A turn's limit you leave out is the session's.

### Types

| Type | What it holds |
|---|---|
| `Completed` | `exitCode`, `stdout`, `stderr`, `trapped`, and `fuelUsed` |
| `Session` | `run`, `runAsync`, `snapshot`, `close`, and `endedReason` |
| `Snapshot` | `save(path)`, `Snapshot.load(path)`, and `origin`, which names the program that made it |
| `Program` | `name`, `aliases`, `version`, `licence`, `description`, `installed`, and whether it has `sessions`, `snapshots`, `tools`, and `packages` |
| `Package` | `name`, `version`, and `imports` |
| `Wasiverse` | A store, with every function above as a method |
