import { openSession } from "wasiverse";

const setup = `
import numpy as np
import pandas as pd

sales = pd.Series({'east': 165, 'west': 80, 'north': 45})
`;

const tenths = { minimumFractionDigits: 1, maximumFractionDigits: 1 };
const millions = (fuel) => (fuel / 1e6).toLocaleString("en-US", tenths);

// load once, then keep the snapshot
const base = openSession("python");
const loaded = base.run(setup);
const snapshot = base.snapshot();
base.close();

console.log(`load ${millions(loaded.fuelUsed).padStart(7)} million instructions`);

// each fork sets one region to zero and prints the new total
for (const region of ["east", "west"]) {
  const fork = openSession("python", { snapshot });
  const done = fork.run(`sales['${region}'] = 0\nprint(sales.sum())`);
  fork.close();
  const used = `${millions(done.fuelUsed).padStart(7)} million instructions`;
  console.log("fork", used, done.stdout.toString().trim());
}
