import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import { test } from "node:test";
import { globToRegExp } from "./select-root-tests.mjs";
import { requirePackage } from "../lib/packages.cjs";

const { changes, site } = requirePackage("yaml").parse(readFileSync(".github/workflows/checks.yml", "utf8")).jobs;
const starts = JSON.parse(changes.steps.find((step) => step.id === "filter").env.FILTERS).site;
const IMPORT = /(?:from\s+|import\s*\(?\s*)["'](\.[^"']+)["']/g;

const importedFromOutside = () => globSync("apps/site/src/**/*.{ts,astro}").flatMap((file) =>
  [...readFileSync(file, "utf8").matchAll(IMPORT)]
    .map(([, path]) => normalize(join(dirname(file), path)).replaceAll("\\", "/"))
    .filter((path) => !path.startsWith("apps/site/"))
    .map((path) => (/\.[a-z]+$/.test(path) ? path : `${path}.ts`)));

test("a site change runs both of the site's type checks", () => {
  assert.equal(changes.outputs.site, "${{ steps.filter.outcome != 'success' || steps.filter.outputs.site == 'true' }}");
  assert.match(site.if, /needs\.changes\.outputs\.site == 'true'/);
  const runs = site.steps.map((step) => step.run);
  for (const script of ["typecheck", "check"]) assert.ok(runs.includes(`pnpm -C apps/site ${script}`), script);
});

test("a file the site imports from elsewhere starts the site's type checks and is there for them", () => {
  const checkedOut = site.steps.find((step) => step.uses?.startsWith("actions/checkout@")).with["sparse-checkout"];
  const outside = importedFromOutside();
  assert.ok(outside.includes("packages/core/src/ingestKeys.ts"));
  for (const file of outside) {
    assert.ok(starts.some((glob) => globToRegExp(glob).test(file)), `${file} starts the site job`);
    assert.ok(checkedOut.split("\n").includes(`/${file}`), `${file} is checked out for the site job`);
  }
});
