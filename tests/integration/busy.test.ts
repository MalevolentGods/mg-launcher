import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";
import { test } from "node:test";

test("busy and uncertain host probes defer only the affected fixture", () => {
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
      "fixture_busy_probe",
    ],
    { encoding: "utf8" },
  );
  assert.match(log, /fixture_busy_probe_defers_on_uncertainty ... ok/);
});
