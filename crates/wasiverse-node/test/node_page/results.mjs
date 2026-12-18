import { run } from "wasiverse";

const code = "display('east')\n165 + 80";
const done = run("python", ["-c", code], { results: true });
console.log(done.value.data["text/plain"]);
console.log(done.displays.map((d) => d.data["text/plain"]));
