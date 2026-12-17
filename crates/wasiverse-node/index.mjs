import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const api = require("./index.cjs");

export const {
  Engine,
  StepMachine,
  Session,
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
  stats,
  setWarningHandler,
  resetStatsForTest,
} = api;

export default api;
