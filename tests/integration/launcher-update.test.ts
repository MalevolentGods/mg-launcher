import { test } from "node:test";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

test("updater fixtures can be generated in an empty checkout", (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "mg-updater-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  execFileSync(process.execPath, [resolve("tests/fixtures/updater.ts")], { cwd });
  assert.deepEqual(readdirSync(join(cwd, "artifacts/fixtures")).sort(), [
    "darwin-aarch64.txt",
    "launcher-v1.json",
    "windows-x86_64.txt",
  ]);
});
