import { mkdirSync, writeFileSync } from "node:fs";
import { run } from "wasiverse";

// make one folder to read from and one to write to
mkdirSync("data", { recursive: true });
writeFileSync("data/sales.csv", "region,amount\neast,120\n");
mkdirSync("out", { recursive: true });

const code = `
import urllib.request

def attempt(label, action):
    try:
        action()
        print(label, "-> allowed")
    except OSError as error:
        print(label, "->", type(error).__name__)

attempt("read /data", lambda: open("/data/sales.csv").read())
attempt("write /data", lambda: open("/data/sales.csv", "w"))
attempt("write /out", lambda: open("/out/report.txt", "w").write("done"))
attempt("read /etc/passwd", lambda: open("/etc/passwd").read())
attempt("open a URL", lambda: urllib.request.urlopen("https://example.com"))
`;

// data is read-only, out is writable
const grants = [
  { hostPath: "data", sandboxPath: "/data" },
  { hostPath: "out", sandboxPath: "/out", writable: true },
];
const done = run("python", ["-c", code], { grants });
process.stdout.write(done.stdout);
