import { run, tool } from "wasiverse";

const INVOICES = [
  { region: "EMEA", amount: 1200, overdue: true },
  { region: "EMEA", amount: 800, overdue: false },
  { region: "APAC", amount: 450, overdue: true },
  { region: "EMEA", amount: 300, overdue: true },
];

// the program sees this tool's name, description, and schema
const listInvoices = tool({
  name: "list_invoices",
  description: "List the invoices of a region.",
  inputSchema: {
    type: "object",
    properties: {
      region: { type: "string", description: 'The region\'s name, such as "EMEA".' },
    },
    required: ["region"],
  },
  fn: ({ region }) => INVOICES.filter((row) => row.region === region),
});

const code = `
from host import tools

overdue = [row for row in tools.list_invoices("EMEA") if row["overdue"]]
print(len(overdue), "overdue,", sum(row["amount"] for row in overdue), "owed")
`;

// the program can call only the tools passed here
const done = run("python", ["-c", code], { tools: [listInvoices] });
process.stdout.write(done.stdout);
