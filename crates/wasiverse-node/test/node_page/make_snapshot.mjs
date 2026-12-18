import { makeSnapshot, openSession } from "wasiverse";

// run the setup once, in a session of its own
const snapshot = makeSnapshot("js", { code: "const greeting = 'hello'" });
snapshot.check();
console.log(snapshot.origin.program);

const session = openSession("js", { snapshot });
process.stdout.write(session.run("greeting.toUpperCase()").stdout);
session.close();
