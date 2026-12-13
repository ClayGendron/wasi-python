# What counting fuel on every call costs

- **Status:** placeholder, 2026-12-13. Nothing here is measured yet.
- **Owner:** Clay Gendron
- **Blocks:** the first compiled module the wasiverse release ships, and the fuel row of the core's first specification ([the plan](2026-12-13-wasiverse-the-plan-after-the-owners-rulings.md), R8 and milestone W1).
- **Stands on:** the owner's ruling of 2026-12-13 that every call counts fuel and each program has one compiled module ([decisions.md](../decisions.md)); [the scope of 0.2.0](2026-11-17-the-scope-of-0-2-0.md), which measured the metered module's compile and size but not its speed against the unmetered one on wasmtime 51.

## The question

wasi-python's default call runs a module compiled without fuel. Wasiverse compiles every module with it. How much slower is a call, and how much larger is the module?

## The experiment

On one machine, with the shipped 0.1.8 binary and wasmtime 51, compile the snapshot twice: with `consume_fuel` on and off. For each, record the compiled size and the compile's time and peak memory. Then run the jobs the performance page already times (an empty call, `import pandas` with a groupby, a numpy sum, a scikit-learn fit) and report each ratio, metered over unmetered. Repeat the ratio with a fuel slice set, since the step machine yields on one.

## What would answer it

A table of the four ratios, the two sizes and the two compiles, each with its command and output in a folder beside this memo. The ruling stands whatever the numbers are; they are what the documentation states, and what the owner sees before the first module ships.
