// Run one catalogue program by name through the Node package, under Node or Bun, and pass its
// output and exit code through as this process's own: `program_driver.mjs [--grant HOST:GUEST]...
// <program> [args...]`. Each grant is read-only. It never downloads.
import { run } from "../crates/wasiverse-node/index.mjs";

const words = process.argv.slice(2);
const grants = [];
while (words[0] === "--grant") {
  const spec = words[1] ?? "";
  const at = spec.lastIndexOf(":");
  if (at <= 0) {
    console.error("usage: program_driver.mjs [--grant HOST:GUEST]... <program> [args...]");
    process.exit(2);
  }
  grants.push({ hostPath: spec.slice(0, at), sandboxPath: spec.slice(at + 1), writable: false });
  words.splice(0, 2);
}
const [program, ...args] = words;
if (!program) {
  console.error("usage: program_driver.mjs [--grant HOST:GUEST]... <program> [args...]");
  process.exit(2);
}
const done = run(program, args, { grants });
process.stdout.write(done.stdout);
process.stderr.write(done.stderr);
process.exitCode = done.exitCode ?? 125;
