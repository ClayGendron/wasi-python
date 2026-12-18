import fs from "node:fs";
import path from "node:path";
import { Wasiverse, Mount, tool, ToolError, ToolDenied } from "../crates/wasiverse-node/index.mjs";

const args = process.argv.slice(2);
let wasmDir = "";
let casesPath = "";
for (let i = 0; i < args.length; i += 1) {
  if (args[i] === "--wasm-dir") wasmDir = args[++i];
  else if (args[i] === "--cases") casesPath = args[++i];
}
if (!wasmDir || !casesPath) {
  console.error("Usage: node_driver.mjs --wasm-dir <dir> --cases <cases.json>");
  process.exit(2);
}

// The named tools every host serves to the tool cases, by the same schemas and behaviour.
const ECHO_SCHEMA = {
  type: "object",
  properties: { text: { type: "string", maxLength: 20 } },
  required: ["text"],
  additionalProperties: false,
};
const ADD_SCHEMA = {
  type: "object",
  properties: { a: { type: "integer" }, b: { type: "number", minimum: 0 } },
  required: ["a", "b"],
  additionalProperties: false,
};
const BLOB_SCHEMA = {
  type: "object",
  properties: { data: { type: "string", contentEncoding: "base64" } },
  required: ["data"],
};
const EMPTY_SCHEMA = { type: "object", properties: {} };

function namedTools() {
  return [
    tool({
      name: "echo",
      description: "Say the text back.",
      inputSchema: ECHO_SCHEMA,
      readOnly: true,
      fn: ({ text }) => ({ echo: text, length: Array.from(text).length }),
    }),
    tool({
      name: "add",
      description: "Add two numbers.",
      inputSchema: ADD_SCHEMA,
      fn: ({ a, b }) => {
        if (typeof a === "bigint" || typeof b === "bigint") return { sum: BigInt(a) + BigInt(b) };
        return { sum: a + b };
      },
    }),
    tool({
      name: "blob",
      description: "Reverse the bytes.",
      inputSchema: BLOB_SCHEMA,
      fn: ({ data }) => Buffer.from(data).reverse(),
    }),
    tool({
      name: "fail",
      description: "Fail with a message.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new ToolError("the ledger is closed");
      },
    }),
    tool({
      name: "crash",
      description: "Fail inside.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new Error("boom");
      },
    }),
    tool({
      name: "refuse",
      description: "Refuse.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new ToolDenied("not for this run");
      },
    }),
  ];
}

function namedGate(spec) {
  const deny = spec.deny || [];
  const denyWith = spec.deny_with || {};
  return (call) => {
    if (Object.hasOwn(denyWith, call.tool.name)) throw new ToolDenied(denyWith[call.tool.name]);
    return !deny.includes(call.tool.name);
  };
}

/** A tool record as every host writes it, without the faults, whose words are each host's. */
function recordRow(record) {
  return {
    frames: record.frames,
    unlisted: record.unlisted,
    abandoned: record.abandoned,
    outcomes: record.outcomes.map((o) => [
      o.seq,
      o.op,
      o.tool,
      o.outcome,
      o.message,
      o.requestBytes,
      o.responseBytes,
      o.abandoned,
    ]),
  };
}

function makeWritableMount(initFiles, sandboxPath) {
  const store = new Map();
  for (const [rel, b64] of Object.entries(initFiles || {})) {
    store.set(rel.replace(/^\/+/, ""), Buffer.from(b64, "base64"));
  }
  const handlers = {
    stat(p) {
      const k = p.replace(/^\/+/, "");
      if (k === "") return { fileType: "directory", size: 0 };
      const b = store.get(k);
      if (!b) {
        const e = new Error("not found");
        e.code = "ENOENT";
        throw e;
      }
      return { fileType: "regular", size: b.length };
    },
    list(p) {
      const k = p.replace(/^\/+/, "");
      if (k !== "") {
        const e = new Error("not found");
        e.code = "ENOENT";
        throw e;
      }
      return Array.from(store.keys()).sort();
    },
    read(p) {
      const k = p.replace(/^\/+/, "");
      const b = store.get(k);
      if (!b) {
        const e = new Error("not found");
        e.code = "ENOENT";
        throw e;
      }
      return b;
    },
    write(p, data) {
      const k = p.replace(/^\/+/, "");
      store.set(k, Buffer.from(data));
    },
  };
  return { mount: new Mount(handlers, sandboxPath, { writable: true }), store };
}

function snapshotDirB64(dir) {
  const out = {};
  for (const name of fs.readdirSync(dir).sort()) {
    const full = path.join(dir, name);
    if (fs.statSync(full).isFile()) {
      out[name] = fs.readFileSync(full).toString("base64");
    }
  }
  return out;
}

/** The row of a case the host refused before the guest started. */
function refusedRow(id) {
  return {
    id,
    exit_code: null,
    trapped: null,
    stdout_b64: "",
    stderr_b64: "",
    fuel_used: null,
    output_truncated: false,
    fs_after: {},
    refused: true,
  };
}

const suite = JSON.parse(fs.readFileSync(casesPath, "utf8"));
const tag = typeof Bun !== "undefined" ? "bun" : "node";
const storeDir = path.join(wasmDir, `${tag}-store`);
const wv = new Wasiverse({ storeDir, disableCache: true });

const results = [];
for (const c of suite.cases) {
  const stem = path.basename(c.fixture, ".wat");
  const wasm = fs.readFileSync(path.join(wasmDir, `${stem}.wasm`));
  const argv = c.args && c.args.length > 0 ? c.args : [c.id];
  const opts = {
    env: c.env || {},
    stdin: c.stdin_b64 ? Buffer.from(c.stdin_b64, "base64") : Buffer.alloc(0),
    fuelLimit: c.fuel_limit !== undefined ? c.fuel_limit : null,
  };
  if (c.memory_bytes !== undefined) opts.memoryBytes = c.memory_bytes;
  if (c.output_bytes !== undefined) opts.outputBytes = c.output_bytes;
  if (c.output_keep !== undefined) opts.outputKeep = c.output_keep;
  if (c.max_file_calls !== undefined) opts.maxFileCalls = c.max_file_calls;
  if (c.cwd !== undefined) opts.cwd = c.cwd;
  if (c.max_host_request_bytes !== undefined) opts.maxHostRequestBytes = c.max_host_request_bytes;
  const streamed = [];
  if (c.stream_output) {
    opts.onStdout = (chunk) => {
      streamed.push(Buffer.from(chunk));
    };
    opts.onStderr = (chunk) => {
      streamed.push(Buffer.from(chunk));
    };
  }

  if (c.determinism) {
    opts.determinism = {
      seedHex: c.determinism.seed_hex,
      virtualClock: Boolean(c.determinism.virtual_clock),
      realtimeStartNs: c.determinism.realtime_start_ns,
      monotonicStartNs: c.determinism.monotonic_start_ns,
      tickPerCallNs: c.determinism.tick_per_call_ns,
    };
  }

  let writableStore = null;
  if (c.mounts && c.mounts.length > 0) {
    opts.mounts = [];
    for (const m of c.mounts) {
      if (m.writable) {
        const { mount, store } = makeWritableMount(m.files, m.guest_path);
        if (!writableStore) writableStore = store;
        opts.mounts.push(mount);
      } else {
        const files = {};
        for (const [rel, b64] of Object.entries(m.files || {})) {
          files[rel] = Buffer.from(b64, "base64");
        }
        opts.mounts.push(new Mount({ files }, m.guest_path));
      }
    }
  }

  const grantDirs = [];
  if (c.grants && c.grants.length > 0) {
    opts.grants = [];
    for (let idx = 0; idx < c.grants.length; idx += 1) {
      const g = c.grants[idx];
      const gdir = path.join(wasmDir, `${tag}-grant-${c.id}-${idx}`);
      fs.mkdirSync(gdir, { recursive: true });
      for (const [rel, b64] of Object.entries(g.files || {})) {
        fs.writeFileSync(path.join(gdir, rel), Buffer.from(b64, "base64"));
      }
      opts.grants.push({
        hostPath: gdir,
        sandboxPath: g.guest_path,
        writable: Boolean(g.writable),
      });
      grantDirs.push(gdir);
    }
  }

  if (c.host_door && c.host_door.enabled) {
    opts.host =
      c.host_door.mode === "prefix_pong"
        ? (frame) => Buffer.concat([Buffer.from("pong:"), frame])
        : () => null;
  }
  if (c.tools) {
    opts.tools = namedTools();
    if (c.gate) opts.gate = namedGate(c.gate);
    if (c.max_tool_calls !== undefined) opts.maxToolCalls = c.max_tool_calls;
    if (c.max_tool_request_bytes !== undefined) {
      opts.maxToolRequestBytes = c.max_tool_request_bytes;
    }
  }
  if (c.pre_cancel) {
    const ac = new AbortController();
    ac.abort();
    opts.signal = ac.signal;
  }
  let res;
  try {
    res = await wv.runWasmAsync(wasm, argv, opts);
  } catch (err) {
    if (err && err.code === "ERR_WASIVERSE_INVALID_GRANT" && c.expected && c.expected.refused) {
      results.push(refusedRow(c.id));
      continue;
    }
    throw err;
  }

  let fsAfter = {};
  if (grantDirs.length > 0) {
    fsAfter = snapshotDirB64(grantDirs[0]);
  } else if (writableStore) {
    for (const k of Array.from(writableStore.keys()).sort()) {
      fsAfter[k] = writableStore.get(k).toString("base64");
    }
  }

  const row = {
    id: c.id,
    exit_code: res.exitCode,
    trapped: res.trapped,
    stdout_b64: res.stdout.toString("base64"),
    stderr_b64: res.stderr.toString("base64"),
    fuel_used: res.fuelUsed,
    output_truncated: res.truncated.length > 0,
    fs_after: fsAfter,
  };
  if (c.tools) row.tools_record = res.tools ? recordRow(res.tools) : null;
  if (c.stream_output) row.streamed_b64 = Buffer.concat(streamed).toString("base64");
  results.push(row);
}

console.log(JSON.stringify(results, null, 2));
