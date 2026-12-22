import { execFileSync } from "node:child_process";
import { mkdirSync, copyFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import assert from "node:assert/strict";
import { screens } from "./gallery.ts";
import { pixelCounts } from "./pixels.ts";

const npm = process.env.npm_execpath;
assert(npm);
const root = join("artifacts", "repeat", process.platform);
mkdirSync(root, { recursive: true });
const report = join(root, "results.json");
const started = new Date().toISOString();
writeFileSync(report, JSON.stringify({ started, passed: false }) + "\n");
const paths = ["review-small", "review"].flatMap((size) =>
  screens.map((name) => join(size, name + ".png")),
);
const pairs = paths.map((path) => [
  join(root, "first", path),
  join(root, "second", path),
]);
for (const index of [0, 1]) {
  execFileSync(process.execPath, [npm, "run", "test:review"], {
    stdio: "inherit",
  });
  for (const [i, path] of paths.entries()) {
    const target = pairs[i][index];
    mkdirSync(dirname(target), { recursive: true });
    copyFileSync(join("artifacts", "review", process.platform, path), target);
  }
}
const changes = pixelCounts(pairs);
assert.equal(changes.length, paths.length);
const differences = paths
  .map((path, i) => ({ path, pixels: changes[i][0] }))
  .filter((s) => s.pixels);
writeFileSync(
  report,
  JSON.stringify(
    {
      started,
      passed: differences.length === 0,
      captures: paths.length,
      differences,
    },
    null,
    2,
  ) + "\n",
);
console.log(process.platform, paths.length, "captures compared", differences);
assert.equal(
  differences.length,
  0,
  "Repeated captures changed. Inspect both sets under " + root,
);
