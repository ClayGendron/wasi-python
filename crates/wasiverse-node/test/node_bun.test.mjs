import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

import apiDefault, {
  Engine,
  StepMachine,
  Session,
  Snapshot,
  Mount,
  HandleMount,
  ERROR_CODES,
  runWasm,
  runWasmAsync,
  openSession,
  packages,
  stats,
  setWarningHandler,
  resetStatsForTest,
} from "../index.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, "../../..");
const CONFORMANCE_FIXTURES_DIR = path.join(REPO_ROOT, "conformance", "fixtures");
const NODE_FIXTURES_DIR = path.join(__dirname, "fixtures");
const DTS_PATH = path.resolve(__dirname, "../index.d.ts");
const CJS_PATH = path.resolve(__dirname, "../index.cjs");

const tmpWasmDir = fs.mkdtempSync(path.join(os.tmpdir(), "wasiverse-node-test-"));

function compileFixtures() {
  for (const dir of [CONFORMANCE_FIXTURES_DIR, NODE_FIXTURES_DIR]) {
    execFileSync(
      "cargo",
      [
        "run",
        "--quiet",
        "-p",
        "wasiverse-tools",
        "--bin",
        "conformance_driver",
        "--",
        "--compile-dir",
        dir,
        "--wasm-dir",
        tmpWasmDir,
      ],
      { cwd: REPO_ROOT, stdio: "inherit", env: { ...process.env, CARGO_BUILD_JOBS: "2" } }
    );
  }
}

function loadWasm(name) {
  return fs.readFileSync(path.join(tmpWasmDir, `${name}.wasm`));
}

const tests = [];
function testCase(name, fn) {
  tests.push({ name, fn });
}

testCase("cjs_esm_and_dts_export_parity", async () => {
  const require = createRequire(import.meta.url);
  const cjsApi = require(CJS_PATH);
  const runtimeKeys = Object.keys(cjsApi).sort();
  assert.deepEqual(Object.keys(apiDefault).sort(), runtimeKeys);

  const dtsText = fs.readFileSync(DTS_PATH, "utf8");
  for (const key of runtimeKeys) {
    const declRe = new RegExp(`export\\s+declare\\s+(?:class|function|const)\\s+${key}\\b`);
    assert.ok(declRe.test(dtsText), `index.d.ts missing export declaration for '${key}'`);
  }
  const pkg = JSON.parse(fs.readFileSync(path.resolve(__dirname, "../package.json"), "utf8"));
  assert.deepEqual(pkg.dependencies || {}, {}, "package.json must have zero runtime dependencies");
  const expectedRepoUrl = "https://github.com/ClayGendron/wasiverse.git";
  assert.equal(pkg.repository?.type, "git");
  assert.equal(pkg.repository?.url, expectedRepoUrl);
  assert.ok(!pkg.files.includes("wasiverse.node"), "root package must not bundle a single-platform .node binary");
  const npmRoot = path.resolve(__dirname, "../npm");
  const platDirs = fs.readdirSync(npmRoot).sort();
  const discovered = {};
  for (const plat of platDirs) {
    const platPkg = JSON.parse(fs.readFileSync(path.join(npmRoot, plat, "package.json"), "utf8"));
    assert.equal(platPkg.name, `@wasiverse/native-${plat}`);
    assert.equal(platPkg.version, pkg.version);
    assert.equal(platPkg.repository?.type, "git");
    assert.equal(platPkg.repository?.url, expectedRepoUrl);
    assert.equal(platPkg.main, "wasiverse.node");
    const command = platPkg.os[0] === "win32" ? "bin/wasiverse.exe" : "bin/wasiverse";
    assert.deepEqual(platPkg.files, ["wasiverse.node", command, "README.md", "LICENSE", "THIRD-PARTY-NOTICES.md"]);
    assert.ok(Array.isArray(platPkg.os) && platPkg.os.length === 1);
    assert.ok(Array.isArray(platPkg.cpu) && platPkg.cpu.length === 1);
    discovered[platPkg.name] = platPkg.version;
  }
  assert.deepEqual(pkg.optionalDependencies, discovered);
});

testCase("twelve_concurrent_suspended_calls_complete_without_libuv_deadlock", async () => {
  const doorWasm = loadWasm("host_door");
  const engine = new Engine({ totalCoreInstances: 16, disableCache: true });
  const total = 12;
  let arrived = 0;
  let releaseBarrier;
  const barrier = new Promise((resolve) => {
    releaseBarrier = resolve;
  });

  const promises = [];
  for (let i = 0; i < total; i += 1) {
    promises.push(
      engine.runWasmAsync(doorWasm, {
        hostDoorEnabled: true,
        host: async (frame) => {
          arrived += 1;
          if (arrived === total) releaseBarrier();
          await barrier;
          return Buffer.concat([Buffer.from(`ok-${i}:`), frame]);
        },
      })
    );
  }

  const results = await Promise.all(promises);
  assert.equal(arrived, total);
  for (let i = 0; i < total; i += 1) {
    assert.equal(results[i].exitCode, 0);
    assert.equal(results[i].trapped, null);
    assert.equal(results[i].stdout.toString("utf8"), `ok-${i}:ping`);
    assert.ok(typeof results[i].fuelUsed === "number" && results[i].fuelUsed > 0);
  }
  engine.close();
});

testCase("clean_child_process_exit_with_zero_lingering_handles", async () => {
  const fuelWasmPath = path.join(tmpWasmDir, "fuel_loop.wasm");
  const script = `
    import fs from "node:fs";
    import { runWasmAsync, setWarningHandler } from ${JSON.stringify(
      path.resolve(__dirname, "../index.mjs")
    )};
    setWarningHandler(() => {});
    const wasm = fs.readFileSync(${JSON.stringify(fuelWasmPath)});
    const r = await runWasmAsync(wasm, {});
    if (r.exitCode !== 0) process.exit(9);
  `;
  const proc = spawnSync(process.execPath, ["--input-type=module", "-e", script], {
    cwd: REPO_ROOT,
    timeout: 15000,
    encoding: "utf8",
  });
  assert.equal(proc.status, 0, `child failed: stdout=${proc.stdout} stderr=${proc.stderr}`);
  assert.equal(proc.signal, null, "child must exit naturally without timeout kill");
});

testCase("single_slot_pool_recovers_after_trap_fuel_exhaustion_and_abort_cancel", async () => {
  const engine = new Engine({ totalCoreInstances: 1, disableCache: true });
  const trapWasm = loadWasm("trap_unreachable");
  const fuelWasm = loadWasm("fuel_loop");
  const spinWasm = loadWasm("spin_infinite");

  const rTrap = await engine.runWasmAsync(trapWasm, {});
  assert.equal(rTrap.exitCode, null);
  assert.ok(rTrap.trapped && rTrap.trapped.length > 0);

  const rFuel = await engine.runWasmAsync(fuelWasm, { fuelLimit: 200n });
  assert.equal(rFuel.exitCode, null);
  assert.equal(rFuel.trapped, "out of fuel");

  const ac = new AbortController();
  ac.abort();
  const rPreAborted = await engine.runWasmAsync(spinWasm, { signal: ac.signal });
  assert.equal(rPreAborted.exitCode, null);
  assert.equal(rPreAborted.trapped, "cancelled");
  assert.equal(rPreAborted.fuelUsed, null, "cancelled run must report null fuelUsed");

  const ac2 = new AbortController();
  const doorWasm = loadWasm("host_door");
  const rMidAbort = await engine.runWasmAsync(doorWasm, {
    hostDoorEnabled: true,
    signal: ac2.signal,
    host: async (frame) => {
      ac2.abort();
      return frame;
    },
  });
  assert.equal(rMidAbort.exitCode, null);
  assert.equal(rMidAbort.trapped, "cancelled");
  assert.equal(rMidAbort.fuelUsed, null);

  const rHealthy = await engine.runWasmAsync(fuelWasm, {});
  assert.equal(rHealthy.exitCode, 0);
  assert.equal(rHealthy.trapped, null);
  assert.equal(rHealthy.stdout.readUInt32LE(0), 19900);
  engine.close();
});

testCase("js_virtual_mounts_writable_writes_rollback_ebadf_fbig_and_fault_containment", async () => {
  const fsWasm = loadWasm("fs_roundtrip");
  const writeWasm = loadWasm("write_and_trap");
  const roFiles = new Map([["/hello.txt", Buffer.from("from-js-mount")]]);
  const roMount = new Mount({
    writable: false,
    stat: async (p) => {
      if (p === "/" || p === "") return { fileType: "directory", size: 0 };
      const buf = roFiles.get(p);
      if (!buf) throw Object.assign(new Error("missing"), { code: "ENOENT" });
      return { fileType: "file", size: buf.length };
    },
    list: async () => [{ name: "hello.txt", fileType: "file" }],
    read: async (p) => {
      const buf = roFiles.get(p);
      if (!buf) throw Object.assign(new Error("missing"), { code: "ENOENT" });
      return buf;
    },
  });

  const okRes = await runWasmAsync(fsWasm, { mounts: { "/": roMount } });
  assert.equal(okRes.exitCode, 0);
  assert.equal(okRes.stdout.toString("utf8"), "from-js-mount|ROFS");
  assert.ok(okRes.fileRecord.refused.length >= 1);
  assert.equal(typeof okRes.fileRecord.refused[0].mount, "string");
  assert.equal(typeof okRes.fileRecord.refused[0].method, "string");
  assert.ok(Array.isArray(okRes.fileRecord.refused[0].paths));

  // Writable mount: sequential WriteTarget::At writes must concatenate ("AAABBB").
  const rwStore = new Map([["/out.txt", Buffer.from("ORIGINAL")]]);
  const makeRwMount = (maxStagedBytes) =>
    new Mount({
      writable: true,
      maxStagedBytes,
      stat: async (p) => {
        if (p === "/") return { fileType: "directory", size: 0 };
        const buf = rwStore.get(p);
        if (!buf) throw Object.assign(new Error("missing"), { code: "ENOENT" });
        return { fileType: "file", size: buf.length };
      },
      list: async () => Array.from(rwStore.keys()).map((k) => ({ name: k.slice(1), fileType: "file" })),
      read: async (p) => {
        const buf = rwStore.get(p);
        if (!buf) throw Object.assign(new Error("missing"), { code: "ENOENT" });
        return buf;
      },
      write: async (p, data) => {
        rwStore.set(p, Buffer.from(data));
      },
    });

  // Trap before close (argc=2) MUST NOT commit dirty writes (commit=false rollback).
  const trappedWrite = await runWasmAsync(writeWasm, {
    args: ["prog", "trap"],
    mounts: { "/": makeRwMount(1024) },
  });
  assert.equal(trappedWrite.exitCode, null);
  assert.equal(rwStore.get("/out.txt").toString("utf8"), "ORIGINAL");

  // Normal close (argc=1) commits sequential "AAA" + "BBB" -> "AAABBB".
  const cleanWrite = await runWasmAsync(writeWasm, {
    args: ["prog"],
    mounts: { "/": makeRwMount(1024) },
  });
  assert.equal(cleanWrite.exitCode, 0);
  assert.equal(rwStore.get("/out.txt").toString("utf8"), "AAABBB");

  // Seeking beyond maxStagedBytes (argc=3 -> offset 4096 > 1024) returns WASI EFBIG (22).
  const bigWrite = await runWasmAsync(writeWasm, {
    args: ["prog", "a", "big"],
    mounts: { "/": makeRwMount(1024) },
  });
  assert.equal(bigWrite.exitCode, 0);
  assert.equal(bigWrite.stdout.readInt32LE(0), 22, "expected WASI Errno::Fbig (22)");

  // EBADF maps to valid Rust Errno::Badf (no ERR_WASIVERSE_PROTOCOL serde crash).
  const ebadfMount = new Mount({
    writable: false,
    stat: () => {
      throw Object.assign(new Error("bad fd"), { code: "EBADF" });
    },
    list: () => [],
    read: () => Buffer.alloc(0),
  });
  const ebadfRes = await runWasmAsync(fsWasm, { mounts: { "/": ebadfMount } });
  assert.equal(ebadfRes.exitCode, 0);

  // Thrown JS error or non-object (`throw null`) records a FileFault without crashing native code.
  const brokenMount = new Mount({
    writable: false,
    stat: () => {
      throw null;
    },
    list: () => [],
    read: () => Buffer.alloc(0),
  });
  const faultRes = await runWasmAsync(fsWasm, { mounts: { "/": brokenMount } });
  assert.equal(faultRes.exitCode, 0);
  assert.ok(faultRes.fileRecord.faults.length >= 1, "expected recorded FileFault for throw null");

  // Invalid mount spec must reject with ERR_WASIVERSE_INVALID_GRANT rather than silently dropping.
  assert.throws(
    () => runWasm(fsWasm, { mounts: { "/": { bogus: true } } }),
    (err) => err instanceof Error && err.code === ERROR_CODES.INVALID_GRANT
  );

  // HandleMount dispatches raw 18-op requests directly too.
  let handleOps = 0;
  const handleMount = new HandleMount({
    writable: false,
    handle: () => {
      handleOps += 1;
      throw Object.assign(new Error("not found"), { code: "ENOENT" });
    },
  });
  const handleRes = await runWasmAsync(fsWasm, { mounts: { "/": handleMount } });
  assert.equal(handleRes.exitCode, 0);
  assert.ok(handleOps >= 1);
});

testCase("host_door_sync_async_thrown_error_and_explicit_null_limit_override", async () => {
  const doorWasm = loadWasm("host_door");
  const bigDoorWasm = loadWasm("big_door");

  const syncRes = runWasm(doorWasm, {
    hostDoorEnabled: true,
    host: (frame) => Buffer.concat([Buffer.from("sync:"), frame]),
  });
  assert.equal(syncRes.exitCode, 0);
  assert.equal(syncRes.stdout.toString("utf8"), "sync:ping");

  const throwRes = await runWasmAsync(doorWasm, {
    hostDoorEnabled: true,
    host: async () => {
      throw new Error("host boom");
    },
  });
  assert.equal(throwRes.exitCode, 0);
  assert.equal(throwRes.stdout.toString("utf8"), "HOST_FAULT");

  // Default 1 MiB cap refuses a 1.5 MiB Host Door frame with -2 (DOOR_HOST_FAULT).
  const capped = await runWasmAsync(bigDoorWasm, {
    hostDoorEnabled: true,
    host: () => Buffer.from("ok"),
  });
  assert.equal(capped.exitCode, 0);
  assert.equal(capped.stdout.readInt32LE(0), -2);

  // Explicit `maxHostRequestBytes: null` lifts the cap so the 1.5 MiB frame succeeds (rc === 0).
  let seenBytes = 0;
  const uncapped = await runWasmAsync(bigDoorWasm, {
    hostDoorEnabled: true,
    maxHostRequestBytes: null,
    host: (frame) => {
      seenBytes = frame.length;
      return Buffer.from("ok");
    },
  });
  assert.equal(uncapped.exitCode, 0);
  assert.equal(uncapped.stdout.readInt32LE(0), 0);
  assert.equal(seenBytes, 1500000);
});

testCase("deterministic_replay_produces_identical_bytes_and_fuel", async () => {
  const detWasm = loadWasm("determinism");
  const detOpts = {
    determinism: {
      seedHex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
      virtualClock: true,
      realtimeStartNs: 1767225600000000000n,
      monotonicStartNs: 1000000,
      tickPerCallNs: 5000,
    },
  };
  const a = await runWasmAsync(detWasm, detOpts);
  const b = await runWasmAsync(detWasm, detOpts);
  assert.equal(a.exitCode, 0);
  assert.equal(a.stdout.length, 32);
  assert.deepEqual(a.stdout, b.stdout);
  assert.equal(a.fuelUsed, b.fuelUsed);
  assert.ok(typeof JSON.stringify(a) === "string");
});

testCase("session_stateful_turns_streaming_checkpoint_and_error_abort", async () => {
  const sessWasm = loadWasm("session_reactor");
  const sess = openSession(sessWasm, {
    hostDoorEnabled: true,
    host: async (frame) => Buffer.concat([Buffer.from("reply:"), frame]),
  });
  assert.ok(sess instanceof Session);
  assert.equal(sess.phase, "open");

  const streamed = [];
  const t1 = sess.run("i", {
    onStdout: (chunk) => streamed.push(chunk.toString("utf8")),
  });
  assert.equal(t1.exitCode, 0);
  assert.equal(t1.stdout.toString("utf8"), "n=1\n");
  assert.equal(streamed.join(""), "n=1\n");
  assert.equal(t1.endedSession, false);
  assert.equal(sess.phase, "open");

  const asyncStreamed = [];
  const t2 = await sess.runAsync("i", {
    onStdout: async (chunk) => {
      asyncStreamed.push(chunk.toString("utf8"));
    },
  });
  assert.equal(t2.stdout.toString("utf8"), "n=2\n");
  assert.equal(asyncStreamed.join(""), "n=2\n");

  const tDoor = await sess.runAsync("d-hello");
  assert.equal(tDoor.stdout.toString("utf8"), "reply:d-hello");

  const snapBytes = sess.checkpoint();
  assert.ok(Buffer.isBuffer(snapBytes) && snapBytes.length >= 65536);

  const tQuit = await sess.runAsync("q");
  assert.equal(tQuit.stdout.toString("utf8"), "bye\n");
  assert.equal(tQuit.exitCode, 7);
  assert.equal(tQuit.endedSession, true);
  assert.equal(sess.phase, "ended");

  assert.throws(
    () => sess.run("i"),
    (err) => err instanceof Error && err.code === ERROR_CODES.SESSION_ENDED
  );
  sess.close();

  // Turn error (missing host_alloc) must cleanly transition Session to "ended" and release sessionsOpen.
  const openBefore = stats().sessionsOpen;
  const brokenSess = openSession(loadWasm("broken_reactor"), {
    hostDoorEnabled: true,
    host: () => Buffer.from("reply"),
  });
  assert.equal(stats().sessionsOpen, openBefore + 1);
  let turnErr = null;
  try {
    await brokenSess.runAsync("trigger");
  } catch (err) {
    turnErr = err;
  }
  assert.ok(turnErr instanceof Error && turnErr.code === ERROR_CODES.RUNTIME);
  assert.equal(brokenSess.phase, "ended");
  assert.ok(brokenSess.endedReason && brokenSess.endedReason.length > 0);
  assert.equal(stats().sessionsOpen, openBefore);
  brokenSess.close();
});

testCase("cwd_sets_pwd_and_a_refused_cwd_throws_before_the_guest_starts", async () => {
  const envPrint = loadWasm("env_print");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "wasiverse-node-cwd-"));
  fs.mkdirSync(path.join(tmp, "work"));
  const grants = [{ hostPath: tmp, guestPath: "/data", writable: false }];
  const res = await runWasmAsync(envPrint, { env: { FOO: "1" }, grants, cwd: "/data/work" });
  assert.equal(res.exitCode, 0);
  assert.equal(res.stdout.toString("utf8"), "FOO=1\nPWD=/data/work\n");
  const unset = runWasm(envPrint, { env: { FOO: "1" }, grants });
  assert.equal(unset.stdout.toString("utf8"), "FOO=1\n");
  for (const opts of [
    { grants, cwd: "data/work" },
    { grants, cwd: "/data/../data" },
    { grants, cwd: "/elsewhere" },
    { grants, env: { PWD: "/data" } },
  ]) {
    assert.throws(
      () => runWasm(envPrint, opts),
      (err) => err instanceof Error && err.code === ERROR_CODES.INVALID_GRANT,
      JSON.stringify(opts)
    );
  }
  fs.rmSync(tmp, { recursive: true, force: true });
});

testCase("typed_error_codes_step_machine_dispose_and_engine_close", async () => {
  const badImportWasm = loadWasm("bad_import");
  assert.throws(
    () => runWasm(badImportWasm, {}),
    (err) => err instanceof Error && err.code === ERROR_CODES.DISALLOWED_IMPORT
  );

  const cacheDir = fs.mkdtempSync(path.join(os.tmpdir(), "wasiverse-node-cache-"));
  const engine = new Engine({ cacheDir });
  const fuelWasm = loadWasm("fuel_loop");
  assert.throws(
    () =>
      engine.runWasm(fuelWasm, {
        grants: [{ hostPath: cacheDir, guestPath: "/work", writable: true }],
      }),
    (err) => err instanceof Error && err.code === ERROR_CODES.INVALID_GRANT
  );

  // StepMachine exposes [Symbol.dispose] and normalizes concurrent stepAsync to ERR_WASIVERSE_CONCURRENT_STEP.
  const spinWasm = loadWasm("spin_infinite");
  const { machine } = engine.startWasm(spinWasm, { fuelSlice: 500_000_000 });
  assert.ok(machine instanceof StepMachine);
  if (typeof Symbol.dispose === "symbol") {
    assert.equal(typeof machine[Symbol.dispose], "function");
  }
  const p1 = machine.stepAsync(null);
  const p2 = machine.stepAsync(null);
  let concurrentErr = null;
  try {
    await p2;
  } catch (err) {
    concurrentErr = err;
  }
  machine.cancel();
  await p1.catch(() => {});
  machine.close();
  assert.ok(concurrentErr instanceof Error);
  assert.equal(concurrentErr.code, ERROR_CODES.CONCURRENT_STEP);

  // Engine.close() releases the underlying NativeEngine so subsequent runs reject cleanly.
  engine.close();
  assert.throws(
    () => engine.runWasm(fuelWasm, {}),
    (err) => err instanceof Error && err.code === ERROR_CODES.RUNTIME
  );

  resetStatsForTest();
  const s = stats();
  assert.equal(typeof s.compiled, "number");
  setWarningHandler(null);
  fs.rmSync(cacheDir, { recursive: true, force: true });
});

testCase("sleep_deadline_stuck_host_abort_bigint_addon_guard_and_stat_error_propagation", async () => {
  const sleepWasm = loadWasm("sleep_10s");
  const syncSleep = runWasm(sleepWasm, { deadlineMs: 80 });
  assert.equal(syncSleep.exitCode, null);
  assert.equal(syncSleep.trapped, "deadline");

  const asyncSleep = await runWasmAsync(sleepWasm, { deadlineMs: 80 });
  assert.equal(asyncSleep.exitCode, null);
  assert.equal(asyncSleep.trapped, "deadline");

  // Stuck async host callback MUST not hang once AbortSignal fires.
  const doorWasm = loadWasm("host_door");
  const ac = new AbortController();
  const stuckPromise = runWasmAsync(doorWasm, {
    hostDoorEnabled: true,
    signal: ac.signal,
    host: async () => new Promise(() => {}),
  });
  setTimeout(() => ac.abort(), 30);
  const stuckRes = await stuckPromise;
  assert.equal(stuckRes.exitCode, null);
  assert.equal(stuckRes.trapped, "cancelled");

  // 64-bit BigInt fuelLimit above u32::MAX must work without truncation or error.
  const fuelWasm = loadWasm("fuel_loop");
  const bigFuelRes = runWasm(fuelWasm, { fuelLimit: 10_000_000_000_000n });
  assert.equal(bigFuelRes.exitCode, 0);
  assert.equal(bigFuelRes.trapped, null);

  // Writable grant covering the Node addon directory MUST be refused.
  assert.throws(
    () =>
      runWasm(fuelWasm, {
        grants: [{ hostPath: path.dirname(CJS_PATH), guestPath: "/addon", writable: true }],
      }),
    (err) => err instanceof Error && err.code === ERROR_CODES.INVALID_GRANT
  );

  // Non-ENOENT stat() error during O_CREAT MUST propagate rather than overwriting.
  let writeCalled = false;
  const writeWasm = loadWasm("write_and_trap");
  const eaccesMount = new Mount({
    writable: true,
    stat: async (p) => {
      if (p === "/") return { fileType: "directory", size: 0 };
      throw Object.assign(new Error("access denied"), { code: "EACCES" });
    },
    list: async () => [],
    read: async () => Buffer.alloc(0),
    write: async () => {
      writeCalled = true;
    },
  });
  await runWasmAsync(writeWasm, { args: ["prog"], mounts: { "/": eaccesMount } });
  assert.equal(writeCalled, false, "O_CREAT must never overwrite when stat() fails with EACCES");
});

testCase("bigint_options_hung_onStdout_staging_cap_and_60s_default_deadline", async () => {
  const fuelWasm = loadWasm("fuel_loop");
  const sleepWasm = loadWasm("sleep_10s");

  // 1. All non-u64 BigInt option paths must throw a catchable TypeError (never abort exit 134).
  const badCalls = [
    () => runWasm(fuelWasm, { deadlineMs: 10n }),
    () => runWasm(fuelWasm, { args: [1n] }),
    () => runWasm(fuelWasm, { env: { A: 1n } }),
    () => runWasm(fuelWasm, { grants: [{ hostPath: 1n, guestPath: "/g" }] }),
    () => runWasm(fuelWasm, { grants: [{ hostPath: tmpWasmDir, guestPath: 1n }] }),
    () => runWasm(fuelWasm, { outputKeep: 1n }),
    () => runWasm(fuelWasm, { entrypoint: 1n }),
    () => runWasm(fuelWasm, { artifactsDirs: [1n] }),
    () => new Engine({ maxConcurrent: 1n }),
  ];
  for (const fn of badCalls) {
    assert.throws(fn, (err) => err instanceof TypeError && err.code === ERROR_CODES.RUNTIME);
  }

  // 2. Hung async onStdout callback must terminate cleanly on AbortSignal (never hang).
  const acOut = new AbortController();
  const hungOutPromise = runWasmAsync(fuelWasm, {
    signal: acOut.signal,
    onStdout: () => new Promise(() => {}),
  });
  setTimeout(() => acOut.abort(), 30);
  const hungOutRes = await hungOutPromise;
  assert.equal(hungOutRes.exitCode, null);
  assert.equal(hungOutRes.trapped, "cancelled");

  // 3. Run-wide JS Mount staging cap: opening multiple handles under a small memoryBytes cap
  //    shares one StagingBudget and refuses aggregate growth past the cap with WASI EFBIG (22).
  const stageWasm = loadWasm("stage_overflow");
  const smallFiles = new Map();
  const cappedMount = new Mount({
    writable: true,
    stat: async (p) => {
      if (p === "/") return { fileType: "directory", size: 0 };
      const buf = smallFiles.get(p);
      if (!buf) throw Object.assign(new Error("missing"), { code: "ENOENT" });
      return { fileType: "file", size: buf.length };
    },
    list: async () => [],
    read: async (p) => smallFiles.get(p) || Buffer.alloc(0),
    write: async (p, data) => {
      smallFiles.set(p, Buffer.from(data));
    },
  });
  const capRes = await runWasmAsync(stageWasm, {
    memoryBytes: 64 * 1024,
    mounts: { "/": cappedMount },
  });
  assert.equal(capRes.exitCode, 0);
  assert.equal(capRes.stdout.length, 8);
  assert.equal(capRes.stdout.readUInt32LE(0), 0, "first 40 KiB handle must fit in 64 KiB budget");
  assert.equal(
    capRes.stdout.readUInt32LE(4),
    22,
    "second 40 KiB handle must fail with WASI EFBIG (22) when aggregate exceeds 64 KiB budget"
  );

  // 4. Omitted deadlineMs must align with core's 60s default (NOT 30s): stepping sleep_10s with
  //    omitted deadlineMs yields full 10s (10_000_000_000 ns), whereas deadlineMs: 100 clamps it.
  const eng = new Engine({});
  try {
    const { machine: mDefault } = eng.startWasm(sleepWasm, {});
    const s1 = mDefault.stepSync(null);
    assert.equal(s1.kind, "needs_host");
    assert.equal(s1.request.kind, "sleep");
    assert.equal(s1.request.durationNs, 10_000_000_000);
    mDefault.close();

    const { machine: mBounded } = eng.startWasm(sleepWasm, { deadlineMs: 100 });
    const s2 = mBounded.stepSync(null);
    assert.equal(s2.kind, "needs_host");
    assert.equal(s2.request.kind, "sleep");
    assert.ok(
      s2.request.durationNs <= 110_000_000,
      `expected core sleep clamp <= 110ms, got ${s2.request.durationNs}`
    );
    mBounded.close();
  } finally {
    eng.close();
  }
});

testCase("worker_threads_terminate_and_exit_mid_run_never_abort_process", async () => {
  if (process.versions.bun) {
    console.log("NOTE: worker_threads N-API teardown test verified on Node 22 (skipped on Bun)");
    return;
  }
  const { Worker } = await import("node:worker_threads");
  const spinPath = path.join(tmpWasmDir, "spin_infinite.wasm");
  const sleepWasm = loadWasm("sleep_10s");

  // Hold an active run on the main thread concurrently while workers terminate mid-run.
  const mainRun = runWasmAsync(sleepWasm, { deadlineMs: 220 });

  // 1. Worker running runWasmAsync terminated mid-flight via worker.terminate().
  const w1 = new Worker(
    `
    const fs = require("node:fs");
    const { parentPort, workerData } = require("node:worker_threads");
    const wasiverse = require(workerData.cjsPath);
    const wasm = fs.readFileSync(workerData.spinPath);
    parentPort.postMessage("started");
    wasiverse.runWasmAsync(wasm, { fuelSlice: 50000 }).catch(() => {});
    `,
    { eval: true, workerData: { cjsPath: CJS_PATH, spinPath } }
  );
  await new Promise((resolve) => w1.once("message", resolve));
  await new Promise((r) => setTimeout(r, 30));
  await w1.terminate();

  // 2. Worker calling process.exit(0) while runWasmAsync is active.
  const w2 = new Worker(
    `
    const fs = require("node:fs");
    const { workerData } = require("node:worker_threads");
    const wasiverse = require(workerData.cjsPath);
    const wasm = fs.readFileSync(workerData.spinPath);
    wasiverse.runWasmAsync(wasm, { fuelSlice: 50000 }).catch(() => {});
    setTimeout(() => process.exit(0), 30);
    `,
    { eval: true, workerData: { cjsPath: CJS_PATH, spinPath } }
  );
  const code = await new Promise((resolve) => w2.once("exit", resolve));
  assert.equal(code, 0);

  // Concurrent main-thread run must finish cleanly despite worker teardowns.
  const mainRes = await mainRun;
  assert.equal(mainRes.exitCode, null);
  assert.equal(mainRes.trapped, "deadline");

  // Parent process must remain completely healthy and able to execute further runs.
  const fuelWasm = loadWasm("fuel_loop");
  const after = await runWasmAsync(fuelWasm, {});
  assert.equal(after.exitCode, 0);
  assert.equal(after.stdout.readUInt32LE(0), 19900);
});

// A store of four programs, all the shared session program but `plain`: `toy` (alias `toy-alias`)
// and `twin` have sessions and snapshots, `quiet` has sessions alone, `plain` has neither.
function sessionStore() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "wasiverse-node-store-"));
  const reactor = loadWasm("session_program");
  const plain = loadWasm("exit_code");
  const entry = (name, aliases, sessions, snapshots, role, bytes) => {
    fs.mkdirSync(path.join(dir, "v0.1.0", name), { recursive: true });
    fs.writeFileSync(path.join(dir, "v0.1.0", name, `${name}.wasm`), bytes);
    const sha = crypto.createHash("sha256").update(bytes).digest("hex");
    return `
[[programs]]
name = "${name}"
aliases = [${aliases}]
version = "1.0"
tier = 3
exec_model = "command"
description = "a program written for these checks"
licence = "MIT"
upstream = "${name} 1.0"
supports_sessions = ${sessions}
supports_snapshots = ${snapshots}

[[programs.files]]
role = "${role}"
asset_name = "${name}.wasm"
local_path = "${name}/${name}.wasm"
size_bytes = ${bytes.length}
sha256 = "${sha}"
`;
  };
  const manifest =
    'schema_version = 1\nrelease_tag = "v0.1.0"\nwasmtime_version = "51.0"\n' +
    'base_url = "https://example.invalid"\n' +
    entry("toy", '"toy-alias"', true, true, "reactor", reactor) +
    entry("twin", "", true, true, "reactor", reactor) +
    entry("quiet", "", true, false, "reactor", reactor) +
    entry("plain", "", false, false, "plain", plain);
  const manifestPath = path.join(dir, "catalog.toml");
  fs.writeFileSync(manifestPath, manifest);
  return { dir, manifestPath };
}

function throwsWith(fn, code, message) {
  assert.throws(fn, (err) => {
    assert.equal(err.code, code);
    assert.equal(err.message, message);
    return true;
  });
}

testCase("a_session_opens_by_name_and_forks_from_its_checkpoint", async () => {
  const { dir, manifestPath } = sessionStore();
  const engine = new Engine({ storeDir: dir, manifestPath });
  try {
    const base = engine.openSession("toy", { env: { K: "v" } });
    assert.ok(base instanceof Session);
    assert.equal(base.program, "toy");
    assert.equal(base.run("one;").stdout.toString(), "one;");
    assert.equal(base.run("two;", { stdin: "<in>" }).stdout.toString(), "<in>one;two;");
    assert.equal(base.run("a").stdout.toString(), "toy\0");
    assert.equal((await base.runAsync("e")).stdout.toString(), "K=v\0");
    const image = base.checkpoint();
    assert.ok(image instanceof Snapshot);
    assert.equal(image.origin.program, "toy");
    assert.equal(image.origin.kind, "checkpoint");
    assert.equal(image.origin.imageSha256, crypto.createHash("sha256").update(image.image).digest("hex"));
    assert.match(image.origin.madeAt, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.equal(base.run("base;").stdout.toString(), "one;two;base;");

    const a = engine.openSession("toy", { snapshot: image });
    const b = engine.openSession("toy-alias", { snapshot: image });
    assert.equal(a.run("three;").stdout.toString(), "one;two;three;");
    assert.equal(b.run("four;").stdout.toString(), "one;two;four;");
    assert.equal(b.run("a").stdout.toString(), "toy-alias\0");

    const file = path.join(dir, "saved", "toy.wpsnap");
    fs.mkdirSync(path.dirname(file), { mode: 0o700 });
    image.save(file);
    const loaded = Snapshot.load(file);
    assert.deepEqual(loaded.origin, image.origin);
    engine.checkSnapshot(loaded);
    const c = engine.openSession("toy", { snapshot: loaded });
    assert.equal(c.run("five;").stdout.toString(), "one;two;five;");
    const ran = engine.run("toy", [], { snapshot: loaded });
    assert.equal(ran.exitCode, 0);
    assert.equal(ran.stdout.toString(), "one;two;");
    assert.equal((await engine.runAsync("toy", [], { snapshot: loaded })).stdout.toString(), "one;two;");

    const quit = base.run("q");
    assert.equal(quit.exitCode, 7);
    assert.equal(base.endedReason, "quit");
    assert.throws(() => base.run("x"), (err) => err.code === ERROR_CODES.SESSION_ENDED);
    for (const s of [a, b, c]) s.close();
  } finally {
    engine.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

testCase("a_program_without_sessions_or_snapshots_is_refused_by_name", () => {
  const { dir, manifestPath } = sessionStore();
  const engine = new Engine({ storeDir: dir, manifestPath });
  const NOT_OFFERED = ERROR_CODES.NOT_OFFERED;
  assert.equal(NOT_OFFERED, "ERR_WASIVERSE_NOT_OFFERED");
  try {
    throwsWith(
      () => engine.openSession("plain"),
      NOT_OFFERED,
      "'plain' has no sessions; programs with sessions: quiet, toy, twin"
    );
    assert.throws(() => engine.openSession("nope"), (err) => err.code === ERROR_CODES.UNKNOWN_PROGRAM);
    const quiet = engine.openSession("quiet");
    quiet.run("one;");
    throwsWith(
      () => quiet.checkpoint(),
      NOT_OFFERED,
      "'quiet' has no snapshots, so its session cannot be checkpointed; programs with snapshots: toy, twin"
    );
    assert.equal(quiet.run("two;").stdout.toString(), "one;two;");
    quiet.close();
    const toy = engine.openSession("toy");
    toy.run("one;");
    const image = toy.checkpoint();
    toy.close();
    throwsWith(
      () => engine.openSession("quiet", { snapshot: image }),
      NOT_OFFERED,
      "'quiet' has no snapshots, so a session of it cannot start from one; programs with snapshots: toy, twin"
    );
    throwsWith(
      () => engine.run("quiet", [], { snapshot: image }),
      NOT_OFFERED,
      "'quiet' has no snapshots, so a run of it cannot start from one; programs with snapshots: toy, twin"
    );
    const mismatch = "snapshot mismatch: this snapshot was made by 'toy', so 'twin' cannot start from it";
    throwsWith(() => engine.openSession("twin", { snapshot: image }), ERROR_CODES.SNAPSHOT_MISMATCH, mismatch);
    throwsWith(() => engine.run("twin", [], { snapshot: image }), ERROR_CODES.SNAPSHOT_MISMATCH, mismatch);
    assert.throws(() => engine.openSession("toy", { snapshot: image.image }), TypeError);
  } finally {
    engine.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

testCase("a_sessions_bounds_are_checked_and_default_to_idle_alone", () => {
  const { dir, manifestPath } = sessionStore();
  const engine = new Engine({ storeDir: dir, manifestPath });
  try {
    for (const [opts, message] of [
      [{ idleMs: 0 }, "idleMs must be finite and positive, or null for no bound"],
      [{ lifetimeMs: -1 }, "lifetimeMs must be finite and positive, or null for no bound"],
      [{ shutdownMs: null }, "shutdownMs must be finite and not negative"],
    ]) {
      throwsWith(() => engine.openSession("toy", opts), ERROR_CODES.RUNTIME, message);
    }
    const s = engine.openSession("toy", { idleMs: null, lifetimeMs: null, shutdownMs: 0 });
    assert.equal(s.run("one;").stdout.toString(), "one;");
    s.close();
    assert.equal(s.endedReason, "closed");
  } finally {
    engine.close();
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

testCase("the_package_listing_is_pythons_and_refuses_another_name", () => {
  throwsWith(
    () => packages("jq"),
    ERROR_CODES.NOT_OFFERED,
    "'jq' has no package listing; only 'python' has one today"
  );
  assert.throws(
    () => packages("nope"),
    (err) => err.code === ERROR_CODES.UNKNOWN_PROGRAM && err.message.startsWith("unknown name 'nope'; known names: ")
  );
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), "wasiverse-node-empty-"));
  const engine = new Engine({ storeDir: empty });
  try {
    assert.throws(() => engine.packages("python3"), (err) => err.code === ERROR_CODES.NOT_INSTALLED);
  } finally {
    engine.close();
    fs.rmSync(empty, { recursive: true, force: true });
  }
});

async function main() {
  compileFixtures();
  let passed = 0;
  try {
    for (const tc of tests) {
      await tc.fn();
      passed += 1;
      console.log(`PASS ${tc.name}`);
    }
    console.log(
      `ALL ${passed}/${tests.length} Node/Bun tests passed on ${process.versions.bun ? "bun" : "node"} ${process.versions.bun || process.versions.node}`
    );
  } finally {
    fs.rmSync(tmpWasmDir, { recursive: true, force: true });
  }
}

await main();
