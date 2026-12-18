# Node and Bun API

Install with `pip install wasiverse`, `npm install wasiverse` or `cargo install wasiverse`; every route is on [Install](install.md).

`wasiverse` is a native N-API addon for Node 22+ and Bun 1.2+ that embeds `wasiverse-core` directly in-process. Platform-specific native binaries ship as optional dependencies (`@wasiverse/native-*`) for Linux (`x86_64`, `aarch64`, with glibc 2.28 or later or with musl 1.2 or later), macOS (`x86_64`, `aarch64`), Windows (`x86_64`, `aarch64`) and Android (`x86_64`, `aarch64`). Each also holds the `wasiverse` command, which `npx wasiverse` and `bunx --bun wasiverse` start. On a platform with no package, loading the addon throws an error with code `ERR_WASIVERSE_UNSUPPORTED_PLATFORM` that lists the supported platforms.

## Running a catalogue program

```js
import { download, runAsync } from "wasiverse";

await download(["jq"]);
const done = await runAsync("jq", ["-n", "[1,2]|add"]);
process.stdout.write(done.stdout);
```

`download(names)` fetches the named programs into the default store and verifies each file's SHA-256 digest. It resolves to the files it verified. It makes no request for a file already verified, and an empty list throws.

`run(program, args, options)` and `runAsync(program, args, options)` run a program by its name or an alias. They take the options below except `args`. They never download. A program not yet downloaded throws an error whose code is `ERR_WASIVERSE_NOT_INSTALLED`; its message names `wasiverse download <program>`. An unknown name throws `ERR_WASIVERSE_UNKNOWN_PROGRAM`, listing the catalogue.

`catalog()` returns one object per catalogue program, ordered by tier and then name: `name`, `aliases`, `tier`, `version`, `licence`, `description`, `execModel`, `hasHostDoor`, `supportsSessions`, `supportsSnapshots` and `installed`. `manual(name)` returns a program's manual for any name or alias, or `null` for an unknown name.

The command, Python, Node and Rust share one store. A program one of them downloads is found by the others with no request.

## Creating an engine and running modules

```js
import fs from "node:fs";
import { Engine } from "wasiverse";

const wasm = fs.readFileSync("/path/to/jq.wasm");
const engine = new Engine();
const result = await engine.runWasmAsync(wasm, {
  args: ["jq", "-c", ".a + 1"],
  stdin: Buffer.from('{"a": 41}\n'),
  fuelLimit: 50_000_000,
});

console.log(result.exitCode, result.stdout.toString());
engine.close();
```

Both synchronous (`runWasm`) and asynchronous (`runWasmAsync`) methods are exported on `Engine` and at the module top level. Asynchronous calls execute on background worker threads and resolve on the JavaScript event loop.

## Options

- **`args`, `env`, `stdin`** — command-line arguments, environment mapping, and stdin `Buffer`.
- **`cwd`** — the working directory: an absolute guest path that a grant or mount serves, or `"/"`. The guest gets `PWD` set to it, and a catalogue program starts there. `env` may not set `PWD`. A refused `cwd` throws an error whose code is `ERR_WASIVERSE_INVALID_GRANT`. `openSession` takes it too.
- **`grants`** — array of `{ hostPath, guestPath, writable }` host directory capabilities.
- **`mounts`** — object mapping guest paths to virtual filesystems (`{ writable, files }` for static bytes, or `new Mount(...)` / `new HandleMount(...)` for custom provider callbacks).
- **`host` and `hostDoorEnabled`** — synchronous or async callback answering Host Door frames from guests that declare the `wasiverse_host` import.
- **`fuelLimit`, `deadlineMs`, `memoryBytes`, `outputBytes`, `outputKeep`, `maxFileCalls`, `maxOpenFiles`** — per-call resource caps enforced inside `wasiverse-core`.
- **`signal`** — standard `AbortSignal` cancelling a running guest cooperatively; a cancelled call reports `trapped: "cancelled"` and `fuelUsed: null`.
- **`onStdout`, `onStderr`, `streamOutput`** — streaming callbacks receiving `Buffer` chunks as the guest writes stdout or stderr.
- **`determinism`** — `{ seedHex, virtualClock, realtimeStartNs, monotonicStartNs, tickPerCallNs, sortReaddir, normalizeFilestat }` for byte-identical replay (pass `{ canonicalizeNans: true }` to `new Engine(...)` when cross-architecture NaN canonicalization is required).

## Sessions and forks

A session keeps one program alive across turns, so a turn sees what earlier turns left. `openSession(program, options)` opens one by the program's name or an alias, from the store. It never downloads. The program's catalogue entry must have sessions. Today Python's has.

```js
import { openSession } from "wasiverse";

const base = openSession("python");
base.run("import json\nseen = [1]");
const image = base.checkpoint();

const agent = openSession("python", { snapshot: image });
const done = agent.run("print(json.dumps(seen))");
process.stdout.write(done.stdout);
```

This prints `[1]`. `session.run(code, turnOptions)` and `await session.runAsync(code, turnOptions)` run one turn. A turn takes `stdin`, its own limits, `onStdout`, `onStderr`, `outputKeep`, and `signal`. A session takes a run's options, which are each turn's limits by default, and three bounds of its own. `idleMs` ends it after that long with no turn, 15 minutes by default. `lifetimeMs` ends it that long after it opened, with no bound by default. `shutdownMs` bounds the program's own shutdown at a close, 5 seconds by default. `null` lifts `idleMs` or `lifetimeMs`. `session.endedReason` says why a session ended, and a turn after the end throws `ERR_WASIVERSE_SESSION_ENDED`.

`session.checkpoint()` captures the session between turns as a `Snapshot`. A fork is a session or a run that starts from one, with `{ snapshot }`. `run(program, args, { snapshot })` calls the program's `run` entry point in the image. `snapshot.save(path)` writes it with owner-only permissions, `Snapshot.load(path)` reads it back, and `snapshot.check()` checks that the program it names is downloaded with the same files. `snapshot.origin.program` names the program that made it. Another program's image throws `ERR_WASIVERSE_SNAPSHOT_MISMATCH`, and its message names both programs.

A program whose catalogue entry has no sessions or no snapshots throws `ERR_WASIVERSE_NOT_OFFERED`. The message names the program and lists the programs that have the feature.

`packages(program)` lists the packages a program carries, each with its `name`, `version`, and `imports`, without starting it. Only Python has a listing. Another program throws `ERR_WASIVERSE_NOT_OFFERED`, and an unknown name throws `ERR_WASIVERSE_UNKNOWN_PROGRAM`.

`new Engine({ storeDir, manifestPath })` reads another store folder and catalogue file for its by-name calls, as the command's `--dir` and `--manifest` do.

`engine.openSession(wasmBytes, options)` opens a session of a reactor module you supply. Its `checkpoint()` returns the raw image as a `Buffer`, since the module is no catalogue program. Call `session.close()` and `engine.close()` when finished, so compiled modules and pool slots are released promptly.
