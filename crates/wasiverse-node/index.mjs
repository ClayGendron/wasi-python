import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const api = require("./index.cjs");

export const {
  Engine,
  StepMachine,
  Session,
  Snapshot,
  Mount,
  HandleMount,
  ERROR_CODES,
  runWasm,
  runWasmAsync,
  openSession,
  download,
  run,
  runAsync,
  catalog,
  manual,
  packages,
  stats,
  setWarningHandler,
  resetStatsForTest,
} = api;

export default api;
