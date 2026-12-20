import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

test("daily refresh, manual refresh, persisted opt-in and approval policy", () => {
  const result = execFileSync(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "manager",
      "--test",
      "versions",
      "persisted_policy",
      "--",
      "--exact",
    ],
    { encoding: "utf8" },
  );
  assert.match(result, /1 passed/);
});
