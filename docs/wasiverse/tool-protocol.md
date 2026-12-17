# Tool protocol

This page is the wire format through which a Python program in the sandbox calls the host's tools. Read it if you serve tools from a host of your own, in any language. If you pass `tools=` to `wasiverse.run`, the library speaks it for you: see [Python API](python.md).

## The door and the protocol

A program may import one function from the host, the *door*. Through it, the program hands the host a request as bytes and gets a response as bytes. The door gives those bytes no meaning of its own.

The tool protocol is one meaning for them. Code in the Python program writes `from host import tools`, then calls a tool such as `tools.lookup_region("EMEA")`. The program's half is the pure-Python package `host`, in the Python program's standard library. The host's half in Python is `wasiverse.tools`. Another host serves the protocol from its own door function, by the rules below.

The protocol is optional. If the door never answers it, `from host import tools` raises `ImportError`. It is used when the caller passes tools or asks for results. The caller gates every tool call, and a display calls nothing of the host's.

## Version

`wasiverse.tools.PROTOCOL` is the version this host speaks: `1`. The rules on this page belong to the protocol, not to the host's Python or its settings, so an answer is the same on every host. They change only with the version.

- A field a peer may ignore can be added within a version.
- A field a peer must act on bumps `v`.
- An unknown version or operation gets a `protocol` answer naming what the host serves.
- The operation `batch` is reserved.

## Frames

A *frame* is one compact UTF-8 JSON object, sent as one door call, each way.

- `v` is the protocol version, `1`.
- `id` is the program's number for the frame. The host echoes it when it is an integer from 0 to 2\*\*53 - 1, and answers `null` otherwise. The host never trusts it.

```text
request    {"v": 1, "id": 7, "op": "list"}
           {"v": 1, "id": 8, "op": "call", "tool": "lookup_region", "args": {"code": "EMEA"}}
answer     {"v": 1, "id": 7, "ok": true, "tools": [descriptor, ...]}
           {"v": 1, "id": 8, "ok": true, "value": <JSON>}
           {"v": 1, "id": 8, "ok": false, "error": {"kind": "denied", "message": "..."}}
descriptor {"name", "description", "inputSchema", "outputSchema"?, "annotations"?}
bytes      {"$bytes": "<base64>"}
```

There are two operations:

- `list` asks for the tools. The answer's `tools` holds one *descriptor* per tool, in the order the caller gave them. A descriptor uses the Model Context Protocol's (MCP's) field names.
- `call` calls one tool by name with its arguments in `args`. The answer holds the tool's result in `value`, or an `error` with a `kind` and a `message`.

Bytes travel as an object with exactly one key, `$bytes`, holding strict base64.

## Displays

A call that asks for results (`run(..., results=True)`) has a third operation, `display`, through which the program hands the host a value or a display:

```text
request    {"v": 1, "id": 9, "op": "display", "value": false,
            "data": {"text/plain": "...", "image/png": {"$bytes": "..."}}, "truncated": []}
answer     {"v": 1, "id": 9, "ok": true, "kept": true}
           {"v": 1, "id": 9, "ok": true, "kept": false}
           {"v": 1, "id": 9, "ok": false, "error": {"kind": "too_large", "message": "..."}, "room": 120}
```

- `value` is `true` for a cell's last expression and `false` for `display()`. Of several value frames in a cell, the host keeps the last.
- `data` holds `text/plain`, and any of `text/html`, `text/markdown`, `image/svg+xml` and `application/json`, each a string, and `image/png` as `$bytes`. `truncated` may name only those six types.
- The host judges every display frame, whoever sent it. Any other type, a value of the wrong form, or a `value` that is not `true` or `false` is answered `protocol` and kept nowhere.
- A call's displays share `output_bytes` decoded bytes and 1,000 records. A display over the room left is answered `too_large` with `room`, the bytes left; the program then sends its text alone, cut to fit. A frame longer than six times the room, plus a kibibyte for its keys, is refused the same way before it is read. Once the records or the room are spent, a display is answered `"kept": false`, and the program sends nothing more in that cell.
- The host refuses a display frame that holds more than 64 values outside its strings before it decodes it, answering `protocol`.
- A display spends no tool frame and no tool request byte. Without tools, `list` and `call` are answered `protocol`, so `from host import tools` still raises `ImportError`.

The program learns the mode from its first argument after the program's name: `-Xhost-results`, or `-Xhost-results=figures` for Matplotlib's figures. It takes that argument out before the code sees `sys.argv`. A host of your own that passes neither gets no display frames.

## Kinds of failure

Each failure has a kind. In the program, each kind is raised as a subclass of `host.ToolError`, with the kind in its `.kind` attribute.

| kind | class in the program | when |
|---|---|---|
| `protocol` | `ToolProtocolError` | The frame breaks a rule below, or the answer does not match. |
| `unknown_tool` | `ToolArgumentError` (also `TypeError`) | No tool has that name. |
| `invalid_arguments` | `ToolArgumentError` | The arguments do not fit the input schema. |
| `denied` | `ToolDenied` (also `PermissionError`) | The gate or the tool refused. |
| `tool_error` | `ToolError` | The tool failed; only a message it chose crosses. |
| `timeout` | `ToolTimeout` (also `TimeoutError`) | The call ran out of time. |
| `cancelled` | `ToolCancelled` | The run was cancelled during the call. |
| `too_large` | `ToolTooLarge` | A request over 1 MiB, or an answer over 16 MiB. |
| `budget_exceeded` | `ToolBudgetExceeded` | The run's frames are used up (1,000 by default, `max_tool_calls`), or its request bytes (16 MiB by default, `max_tool_request_bytes`). |

## The rules for a request

The host checks a request in this order, before it reads any schema. Each failure is a `protocol` answer.

1. At most 1 MiB, judged from the length before the bytes are read.
2. Strict UTF-8.
3. Nested at most 64 levels, the envelope included, counted outside strings. That leaves 62 levels inside `args`.
4. JSON with no `NaN` or `Infinity`, no number that overflows a double (`1e400`), no integer literal over 64 characters, and no repeated key.
5. No lone surrogate (`"\ud800"`) in a key or a value. A surrogate pair is fine.
6. An object at the top.

Then, in order:

- a `{"$bytes": "<base64>"}` object becomes bytes; any other `$bytes` object is a `protocol` answer;
- the version and the operation are checked;
- the tool's name is looked up (`unknown_tool`);
- the arguments are checked against the tool's input schema (`invalid_arguments`).

Every frame counts toward the run's budget, including the discovery frame that `from host import tools` sends. Past the budget, the program gets `ToolBudgetExceeded` and runs on.

Answers are encoded as ASCII JSON, so an echoed lone surrogate still encodes. A message is at most 4,096 characters, and each piece of the program's text it repeats is cut to 64 characters first.

## The schema subset

A tool's input schema is a subset of JSON Schema. The validator checks these keywords:

- `type`, `enum`, `const`;
- `properties`, `required`, `additionalProperties`, `minProperties`, `maxProperties`;
- `items` (one schema), `prefixItems`, `minItems`, `maxItems`, `uniqueItems`;
- `anyOf`, `oneOf`, and a local `$ref` into `$defs` or `definitions`;
- the four numeric bounds, and `multipleOf`;
- `minLength` and `maxLength`;
- `contentEncoding: "base64"`.

The validator ignores the annotations: `title`, `description`, `default`, `examples`, `format`, `deprecated`, `readOnly`, `writeOnly`, `contentMediaType`, `discriminator`, `$schema`, `$id` and `$comment`.

`tool()` refuses any other keyword, unless the tool checks its own input (`validates_input=True`). `pattern` is refused on purpose: a regular expression run on a megabyte of the program's text can backtrack without end.

Three more rules:

- **No coercion.** `integer` is an integer, never `true` and never `5.0`. `number` is never a boolean.
- **Bytes** are accepted only where the schema says `{"type": "string", "contentEncoding": "base64"}`.
- **A budget of 100,000 steps per frame.** Past it, the call is `invalid_arguments`, "the arguments are too complex to check". A chain of `$ref`, `anyOf` and `oneOf` on one value passes at most 8 schema nodes.

## Names

A tool's name is a letter, then up to 63 letters, digits or underscores.

The program calls a tool with its properties as keyword arguments. So `tool()` refuses a property that is not a Python identifier, or that is a keyword (`from`, `class`, `max-results`). Rename the property, and map it back in the function:

```python
from wasiverse.tools import tool

schema = {"type": "object", "properties": {"sender": {"type": "string"}},
          "required": ["sender"]}

@tool(name="search_mail", input_schema=schema)
def search_mail(**args):
    return mail.search(**{"from": args["sender"]})
```

`stubs(tools)` renders each tool as the `def` line and docstring the program's function carries, under `from host import tools`, for a prompt.

## Serving the door from another host

A host that is not this library binds the door itself. The import is `wasiverse_host::call(ptr, len, out_ptr_ptr, out_len_ptr) -> i32`, or `host::call` with the same signature:

- answer −1 when there is no host function;
- otherwise read the request from the program's memory, get space for the response from the program's exported `host_alloc`, write the response there, store its pointer and length at the two out-addresses, and answer 0;
- answer −2 if the host fails.

Frames are opaque bytes to the door. To serve tools, read and write them by the rules on this page.

## In one line

One compact JSON object per door call each way, `v` 1, two operations (`list` and `call`) and a third (`display`) when results are asked, nine kinds of failure, strict request rules and a small JSON Schema subset, all fixed by `PROTOCOL`.
