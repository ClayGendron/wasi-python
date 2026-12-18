import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const api = require("./index.cjs");

export const {
  Wasiverse,
  Session,
  Snapshot,
  Completed,
  Mount,
  Tool,
  ToolError,
  ToolDenied,
  ERROR_CODES,
  tool,
  download,
  run,
  runAsync,
  runWasm,
  runWasmAsync,
  openSession,
  makeSnapshot,
  packages,
  catalog,
  manual,
  stats,
} = api;

export default api;
