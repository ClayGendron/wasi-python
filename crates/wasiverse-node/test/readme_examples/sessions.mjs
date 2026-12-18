import { openSession } from "wasiverse";

// each string is one turn
const turns = [
  "import pandas as pd",
  "sales = pd.Series({'east': 165, 'west': 80, 'north': 45})",
  "sales.idxmax()",
];

const tenths = { minimumFractionDigits: 1, maximumFractionDigits: 1 };
const millions = (fuel) => (fuel / 1e6).toLocaleString("en-US", tenths);

// all three turns run in the same interpreter
const session = openSession("python");
for (const code of turns) {
  const done = session.run(code);
  const used = `${millions(done.fuelUsed).padStart(7)} million instructions`;
  console.log(used, done.stdout.toString().trim());
}
session.close();
