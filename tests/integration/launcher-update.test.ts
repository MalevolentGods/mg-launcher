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

test("rejects bad launcher signatures, wrong versions and malformed platforms, then rehearses an explicit update", () => {
  execFileSync(process.execPath, ["tests/fixtures/updater.ts"]);
  const log = execFileSync(
    "cargo",
    [
      "test",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "--features",
      "fixtures",
      "--lib",
      "updater",
      "--",
      "--ignored",
    ],
    { encoding: "utf8" },
  );
  for (const name of [
    "updater_refuses_active_workers_and_refresh",
    "invalid_updater_inputs",
    "updater_rehearsal",
  ]) {
    if (!log.includes(name + " ... ok"))
      throw Error("Missing updater case " + name);
  }
});
