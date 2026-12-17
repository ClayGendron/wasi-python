#!/usr/bin/env node
"use strict";

// The `wasiverse` command for npm and Bun installs: it starts the native binary from this
// machine's platform package with the same arguments and streams, and ends as the binary ended,
// with its exit status or by the signal that stopped it. It reads no stream and prints nothing of
// its own, except why the binary could not be started.

const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const { nativePackageDir } = require("../lib/platform.cjs");

function commandFile() {
  const name = process.platform === "win32" ? "wasiverse.exe" : "wasiverse";
  return path.join(nativePackageDir(), "bin", name);
}

function start(file, args) {
  return spawnSync(file, args, { stdio: "inherit", windowsHide: false });
}

function main() {
  let file;
  try {
    file = commandFile();
  } catch (err) {
    process.stderr.write(`${err.message}\n`);
    return 1;
  }
  // Ctrl-C reaches the binary too, which decides what it means; this process waits for it.
  const ignore = () => {};
  process.on("SIGINT", ignore);
  const args = process.argv.slice(2);
  let result = start(file, args);
  if (result.error && result.error.code === "EACCES") {
    // A package manager that dropped the executable bit: restore it once and try again.
    try {
      fs.chmodSync(file, 0o755);
      result = start(file, args);
    } catch {
      // Keep the first error.
    }
  }
  process.removeListener("SIGINT", ignore);
  if (result.error) {
    process.stderr.write(`wasiverse: could not start ${file}: ${result.error.message}\n`);
    return 1;
  }
  if (result.signal) {
    process.kill(process.pid, result.signal);
    // A signal this runtime catches or ignores (SIGPIPE in Node) did not end it: exit as a shell
    // reports a death by that signal.
    return 128 + (os.constants.signals[result.signal] || 0);
  }
  return result.status === null ? 1 : result.status;
}

process.exitCode = main();
