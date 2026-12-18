import { Errno, Mount, run } from "wasiverse";

const REPORTS = { "/q1.txt": "revenue 3632\n", "/q2.txt": "revenue 3606\n" };

// a read-only folder served from an object
const reports = {
  stat(path) {
    if (path === "/") return { kind: "dir" };
    if (!(path in REPORTS)) throw Object.assign(new Error(path), { code: Errno.ENOENT });
    return { kind: "file", size: Buffer.byteLength(REPORTS[path]) };
  },
  list(path) {
    return Object.keys(REPORTS).map((key) => ({ name: key.slice(1), kind: "file" }));
  },
  read(path) {
    return REPORTS[path];
  },
};

const code = `
import os
for name in sorted(os.listdir("/reports")):
    print(name, open("/reports/" + name).read().strip())
`;
const done = run("python", ["-c", code], { mounts: [new Mount(reports, "/reports")] });
process.stdout.write(done.stdout);
