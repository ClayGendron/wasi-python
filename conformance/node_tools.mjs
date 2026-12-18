import { tool, ToolDenied, ToolError } from "../crates/wasiverse-node/index.mjs";

// The named tools every host serves to the tool cases, by the same schemas and behaviour.
const ECHO_SCHEMA = {
  type: "object",
  properties: { text: { type: "string", maxLength: 20 } },
  required: ["text"],
  additionalProperties: false,
};
const ADD_SCHEMA = {
  type: "object",
  properties: { a: { type: "integer" }, b: { type: "number", minimum: 0 } },
  required: ["a", "b"],
  additionalProperties: false,
};
const BLOB_SCHEMA = {
  type: "object",
  properties: { data: { type: "string", contentEncoding: "base64" } },
  required: ["data"],
};
const EMPTY_SCHEMA = { type: "object", properties: {} };

export function namedTools() {
  return [
    tool({
      name: "echo",
      description: "Say the text back.",
      inputSchema: ECHO_SCHEMA,
      readOnly: true,
      fn: ({ text }) => ({ echo: text, length: Array.from(text).length }),
    }),
    tool({
      name: "add",
      description: "Add two numbers.",
      inputSchema: ADD_SCHEMA,
      fn: ({ a, b }) => {
        if (typeof a === "bigint" || typeof b === "bigint") return { sum: BigInt(a) + BigInt(b) };
        return { sum: a + b };
      },
    }),
    tool({
      name: "blob",
      description: "Reverse the bytes.",
      inputSchema: BLOB_SCHEMA,
      fn: ({ data }) => Buffer.from(data).reverse(),
    }),
    tool({
      name: "fail",
      description: "Fail with a message.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new ToolError("the ledger is closed");
      },
    }),
    tool({
      name: "crash",
      description: "Fail inside.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new Error("boom");
      },
    }),
    tool({
      name: "refuse",
      description: "Refuse.",
      inputSchema: EMPTY_SCHEMA,
      fn: () => {
        throw new ToolDenied("not for this run");
      },
    }),
  ];
}

export function namedGate(spec) {
  const deny = spec.deny || [];
  const denyWith = spec.deny_with || {};
  return (call) => {
    if (Object.hasOwn(denyWith, call.tool.name)) throw new ToolDenied(denyWith[call.tool.name]);
    return !deny.includes(call.tool.name);
  };
}
