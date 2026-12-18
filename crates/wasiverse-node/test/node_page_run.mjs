// Run one of the Node page's examples as the page shows it, under Node or Bun:
// `node_page_run.mjs <example.mjs> [catalogue.toml]`. A catalogue, when given, stands in for the
// built-in one for every front door the example makes, as a check's catalogue pinned to this
// tree's build. The example imports "wasiverse", which must resolve to this package.
import { createRequire } from "node:module";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [example, catalogue] = process.argv.slice(2);
if (!example) {
  console.error("usage: node_page_run.mjs <example.mjs> [catalogue.toml]");
  process.exit(2);
}
const pkg = createRequire(path.resolve(example))("wasiverse");
if (catalogue) pkg[Symbol.for("wasiverse.testCatalog")] = path.resolve(catalogue);
await import(pathToFileURL(path.resolve(example)).href);
