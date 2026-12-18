import { openSession } from "wasiverse";

// load once, then start each session from the snapshot
const base = openSession("js");
base.run("let total = 40");
const snapshot = base.snapshot();
base.close();

const session = openSession("js", { snapshot });
process.stdout.write(session.run("total + 2").stdout);
session.close();
console.log(session.endedReason);
