import { run } from "wasiverse";

// run blocks, and runAsync does not
const code = "import sys\nfor line in sys.stdin:\n    print(line.strip().upper())";
const done = run("python", ["-c", code], { stdin: "east\nwest\n" });
process.stdout.write(done.stdout);
