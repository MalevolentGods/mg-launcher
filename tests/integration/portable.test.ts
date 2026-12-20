import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
test("portable roots, compatibility, failed downloads, tampered packages, launch and persistence", () => {
  const r = spawnSync(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "manager",
      "--test",
      "portable",
      "--features",
      "fixtures",
    ],
    { encoding: "utf8" },
  );
  assert.equal(r.status, 0, r.stdout + r.stderr);
});
test("failed first install and bad inventory leave live files untouched", () => {
  const r = spawnSync(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "manager",
      "--test",
      "foundation",
    ],
    { encoding: "utf8" },
  );
  assert.equal(r.status, 0, r.stdout + r.stderr);
});
test("independent game and utility probes in three versions", () => {
  const r = spawnSync(process.execPath, ["tests/fixtures/portable.ts"], {
    encoding: "utf8",
  });
  assert.equal(r.status, 0, r.stderr);
  for (const v of [1, 2, 3])
    for (const [name, state] of [
      ["Score", 2],
      ["Utility", 0],
    ])
      assert.ok(r.stdout.includes(name + " " + v + ".0.0 " + state));
});
