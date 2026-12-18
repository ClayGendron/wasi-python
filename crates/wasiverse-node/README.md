# wasiverse

Run WebAssembly programs such as Python, jq and ripgrep in a sandbox, from Node or Bun or with the `wasiverse` command. The program sees only the folders and limits you give it.

```sh
npm install wasiverse
```

```js
import { download, runAsync } from "wasiverse";

await download(["jq"]);
const done = await runAsync("jq", ["-n", "[1,2]|add"]);
process.stdout.write(done.stdout);
```

```text
3
```

A library call never downloads by itself: `download` fetches a program once, checks it against its pinned SHA-256, and keeps it for every later run. `run` and `runAsync` of a program not downloaded throw `ERR_WASIVERSE_NOT_INSTALLED`. `catalog()` lists the programs and `manual(name)` prints one's manual.

`openSession("python")` keeps a program alive across turns. Its `checkpoint()` returns a `Snapshot`, and a session or a run with `{ snapshot }` starts from it. `packages("python")` lists the packages Python carries.

The package also installs the `wasiverse` command, which downloads a program the first time it runs it:

```sh
npx wasiverse run jq -n '[1,2]|add'
```

Under Bun, `bunx --bun wasiverse` runs the command without Node.

The package installs one platform package beside it, which holds the native addon and the command for your machine. No install script runs.

- Install on every platform: https://claygendron.github.io/wasiverse/install/
- From Node and Bun: https://claygendron.github.io/wasiverse/node/
- The command: https://claygendron.github.io/wasiverse/cli/
- Source: https://github.com/ClayGendron/wasiverse

Licensed under the Apache License 2.0.
