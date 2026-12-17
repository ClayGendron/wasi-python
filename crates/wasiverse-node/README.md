# wasiverse

Run WebAssembly programs such as Python, jq and ripgrep in a sandbox, from Node or Bun or with the `wasiverse` command. The program sees only the folders and limits you give it.

```sh
npm install wasiverse
npx wasiverse run jq -n '[1,2]|add'
```

```text
3
```

A program not downloaded yet is fetched on its first run, checked against its pinned SHA-256 and kept for every later run. Under Bun, `bunx --bun wasiverse` runs the command without Node.

The package installs one platform package beside it, which holds the native addon and the command for your machine. No install script runs.

- Install on every platform: https://claygendron.github.io/wasi-python/wasiverse/install/
- From Node and Bun: https://claygendron.github.io/wasi-python/wasiverse/node/
- The command: https://claygendron.github.io/wasi-python/wasiverse/cli/
- Source: https://github.com/ClayGendron/wasi-python

Licensed under the Apache License 2.0.
