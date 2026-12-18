import { run } from "wasiverse";

const MIB = 1024 * 1024;

const codeSpin = "while True: pass";
let done = run("python", ["-c", codeSpin], { deadlineMs: 1000 });
console.log("time    ->", done.trapped);

const codeHeavy = "print(sum(n * n for n in range(10**9)))";
done = run("python", ["-c", codeHeavy], { fuelLimit: 1_000_000_000 });
console.log("compute ->", done.trapped);

const codeBig = "data = bytearray(512 * 1024 * 1024)";
done = run("python", ["-c", codeBig], { memoryBytes: 128 * MIB });
console.log("memory  ->", done.stderr.toString().trim().split("\n").at(-1));

const codeLoud = "print('x' * 10_000_000)";
done = run("python", ["-c", codeLoud], { outputBytes: 1_000_000 });
console.log("output  ->", done.stdout.length, "bytes kept of 10,000,001");
