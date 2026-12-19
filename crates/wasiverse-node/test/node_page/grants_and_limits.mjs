import { runAsync } from "wasiverse";

const code = `
rows = open("/data/sales.csv").read().splitlines()[1:]
total = sum(int(row.split(",")[1]) for row in rows)
open("/out/total.txt", "w").write(str(total))
print(total)
`;
// data is read-only, out is writable
const grants = [
  { hostPath: "data", sandboxPath: "/data" },
  { hostPath: "out", sandboxPath: "/out", writable: true },
];
const limits = { timeoutMs: 10_000, maxFuel: 5_000_000_000, maxMemoryBytes: 512 << 20 };
const done = await runAsync("python", ["-c", code], { grants, ...limits });
process.stdout.write(done.stdout);
