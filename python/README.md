# wasiverse

Run WebAssembly programs such as Python, jq and ripgrep in a sandbox, from Python or with the `wasiverse` command. The program sees only the folders and limits you give it.

```sh
pip install wasiverse
```

```python
import wasiverse

wasiverse.download("jq")
done = wasiverse.run(["-n", "[1,2]|add"], program="jq")
print(done.stdout.decode(), end="")
```

```text
3
```

A library call never downloads by itself: `wasiverse.download()` fetches a program once, checks it against its pinned SHA-256, and keeps it for every later run.

The wheel also installs the `wasiverse` command, which downloads a program the first time it runs it:

```sh
wasiverse run jq -n '[1,2]|add'
python -m wasiverse run jq -n '[1,2]|add'
```

- Install on every platform: https://claygendron.github.io/wasi-python/wasiverse/install/
- The Python API: https://claygendron.github.io/wasi-python/wasiverse/python/
- Source: https://github.com/ClayGendron/wasi-python

Licensed under the Apache License 2.0. The wheel's `THIRD-PARTY-NOTICES.md` holds the licences of the code compiled into it.
