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
const limits = { deadlineMs: 10_000, fuelLimit: 5_000_000_000, memoryBytes: 512 << 20 };
const done = await runAsync("python", ["-c", code], { grants, ...limits });
process.stdout.write(done.stdout);
