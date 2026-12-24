import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
for (const [args, message] of [
  [
    ["--features", "preview,fixtures"],
    "Preview and test profiles must be separate",
  ],
  [
    ["--features", "fixtures", "--release"],
    "Fixtures cannot be included in a release build",
  ],
] as const) {
  const result = spawnSync(
    "cargo",
    [
      "check",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "mg-launcher",
      "--lib",
      ...args,
    ],
    { encoding: "utf8" },
  );
  if (result.error) throw result.error;
  assert.notEqual(result.status, 0, "unsafe feature combination compiled");
  assert.ok(result.stderr.includes(message), result.stderr);
  console.log("Rejected", args.join(" "));
}
