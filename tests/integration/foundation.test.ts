import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";

test("native archive, transport, preflight and crash rejection", () => {
  const result = spawnSync(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "manager",
      "-p",
      "platform",
      "-p",
      "provider",
      "--test",
      "foundation",
    ],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stdout + result.stderr);
});
