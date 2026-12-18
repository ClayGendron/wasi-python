import { openSession } from "wasiverse";

const grants = [{ hostPath: ".", sandboxPath: "/work" }];
const session = openSession("js", { grants, cwd: "/work/nowhere" });
try {
  session.run("console.log('ran')");
} catch (err) {
  console.log(err.code);
  console.log(session.endedReason);
}
