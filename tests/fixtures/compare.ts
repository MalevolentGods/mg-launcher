import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { join, dirname } from "node:path";
import assert from "node:assert/strict";
import { screens } from "./gallery.ts";
import { warmMemory } from "./measurements.ts";

const [action, label, format, ...extra] = process.argv.slice(2);
assert.ok(
  ["save", "compare"].includes(action) &&
    label &&
    /^[a-zA-Z0-9_-]+$/.test(label) &&
    (!format || format === "--split") &&
    !extra.length,
  "Supply a baseline name and optionally --split for core + desktop reports",
);
const base = join("artifacts", "baselines", label);
const result = join("artifacts", "comparisons", label);
const platforms = ["darwin", "win32"];
const images = platforms.flatMap((os) =>
  ["review-small", "review"].flatMap((size) =>
    screens.map((name) => [os, size, name + ".png"].join("/")),
  ),
);
const current = (path: string) => join("artifacts", "review", path);
const prior = (path: string) => join(base, path);
type Stage = { name: string; passed: boolean; ms: number };
type Snapshot = {
  os: string;
  arch: string;
  started: string[];
  metrics: Record<string, number>;
  stages: Stage[];
};
function snapshot(os: string): Snapshot {
  const dir = join("artifacts", "regression", os);
  assert(!existsSync(join(dir, "running")), "Still running on " + os);
  const arch = os === "darwin" ? "arm64" : "x64";
  const s: Snapshot = { os, arch, started: [], metrics: {}, stages: [] };
  for (const mode of format ? ["core", "desktop"] : ["full"]) {
    const r = JSON.parse(readFileSync(join(dir, mode + ".json"), "utf8"));
    assert(
      r.os === os &&
        r.arch === arch &&
        r.mode === mode &&
        r.fixturesOnly === true &&
        r.releaseQualified === false &&
        r.passed === true,
      "Missing passing fixture run for " + os + " " + mode,
    );
    s.started.push(r.started);
    s.stages.push(...r.stages);
    Object.assign(s.metrics, r.metrics);
  }
  assert.equal(new Set(s.stages.map((t) => t.name)).size, 12);
  assert(s.stages.every((t) => t.passed && Number.isFinite(t.ms)));
  const peak = warmMemory(
    readFileSync(
      join(dir, (format ? "desktop" : "full") + "-warm.log"),
      "utf8",
    ),
  );
  if (s.metrics.warmPeakBytes !== undefined)
    assert.equal(s.metrics.warmPeakBytes, peak);
  s.metrics.warmPeakBytes = peak;
  assert.equal(s.metrics.screenshots, screens.length * 2);
  for (const field of [
    "desktopP95ms",
    "cacheP95ms",
    "verifiedProductOperations",
    "concurrentTransfers",
  ])
    assert(s.metrics[field] > 0);
  return s;
}
const runs = platforms.map(snapshot);
const save = (file: string, data: unknown) =>
  writeFileSync(file, JSON.stringify(data, null, 2) + "\n");
if (action === "save") {
  for (const path of images) assert(existsSync(current(path)), path);
  mkdirSync(dirname(base), { recursive: true });
  mkdirSync(base);
  for (const path of images) {
    mkdirSync(dirname(prior(path)), { recursive: true });
    copyFileSync(current(path), prior(path));
  }
  save(prior("runs.json"), runs);
  console.log("Saved paired baseline", label, images.length, "screenshots");
} else {
  const previous: Snapshot[] = JSON.parse(
    readFileSync(prior("runs.json"), "utf8"),
  );
  const lines = [
    "# Fixture comparison with " + label,
    "",
    "| Platform | Metric | Baseline | Current | Change |",
    "|---|---|---:|---:|---:|",
  ];
  const summary = runs.map((run, i) => {
    const old = previous[i];
    assert(old.os === run.os && old.arch === run.arch);
    assert.deepEqual(
      run.stages.map((t) => t.name),
      old.stages.map((t) => t.name),
    );
    const changes = Object.entries(run.metrics).map(([metric, value]) => {
      const before = old.metrics[metric];
      assert(Number.isFinite(before));
      const delta = value - before;
      const percent = before ? +((100 * delta) / before).toFixed(2) : null;
      lines.push(
        [
          "",
          run.os,
          metric,
          before,
          value,
          percent === null ? "—" : percent + "%",
          "",
        ]
          .join(" | ")
          .trim(),
      );
      return { metric, before, value, delta, percent };
    });
    const stages = run.stages.map((stage, index) => ({
      ...stage,
      previousMs: old.stages[index].ms,
    }));
    return {
      os: run.os,
      started: run.started,
      baselineStarted: old.started,
      changes,
      stages,
    };
  });
  const counts: [number, number][] = JSON.parse(
    execFileSync(
      "cargo",
      [
        "run",
        "--offline",
        "--quiet",
        "--locked",
        "--manifest-path",
        "src-tauri/Cargo.toml",
        "--release",
        "-p",
        "catalog",
        "--example",
        "review_diff",
      ],
      {
        encoding: "utf8",
        input: JSON.stringify(images.map((p) => [prior(p), current(p)])),
      },
    ),
  );
  assert.equal(counts.length, images.length);
  const screenshots = images.map((path, i) => ({
    path,
    changed: counts[i][0],
    above12: counts[i][1],
  }));
  const changed = screenshots
    .filter((s) => s.changed)
    .sort((a, b) => b.above12 - a.above12);
  lines.push(
    "",
    "All stages passed. Compare memory only within each platform.",
    "",
    changed.length +
      " of " +
      images.length +
      " captures changed. Counts show changed pixels and the subset with an RGBA channel delta above 12. Inspect differences before accepting them.",
    "",
  );
  for (const s of changed)
    lines.push(
      "- " +
        s.path +
        " · " +
        s.changed +
        " changed · " +
        s.above12 +
        " above 12 · [before](../../baselines/" +
        label +
        "/" +
        s.path +
        ") · [after](../../review/" +
        s.path +
        ")",
    );
  mkdirSync(result, { recursive: true });
  save(join(result, "comparison.json"), { label, summary, screenshots });
  writeFileSync(join(result, "comparison.md"), lines.join("\n") + "\n");
  console.log(result, changed.length, "changed screenshots");
}
