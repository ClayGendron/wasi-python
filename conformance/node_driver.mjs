import fs from "node:fs";
import path from "node:path";
import { Engine } from "../crates/wasiverse-node/index.mjs";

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

const suite = JSON.parse(fs.readFileSync(casesPath, "utf8"));
const engine = new Engine({ pooling: false, disableCache: true });

const results = [];
for (const c of suite.cases) {
  const stem = path.basename(c.fixture, ".wat");
  const wasm = fs.readFileSync(path.join(wasmDir, `${stem}.wasm`));
  const opts = {
    args: c.args && c.args.length > 0 ? c.args : [c.id],
    env: c.env || {},
    stdin: c.stdin_b64 ? Buffer.from(c.stdin_b64, "base64") : Buffer.alloc(0),
    fuelLimit: c.fuel_limit !== undefined ? c.fuel_limit : null,
  };
  if (c.determinism) {
    opts.determinism = {
      seedHex: c.determinism.seed_hex,
      virtualClock: Boolean(c.determinism.virtual_clock),
      realtimeStartNs: c.determinism.realtime_start_ns,
      monotonicStartNs: c.determinism.monotonic_start_ns,
      tickPerCallNs: c.determinism.tick_per_call_ns,
    };
  }
  if (c.mounts && c.mounts.length > 0) {
    opts.mounts = {};
    for (const m of c.mounts) {
      const files = {};
      for (const [rel, b64] of Object.entries(m.files || {})) {
        files[rel] = Buffer.from(b64, "base64");
      }
      opts.mounts[m.guest_path] = { writable: Boolean(m.writable), files };
    }
  }
  if (c.host_door && c.host_door.enabled) {
    opts.hostDoorEnabled = true;
    opts.host =
      c.host_door.mode === "prefix_pong"
        ? (frame) => Buffer.concat([Buffer.from("pong:"), frame])
        : () => null;
  }
  if (c.pre_cancel) {
    const ac = new AbortController();
    ac.abort();
    opts.signal = ac.signal;
  }
  const res = await engine.runWasmAsync(wasm, opts);
  results.push({
    id: c.id,
    exit_code: res.exitCode,
    trapped: res.trapped,
    stdout_b64: res.stdout.toString("base64"),
    stderr_b64: res.stderr.toString("base64"),
    fuel_used: res.fuelUsed,
  });
}

engine.close();
console.log(JSON.stringify(results, null, 2));
