import { test } from "node:test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import {
  mkdtempSync,
  realpathSync,
  mkdirSync,
  rmSync,
  readFileSync,
  existsSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { DatabaseSync } from "node:sqlite";
import { facilitator } from "../fixtures/usability.ts";
import { warmMemory, warmStages } from "../fixtures/measurements.ts";
test("facilitator holds one disposable session and releases it without resetting progress", () => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "mg-controls-")));
  try {
    const state = { version: 1 };
    const control = facilitator(dir, state);
    assert.match(control("hold"), /Waiting/);
    const root = join(dir, "mg-launcher-" + randomUUID());
    mkdirSync(root);
    const db = new DatabaseSync(join(root, "library.db"));
    db.exec(
      "CREATE TABLE installations(product TEXT, version TEXT, health TEXT)",
    );
    assert.equal(control("hold"), "install");
    db.exec(
      "INSERT INTO installations VALUES ('fixture-gain','1.0.0','ready')",
    );
    db.close();
    const marker = join(root, "fixture-gain.busy");
    writeFileSync(marker, "scanner");
    assert.throws(() => control("hold"));
    assert.equal(state.version, 1);
    assert.equal(readFileSync(marker, "utf8"), "scanner");
    rmSync(marker);
    assert.equal(control("clear"), "install");
    assert.equal(control("hold"), "held");
    assert.equal(state.version, 2);
    assert.equal(readFileSync(marker, "utf8"), "host");
    assert.equal(control("clear"), "released");
    assert.equal(control("hold"), "released");
    assert(!existsSync(marker));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
test("memory comparisons exclude seeding and require 20 valid measurements", () => {
  const log =
    "rss: 999\n" +
    "Desktop READY warm\nDesktop PASS warm { rss: 42 }\n".repeat(20);
  assert.equal(warmMemory(log), 42);
  assert.throws(() => warmMemory(log.replace("rss: 42", "rss: 0")));
  assert.throws(() => warmMemory(log.replace("Desktop READY warm", "")));
});

test("startup durations use ordered milestones from each separate warm launch", () => {
  const one = [
    "entry",
    "setup",
    "profile",
    "window",
    "snapshot",
    "catalog",
    "items",
    "described",
    "ready",
  ]
    .map((name, i) => "MGSTART " + name + " " + i * 1000 + "\r\n")
    .join("");
  const log = one.repeat(19) + one.replace("ready 8000", "ready 12000");
  const stats = warmStages(log);
  assert.deepEqual(stats.nativeTotal, { p50: 8, p95: 8 });
  assert.deepEqual(stats.readCatalog, { p50: 1, p95: 1 });
  assert.throws(() => warmStages(log.replace("profile", "other")));
  assert.throws(() => warmStages(log.replace("catalog 5000", "catalog 2000")));
});

import { valid } from "../fixtures/dashboard.ts";
import { scaleCatalog } from "../fixtures/scale.ts";
test("dashboard rejects partial, mismatched and failed fixture reports", () => {
  const r = {
    started: "test",
    mode: "full",
    os: "darwin",
    passed: true,
    releaseQualified: false,
    fixturesOnly: true,
    metrics: { screenshots: 52, soakCycles: 24, populatedP95ms: 501 },
    stages: Array.from({ length: 14 }, (_, i) => ({
      name: String(i),
      ms: 1,
      passed: true,
    })),
  };
  assert.equal(valid(r, "darwin"), true);
  assert.equal(valid(r, "win32"), false);
  assert.equal(valid({ ...r, mode: "core" }, "darwin"), false);
  assert.equal(valid({ ...r, releaseQualified: true }, "darwin"), false);
  assert.equal(valid({ ...r, stages: r.stages.slice(1) }, "darwin"), false);
  r.stages[5].passed = false;
  assert.equal(valid(r, "darwin"), false);
});
test("populated catalog keeps three fixture products and unique release IDs", () => {
  const { payload } = JSON.parse(scaleCatalog({}));
  const { products } = JSON.parse(
    Buffer.from(payload, "base64").toString(),
  ) as { products: { id: string; releases: { releaseId: number }[] }[] };
  assert.equal(products.length, 100);
  assert.deepEqual(
    products.slice(0, 3).map((p) => p.id),
    ["fixture-score", "fixture-utility", "fixture-gain"],
  );
  const ids = products.flatMap((p) => p.releases.map((r) => r.releaseId));
  assert.equal(ids.length, 976);
  assert.equal(new Set(ids).size, 976);
});
