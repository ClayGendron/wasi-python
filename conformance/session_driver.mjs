// Run the session suite's cases through the Node package, under Node or Bun, and print one JSON
// row per case, as the Rust driver prints them:
// `session_driver.mjs --suite FILE [--manifest FILE] [--case ID]...`. It never downloads.
import fs from "node:fs";
import path from "node:path";
import { Wasiverse } from "../crates/wasiverse-node/index.mjs";
import { namedGate, namedTools, readmeTools } from "./node_tools.mjs";

const USAGE = "usage: session_driver.mjs --suite FILE [--manifest FILE] [--case ID]...";

// Each error's kind by the name every library gives it, from the code the package gives it.
const KINDS = {
  ERR_WASIVERSE_UNKNOWN_PROGRAM: "UnknownProgram",
  ERR_WASIVERSE_NOT_DOWNLOADED: "NotDownloaded",
  ERR_WASIVERSE_NOT_SUPPORTED: "NotSupported",
  ERR_WASIVERSE_SESSION_ENDED: "SessionEnded",
  ERR_WASIVERSE_SESSION_BUSY: "SessionBusy",
  ERR_WASIVERSE_SNAPSHOT_MISMATCH: "SnapshotMismatch",
  ERR_WASIVERSE_SNAPSHOT_FAILED: "SnapshotFailed",
  ERR_WASIVERSE_TOOL_ERROR: "ToolError",
  ERR_WASIVERSE_TOOL_DENIED: "ToolDenied",
  ERR_WASIVERSE_INVALID: "Invalid",
  ERR_WASIVERSE_INVALID_STATE: "InvalidState",
  ERR_WASIVERSE_INVALID_GRANT: "InvalidGrant",
};

function errorRow(err) {
  return { error: KINDS[err.code] ?? "Error", message: err.message };
}

function words() {
  const argv = process.argv.slice(2);
  const out = { suite: null, manifest: null, only: [] };
  let ok = argv.length % 2 === 0;
  for (let i = 0; ok && i < argv.length; i += 2) {
    const [flag, value] = [argv[i], argv[i + 1]];
    if (flag === "--suite") out.suite = value;
    else if (flag === "--manifest") out.manifest = value;
    else if (flag === "--case") out.only.push(value);
    else ok = false;
  }
  if (!ok || !out.suite) {
    console.error(USAGE);
    process.exit(2);
  }
  return out;
}

function sessionOptions(c, root, snapshot) {
  const opts = {
    grants: (c.grants ?? []).map((g) => ({
      hostPath: path.join(root, g.host),
      sandboxPath: g.guest,
      writable: Boolean(g.writable),
    })),
    cwd: c.cwd ?? undefined,
  };
  const tools = [...(c.tools ? namedTools() : []), ...(c.readme_tools ? readmeTools() : [])];
  if (tools.length > 0) opts.tools = tools;
  if (c.gate) opts.gate = namedGate(c.gate);
  if (snapshot) opts.snapshot = snapshot;
  if (c.results) {
    opts.results = true;
    opts.maxOutputBytes = c.max_output_bytes;
  }
  return opts;
}

function turnRow(done, session, c) {
  const row = {
    status: done.exitCode,
    stdout: done.stdout.toString("utf8"),
    stderr: done.stderr.toString("utf8"),
  };
  if (done.stopped) row.stopped = done.stopped;
  if (c.results) {
    row.value = done.value === null ? null : done.value.data["text/plain"];
    row.displays = done.displays.map((d) => d.data["text/plain"]);
    row.cut = done.displaysTruncated;
  }
  if (session.endedReason !== null) row.ended = session.endedReason;
  return row;
}

function runStep(wv, c, root, state, step) {
  const name = step.session ?? "main";
  if (step.open !== undefined) {
    let from = null;
    if (step.from) {
      from = state.snapshots.get(step.from);
      if (!from) return { error: "Driver", message: "no such snapshot" };
    }
    // An empty name opens the case's own program.
    const program = step.open || c.program;
    state.sessions.set(name, wv.openSession(program, sessionOptions(c, root, from)));
    return { opened: true };
  }
  const session = state.sessions.get(name);
  if (!session) return { error: "Driver", message: "no such session" };
  if (step.turn !== undefined) {
    return turnRow(session.run(step.turn, { stdin: step.stdin ?? "" }), session, c);
  }
  if (step.snapshot !== undefined) {
    state.snapshots.set(step.snapshot, session.snapshot());
    return { snapshot: true };
  }
  if (step.close) {
    session.close();
    return { ended: session.endedReason };
  }
  return { error: "Driver", message: "a step names no action" };
}

function runCase(wv, c, root) {
  const state = { sessions: new Map(), snapshots: new Map() };
  const rows = c.steps.map((step) => {
    try {
      return runStep(wv, c, root, state, step);
    } catch (err) {
      return errorRow(err);
    }
  });
  for (const s of state.sessions.values()) s.close();
  return rows;
}

const { suite, manifest, only } = words();
const root = path.dirname(path.resolve(suite));
const cases = JSON.parse(fs.readFileSync(suite, "utf8")).cases;
const options = {};
if (manifest) options[Symbol.for("wasiverse.testCatalog")] = path.resolve(manifest);
const wv = new Wasiverse(options);
const results = cases
  .filter((c) => only.length === 0 || only.includes(c.id))
  .map((c) => ({ id: c.id, steps: runCase(wv, c, root) }));
process.stdout.write(`${JSON.stringify({ results })}\n`);
