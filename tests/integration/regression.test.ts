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
import { facilitator } from "../fixtures/usability.ts";
import { warmMemory } from "../fixtures/measurements.ts";
test("facilitator holds one disposable session and releases it without resetting progress", () => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "mg-controls-")));
  try {
    const state = { version: 1 };
    const control = facilitator(dir, state);
    assert.match(control("hold"), /Waiting/);
    const root = join(dir, "mg-launcher-" + randomUUID());
    mkdirSync(root);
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
