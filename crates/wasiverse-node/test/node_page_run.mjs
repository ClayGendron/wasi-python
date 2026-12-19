// Run one of the Node page's examples as the page shows it, under Node or Bun:
// `node_page_run.mjs <example.mjs> [catalog.toml]`. A catalog, when given, stands in for the
// built-in one for every `Wasiverse` the example makes, as a check's catalog pinned to this
// tree's build. The example imports "wasiverse", which must resolve to this package.
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [example, catalog] = process.argv.slice(2);
if (!example) {
  console.error("usage: node_page_run.mjs <example.mjs> [catalog.toml]");
  process.exit(2);
}
const pkg = createRequire(path.resolve(example))("wasiverse");
if (catalog) pkg[Symbol.for("wasiverse.testCatalog")] = path.resolve(catalog);
await import(pathToFileURL(path.resolve(example)).href);
