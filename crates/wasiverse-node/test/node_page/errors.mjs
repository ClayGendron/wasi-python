import { ERROR_CODES, run } from "wasiverse";

try {
  run("nope");
} catch (err) {
  console.log(err.code);
  console.log(err.code === ERROR_CODES.UNKNOWN_PROGRAM);
}
