import { Wasiverse } from "wasiverse";

// this application's programs and compiled code, in folders of its own
const wv = new Wasiverse({ storeDir: "programs", cacheDir: "cache" });
await wv.download(["jq"]);
const done = await wv.runAsync("jq", ["-n", "[3,4]|add"]);
process.stdout.write(done.stdout);
