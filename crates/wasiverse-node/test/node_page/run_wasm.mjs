import { runWasm } from "wasiverse";

// start the program at its export named greet
const done = runWasm("greet.wasm", [], { entrypoint: "greet" });
process.stdout.write(done.stdout);
console.log(done.exitCode);
