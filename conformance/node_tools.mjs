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
    tool({
      name: "args",
      description: "Give the arguments back.",
      inputSchema: { type: "object" },
      fn: (a) => a,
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

// The tools of the root README's example, beside the named tools: `list_invoices` as the README
// defines it, and `help`, a tool whose name a program's own tool listing also uses.
const INVOICES = [
  { region: "EMEA", amount: 1200, overdue: true },
  { region: "EMEA", amount: 800, overdue: false },
  { region: "APAC", amount: 450, overdue: true },
  { region: "EMEA", amount: 300, overdue: true },
];

export function readmeTools() {
  return [
    tool({
      name: "list_invoices",
      description: "List the invoices of a region.",
      inputSchema: {
        type: "object",
        properties: {
          region: { type: "string", description: 'The region\'s name, such as "EMEA".' },
        },
        required: ["region"],
        additionalProperties: false,
      },
      fn: ({ region }) => INVOICES.filter((row) => row.region === region),
    }),
    tool({
      name: "help",
      description: "Answer a question about a topic.",
      inputSchema: {
        type: "object",
        properties: { topic: { type: "string" } },
        required: ["topic"],
        additionalProperties: false,
      },
      fn: ({ topic }) => `help on ${topic}`,
    }),
  ];
}
