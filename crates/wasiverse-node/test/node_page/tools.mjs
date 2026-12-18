import { runAsync, tool } from "wasiverse";

const INVOICES = [
  { region: "EMEA", amount: 1200, overdue: true },
  { region: "EMEA", amount: 800, overdue: false },
  { region: "APAC", amount: 450, overdue: true },
  { region: "EMEA", amount: 300, overdue: true },
];

const listInvoices = tool({
  name: "list_invoices",
  description: "List the invoices of a region.",
  inputSchema: {
    type: "object",
    properties: { region: { type: "string", description: "The region's name." } },
    required: ["region"],
  },
  fn: ({ region }) => INVOICES.filter((row) => row.region === region),
});

const code = `
from host import tools

overdue = [row for row in tools.list_invoices("EMEA") if row["overdue"]]
print(len(overdue), "overdue,", sum(row["amount"] for row in overdue), "owed")
`;

// the gate sees each call first and may refuse it
const gate = (call) => call.tool.name === "list_invoices";
const done = await runAsync("python", ["-c", code], { tools: [listInvoices], gate });
process.stdout.write(done.stdout);
for (const o of done.tools.outcomes) console.log(o.op, o.tool, o.outcome);
