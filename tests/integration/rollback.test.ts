import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";

test("missing selected builds and withdrawal across offline restarts", () => {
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
      "rollback_eligibility",
      "--",
      "--exact",
    ],
    { encoding: "utf8" },
  );
  assert.match(result, /1 passed/);
});
